use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::hardware::{DeviceKind, HardwareInfo};
use crate::image_layout::{ImageLaunch, ImageLayout};
use crate::models::InstalledModel;
use crate::scheduler::{Kind, MemoryDecision};
use crate::settings::{parse_guardrails, Settings};

pub const GIB: u64 = 1024 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
pub struct MemoryPlan {
    pub image_bytes: u64,
    pub loaded_bytes: u64,
    pub budget_bytes: u64,
    pub unload: bool,
}

#[cfg(target_os = "macos")]
pub(crate) fn mac_pages() -> Option<(u64, u64)> {
    // Reuse a single host send right for the lifetime of the app.
    static HOST: std::sync::OnceLock<libc::mach_port_t> = std::sync::OnceLock::new();
    #[allow(deprecated)] // libc still exposes the system Mach ABI.
    let host = *HOST.get_or_init(|| unsafe { libc::mach_host_self() });
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: the zeroed output contains only counters. The count is in integer_t units.
    unsafe {
        let mut stats: libc::vm_statistics64 = std::mem::zeroed();
        if libc::host_statistics64(
            host,
            libc::HOST_VM_INFO64,
            std::ptr::addr_of_mut!(stats).cast(),
            &mut count,
        ) != libc::KERN_SUCCESS
        {
            return None;
        }
        let page = u64::try_from(libc::sysconf(libc::_SC_PAGESIZE))
            .ok()
            .filter(|n| *n > 0)?;
        Some((
            u64::from(stats.free_count) * page,
            u64::from(stats.inactive_count) * page,
        ))
    }
}

pub fn available_memory(total: u64) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        let mut level = 0i32;
        let mut size = std::mem::size_of_val(&level);
        // SAFETY: sysctl writes at most size bytes into level. No new value is supplied.
        let result = unsafe {
            libc::sysctlbyname(
                c"kern.memorystatus_vm_pressure_level".as_ptr(),
                std::ptr::addr_of_mut!(level).cast(),
                &mut size,
                std::ptr::null_mut(),
                0,
            )
        };
        if result == 0 && level > 1 {
            return Some(0);
        }
        let (free, inactive) = mac_pages()?;
        // Inactive pages are only partly reclaimable. Speculative pages are included in free.
        let available = free.saturating_add(inactive * 3 / 4);
        Some(if total == 0 {
            available
        } else {
            available.min(total)
        })
    }
    #[cfg(target_os = "linux")]
    {
        let _ = total;
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        crate::machine_stats::parse_linux_memory(&text).0
    }
    #[cfg(target_os = "windows")]
    {
        let (available, detected_total) = crate::hardware::windows_memory()?;
        let cap = if total == 0 { detected_total } else { total };
        Some(available.min(cap))
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = total;
        None
    }
}

pub fn path_bytes(path: &Path) -> u64 {
    let Ok(meta) = std::fs::metadata(path) else {
        return 0;
    };
    if meta.is_dir() {
        std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| {
                        let child = entry.path();
                        if entry.file_type().is_ok_and(|kind| kind.is_symlink()) {
                            std::fs::metadata(&child)
                                .ok()
                                .filter(|meta| meta.is_file())
                                .map(|meta| meta.len())
                                .unwrap_or(0)
                        } else {
                            path_bytes(&child)
                        }
                    })
                    .fold(0, u64::saturating_add)
            })
            .unwrap_or(0)
    } else {
        meta.len()
    }
}

pub fn image_weights(model: &InstalledModel, launch: &ImageLaunch) -> u64 {
    let mut seen = HashSet::new();
    let mut total = 0_u64;
    let mut add = |path: &PathBuf| {
        let key = path.canonicalize().unwrap_or_else(|_| path.clone());
        if seen.insert(key) {
            total = total.saturating_add(path_bytes(path));
        }
    };
    add(&launch.diffusion);
    if let Some(path) = &launch.text_encoder {
        add(path);
    }
    if let Some(path) = &launch.vae {
        add(path);
    }
    if let Some(path) = &launch.vision_projector {
        add(path);
    }
    total.max(model.size_bytes)
}

/// Counts every shard of a split GGUF model.
pub fn model_file_bytes(path: &Path) -> u64 {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return path_bytes(path);
    };
    let Some((prefix, suffix)) = name.split_once("-00001-of-") else {
        return path_bytes(path);
    };
    let Some(parent) = path.parent() else {
        return path_bytes(path);
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return path_bytes(path);
    };
    entries
        .flatten()
        .filter(|entry| {
            let file = entry.file_name();
            let file = file.to_string_lossy();
            file.strip_prefix(prefix)
                .and_then(|rest| rest.strip_prefix('-'))
                .and_then(|rest| rest.strip_suffix(&format!("-of-{suffix}")))
                .is_some_and(|index| {
                    index.len() == 5 && index.chars().all(|ch| ch.is_ascii_digit())
                })
        })
        .map(|entry| path_bytes(&entry.path()))
        .fold(0, u64::saturating_add)
}

/// The memory a model's weights hold, leaving out tables that llama.cpp reads from disk.
pub fn chat_model_bytes(model: &InstalledModel) -> u64 {
    let bytes = model_file_bytes(&model.path).max(model.size_bytes);
    bytes.saturating_sub(disk_backed_bytes(model))
}

pub fn disk_backed_bytes(model: &InstalledModel) -> u64 {
    match model.format {
        crate::catalog::ModelFormat::Gguf => crate::model_fit::local_lazy_bytes(&model.path),
        crate::catalog::ModelFormat::Vision => crate::generate::text_weights(model)
            .map(|path| crate::model_fit::local_lazy_bytes(&path))
            .unwrap_or(0),
        _ => 0,
    }
}

pub fn working_bytes(width: u32, height: u32, cfg: f32) -> u64 {
    let pixels = u64::from(width).saturating_mul(u64::from(height));
    let base = GIB / 2 + pixels.saturating_mul(2048);
    if cfg > 1.0 {
        base.saturating_add(base / 2)
    } else {
        base
    }
}

pub(crate) fn desktop_reserve(ram: u64) -> u64 {
    (ram / 10).clamp(GIB, 12 * GIB)
}

pub(crate) fn runner_limit(hardware: &HardwareInfo) -> usize {
    if hardware.cpu_cores >= 8 && hardware.ram_bytes >= 24 * GIB {
        2
    } else {
        1
    }
}

fn thread_limit(cores: usize, background: bool) -> usize {
    let reserved = cores.div_ceil(4);
    let usable = cores.saturating_sub(reserved).max(1);
    // Long-lived runners cannot resize their pool when another model starts.
    // Share the CPU allowance on machines capable of parallel admission.
    let per_runner = if cores >= 8 { usable / 2 } else { usable };
    if background {
        (per_runner / 2).max(1)
    } else {
        per_runner
    }
}

pub(crate) fn inference_threads() -> String {
    thread_limit(
        std::thread::available_parallelism().map_or(1, usize::from),
        crate::scheduler::is_background(),
    )
    .to_string()
}

pub fn budget(
    settings: &Settings,
    hardware: &HardwareInfo,
    available: Option<u64>,
    loaded: u64,
) -> Result<u64> {
    let ram = hardware.ram_bytes;
    let mode = parse_guardrails(&settings.guardrails)?;
    let mut limit = match mode.as_str() {
        "balanced" => ram / 100 * 85,
        "strict" => ram / 100 * 70,
        "custom" if settings.guardrail_memory_gb > 0 => {
            u64::from(settings.guardrail_memory_gb) * GIB
        }
        _ => ram,
    };
    let reserve = desktop_reserve(ram);
    if ram > 0 {
        limit = limit.min(ram.saturating_sub(reserve));
    } else if limit == 0 {
        limit = available.unwrap_or(2 * GIB);
    }
    if settings.memory_limit_gb > 0 {
        limit = limit.min(u64::from(settings.memory_limit_gb) * GIB);
    }
    if let Some(available) = available {
        // Leave some available memory for the desktop and other applications.
        if available <= reserve {
            return Ok(0);
        }
        let usable = available.saturating_sub(reserve).saturating_add(loaded);
        limit = limit.min(usable);
    }
    Ok(limit)
}

pub fn plan(image_bytes: u64, loaded_bytes: u64, budget_bytes: u64) -> MemoryPlan {
    MemoryPlan {
        image_bytes,
        loaded_bytes,
        budget_bytes,
        unload: loaded_bytes > 0 && image_bytes.saturating_add(loaded_bytes) > budget_bytes,
    }
}

pub fn check(plan: MemoryPlan, _settings: &Settings) -> Result<()> {
    let combined = plan
        .image_bytes
        .saturating_add(if plan.unload { 0 } else { plan.loaded_bytes });
    if combined > plan.budget_bytes {
        return Err(Error::msg(format!(
            "not enough memory to generate an image: the image model, its companion files, and working memory need about {:.1} GB, and {:.1} GB is available. Close other applications or choose a smaller image model.",
            combined as f64 / GIB as f64,
            plan.budget_bytes as f64 / GIB as f64
        )));
    }
    Ok(())
}

/// Chooses image size and steps for the default settings. Custom saved values are kept.
pub fn size_image(
    settings: &mut Settings,
    layout: &ImageLayout,
    model: &InstalledModel,
    hardware: &HardwareInfo,
    device: DeviceKind,
    image_weights: u64,
    remaining: u64,
) {
    let original = settings.clone();
    if crate::references::is_qwen_edit_turbo(model) {
        // The model card recommends 4 steps and CFG 1.0, which match the app defaults.
        // Keep the saved steps and guidance so custom values are preserved.
        if original.image_width == 512 && original.image_height == 512 {
            settings.image_width = 1024;
            settings.image_height = 1024;
        }
        return;
    }
    crate::image_layout::fit_settings(settings, layout);
    if !original.adapt {
        return;
    }
    if crate::image_layout::family_defaults(&layout.family).is_some() {
        let spare = remaining.saturating_sub(image_weights);
        if original.image_width == 512 && original.image_height == 512 {
            let size = if device != DeviceKind::Cpu && spare >= 4 * GIB {
                1024
            } else {
                768
            };
            settings.image_width = size;
            settings.image_height = size;
        }
        return;
    }
    let spare = remaining.saturating_sub(image_weights);
    let cpu = device == DeviceKind::Cpu;
    let high = !cpu && spare >= 16 * GIB && hardware.cpu_cores >= 8;
    let medium = !cpu && spare >= 4 * GIB;

    let name = format!("{} {}", model.id, model.name).to_lowercase();
    let turbo = name.contains("turbo") || name.contains("lightning") || name.contains("lcm");
    let qwen = layout.family == "qwen_image21";

    let default_steps = original.image_steps == 4
        && ((original.image_cfg - 1.0).abs() < f32::EPSILON
            || (!qwen && (original.image_cfg - 1.4).abs() < f32::EPSILON));
    // The caller raises photorealistic non-Qwen images to six steps before this runs.
    let photo_default =
        !qwen && original.image_steps == 6 && (original.image_cfg - 1.4).abs() < f32::EPSILON;
    let default_size = original.image_width == 512 && original.image_height == 512;

    if qwen {
        if default_steps {
            settings.image_steps = if high {
                35
            } else if medium {
                30
            } else {
                28
            };
            settings.image_cfg = 6.0;
        }
        if default_size {
            let size = if high {
                1024
            } else if medium {
                768
            } else {
                640
            };
            settings.image_width = size;
            settings.image_height = size;
        }
    } else if turbo {
        if default_steps || photo_default {
            let steps = if photo_default {
                if high {
                    8
                } else {
                    6
                }
            } else if high {
                6
            } else {
                4
            };
            settings.image_steps = steps;
        }
    } else if default_steps || photo_default {
        settings.image_steps = if high {
            30
        } else if medium {
            25
        } else {
            20
        };
        settings.image_cfg = if photo_default { 5.0 } else { 6.0 };
        if default_size {
            let size = if high { 768 } else { 512 };
            settings.image_width = size;
            settings.image_height = size;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_image(
    settings: &mut Settings,
    layout: &ImageLayout,
    model: &InstalledModel,
    launch: &ImageLaunch,
    hardware: &HardwareInfo,
    device: DeviceKind,
    probe: &dyn crate::hardware::HardwareProbe,
) -> Result<()> {
    let weights = image_weights(model, launch);
    let loaded = crate::resident::held_estimated_bytes();
    let mut limit = budget(
        settings,
        hardware,
        probe.available_memory(hardware.ram_bytes),
        loaded,
    )?;
    if crate::scheduler::other_text_active() {
        // Keep the chat model that is generating a reply and fit the image beside it.
        let remaining = limit.saturating_sub(loaded);
        size_image(
            settings, layout, model, hardware, device, weights, remaining,
        );
        let image = weights.saturating_add(working_bytes(
            settings.image_width,
            settings.image_height,
            settings.image_cfg,
        ));
        return check(
            MemoryPlan {
                image_bytes: image,
                loaded_bytes: loaded,
                budget_bytes: limit,
                unload: false,
            },
            settings,
        );
    }
    // Size the image for the memory this machine can give it, unloading other models if needed.
    size_image(settings, layout, model, hardware, device, weights, limit);
    let mut image = weights.saturating_add(working_bytes(
        settings.image_width,
        settings.image_height,
        settings.image_cfg,
    ));
    let mut memory = plan(image, loaded, limit);
    if memory.unload {
        crate::resident::release_model();
        let available = probe.available_memory(hardware.ram_bytes);
        // Do not assume the OS reclaimed all the estimated memory.
        if let Some(available) = available {
            let refreshed = budget(settings, hardware, Some(available), 0)?;
            limit = refreshed;
        }
        image = weights.saturating_add(working_bytes(
            settings.image_width,
            settings.image_height,
            settings.image_cfg,
        ));
        memory = plan(image, 0, limit);
    }
    check(memory, settings)
}

fn add_model(models: &mut Vec<(String, u64)>, id: &str, bytes: u64) {
    if id.is_empty() {
        return;
    }
    if let Some(existing) = models.iter_mut().find(|(model, _)| model == id) {
        existing.1 = existing.1.max(bytes);
    } else {
        models.push((id.to_string(), bytes));
    }
}

fn total(models: &[(String, u64)]) -> u64 {
    models
        .iter()
        .fold(0_u64, |sum, (_, bytes)| sum.saturating_add(*bytes))
}

/// The memory held by loaded and running models other than `model_id`.
pub fn other_loaded_bytes(model_id: &str, loaded: &[(String, u64)]) -> u64 {
    let mut models = Vec::new();
    for (id, bytes) in loaded {
        if id != model_id {
            add_model(&mut models, id, *bytes);
        }
    }
    total(&models)
}

/// Checks the memory needed by a queued job together with running and loaded models.
pub fn schedule_memory(
    job: &crate::scheduler::Job,
    active: &[crate::scheduler::Active],
    settings: &Settings,
    hardware: &HardwareInfo,
    probe: &dyn crate::hardware::HardwareProbe,
) -> Result<crate::scheduler::MemoryDecision> {
    if job.bytes == 0 {
        return Ok(MemoryDecision::Ready);
    }
    // Bound the number of simultaneous local runners, even for small auxiliary models.
    let concurrent = runner_limit(hardware);
    if active.iter().filter(|item| !item.suspended).count() >= concurrent
        || active
            .iter()
            .any(|item| item.model == job.model && !item.suspended)
    {
        return Ok(MemoryDecision::Wait);
    }
    let held = crate::resident::held_snapshot();
    let held_busy = active.iter().any(|item| item.model == held.model_id);
    let replaces =
        job.kind == Kind::Text && !held.model_id.is_empty() && held.model_id != job.model;
    if replaces && held_busy {
        return Ok(MemoryDecision::Wait);
    }

    if replaces {
        // Recheck free pages on the next pass before crediting a model swap.
        crate::resident::maintain_idle(true);
        return Ok(MemoryDecision::Insufficient);
    }
    let available = probe.available_memory(hardware.ram_bytes);
    if available.is_some_and(|bytes| bytes <= desktop_reserve(hardware.ram_bytes)) {
        if held.bytes > 0 && !held_busy {
            crate::resident::maintain_idle(true);
        }
        return Ok(MemoryDecision::Insufficient);
    }
    let limit = budget(settings, hardware, available, held.bytes)?;
    let fixed = budget(settings, hardware, None, 0)?;

    let mut models = Vec::new();
    add_model(&mut models, &job.model, job.bytes);
    for item in active {
        add_model(&mut models, &item.model, item.bytes);
    }
    let without_idle = total(&models);
    let mut with_held = models.clone();
    if held.bytes > 0 {
        add_model(&mut with_held, &held.model_id, held.bytes);
    }

    // Memory already used by running nonresident models is absent from `available`.
    // Count that memory back so it is not charged twice.
    let mut transient_used = 0_u64;
    for item in active {
        if item.model != held.model_id {
            transient_used = transient_used
                .saturating_add(crate::scheduler::active_memory(item.id).min(item.bytes));
        }
    }
    let limit = limit.saturating_add(transient_used).min(fixed);

    if total(&with_held) <= limit {
        return Ok(MemoryDecision::Ready);
    }

    // An idle resident model can be unloaded to make room.
    if held.bytes > 0 && !held_busy && held.model_id != job.model {
        if active.is_empty() || without_idle <= limit {
            crate::resident::maintain_idle(true);
            // Recheck actual capacity after the runner has exited.
            return Ok(MemoryDecision::Insufficient);
        }
    }

    if active.is_empty() {
        if job.kind == Kind::Image && limit > 0 {
            // Image generation can reduce its size and performs its own final check.
            return Ok(MemoryDecision::Ready);
        }
        return Ok(MemoryDecision::Insufficient);
    }
    Ok(MemoryDecision::Wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hardware() -> HardwareInfo {
        HardwareInfo {
            os: "macos".into(),
            arch: "aarch64".into(),
            cpu_brand: "test".into(),
            cpu_cores: 12,
            ram_bytes: 64 * GIB,
            apple_silicon: true,
            gpu: None,
            gpus: Vec::new(),
        }
    }

    fn layout(family: &str) -> ImageLayout {
        ImageLayout {
            recommended: None,
            effective: None,
            model_id: "image".into(),
            layout: "split".into(),
            family: family.into(),
            ready: true,
            missing: vec![],
            parts: vec![],
            note: String::new(),
        }
    }

    #[test]
    fn desktop_headroom_and_context_are_never_free() {
        let mut hw = hardware();
        hw.ram_bytes = 128 * GIB;
        let mut settings = Settings::default();
        for mode in ["balanced", "strict", "custom", "off", "relaxed"] {
            settings.guardrails = mode.into();
            settings.guardrail_memory_gb = 256;
            assert_eq!(budget(&settings, &hw, Some(0), 40 * GIB).unwrap(), 0);
            assert_eq!(budget(&settings, &hw, Some(20 * GIB), 0).unwrap(), 8 * GIB);
            assert!(budget(&settings, &hw, None, 0).unwrap() <= 116 * GIB);
        }
        assert_eq!(runner_limit(&hw), 2);
        hw.cpu_cores = 4;
        assert_eq!(runner_limit(&hw), 1);
        hw.cpu_cores = 12;
        hw.ram_bytes = 16 * GIB;
        assert_eq!(runner_limit(&hw), 1);
        let small = crate::context_limit::text_bytes(8 * GIB, 2048);
        assert!(small > 8 * GIB);
        assert!(crate::context_limit::text_bytes(8 * GIB, 65536) > small);
        assert_eq!(thread_limit(1, false), 1);
        assert_eq!(thread_limit(18, false), 6);
        assert_eq!(thread_limit(18, true), 3);
    }

    #[test]
    fn counts_other_loaded_models_once() {
        let loaded = [
            ("chat".to_string(), 10),
            ("image".to_string(), 4),
            ("image".to_string(), 6),
            (String::new(), 9),
        ];
        assert_eq!(other_loaded_bytes("chat", &loaded), 6);
        assert_eq!(other_loaded_bytes("image", &loaded), 10);
    }

    #[test]
    fn counts_companions_and_unloads_when_combined_memory_is_short() {
        let dir = tempfile::tempdir().unwrap();
        let diffusion = dir.path().join("diffusion");
        let text = dir.path().join("text");
        let vae = dir.path().join("vae");
        std::fs::write(&diffusion, [0; 10]).unwrap();
        std::fs::write(&text, [0; 20]).unwrap();
        std::fs::write(&vae, [0; 30]).unwrap();
        let model = InstalledModel {
            id: "image".into(),
            name: "image".into(),
            format: crate::catalog::ModelFormat::Image,
            path: diffusion.clone(),
            size_bytes: 10,
        };
        let launch = ImageLaunch {
            split: true,
            diffusion: diffusion.clone(),
            text_encoder: Some(text),
            vae: Some(vae),
            sampling: "euler".into(),
            blank_negative: false,
            reference: false,
            extra_references: Vec::new(),
            vision_projector: None,
            qwen_edit: false,
        };
        assert_eq!(image_weights(&model, &launch), 60);
        assert_eq!(path_bytes(dir.path()), 60);
        assert_eq!(path_bytes(&dir.path().join("missing")), 0);
        assert_eq!(chat_model_bytes(&model), 10);
        let vision = InstalledModel {
            format: crate::catalog::ModelFormat::Vision,
            ..model.clone()
        };
        assert_eq!(disk_backed_bytes(&vision), 0);

        let mut settings = Settings::default();
        let hw = hardware();
        let limit = budget(&settings, &hw, Some(12 * GIB), 30 * GIB).unwrap();
        assert_eq!(limit, 42 * GIB - desktop_reserve(hw.ram_bytes));
        assert!(!plan(5 * GIB, 30 * GIB, limit).unload);
        let short = plan(15 * GIB, 30 * GIB, limit);
        assert!(short.unload);
        assert!(check(short, &settings).is_ok());
        assert!(check(plan(50 * GIB, 0, limit), &settings).is_err());
        settings.guardrails = "off".into();
        assert!(check(plan(50 * GIB, 0, limit), &settings).is_err());
        settings.memory_limit_gb = 20;
        assert_eq!(budget(&settings, &hw, None, 0).unwrap(), 20 * GIB);
        settings.memory_limit_gb = 0;
        for (mode, expected) in [
            ("balanced", 54),
            ("strict", 44),
            ("custom", 8),
            ("relaxed", 57),
        ] {
            settings.guardrails = mode.into();
            settings.guardrail_memory_gb = 8;
            assert_eq!(budget(&settings, &hw, None, 0).unwrap() / GIB, expected);
        }
        let mut unknown = hw.clone();
        unknown.ram_bytes = 0;
        assert_eq!(budget(&settings, &unknown, None, 0).unwrap(), 2 * GIB);
        assert!(working_bytes(1024, 1024, 5.0) > working_bytes(512, 512, 1.0));
        let _ = available_memory(64 * GIB);
    }

    #[test]
    fn chooses_image_size_and_quality_steps_from_resources() {
        let model = |name: &str| InstalledModel {
            id: name.into(),
            name: name.into(),
            format: crate::catalog::ModelFormat::Image,
            path: PathBuf::from(name),
            size_bytes: 1,
        };
        let hw = hardware();
        let run = |family: &str, name: &str, device, remaining, mut settings: Settings| {
            size_image(
                &mut settings,
                &layout(family),
                &model(name),
                &hw,
                device,
                4 * GIB,
                remaining,
            );
            (settings.image_width, settings.image_steps)
        };
        let d = Settings::default;
        assert_eq!(
            run("ideogram46", "i", DeviceKind::Gpu, 64 * GIB, d()),
            (1024, 12)
        );
        assert_eq!(
            run("ideogram46", "i", DeviceKind::Cpu, 64 * GIB, d()),
            (768, 12)
        );
        assert_eq!(
            run("qwen_image21", "q", DeviceKind::Gpu, 64 * GIB, d()),
            (1024, 35)
        );
        assert_eq!(
            run("qwen_image21", "q", DeviceKind::Gpu, 10 * GIB, d()),
            (768, 30)
        );
        assert_eq!(
            run("qwen_image21", "q", DeviceKind::Cpu, 64 * GIB, d()),
            (640, 28)
        );
        assert_eq!(
            run("unknown", "sd-turbo", DeviceKind::Gpu, 64 * GIB, d()),
            (512, 6)
        );
        assert_eq!(
            run("unknown", "sd-turbo", DeviceKind::Cpu, 8 * GIB, d()),
            (512, 4)
        );
        assert_eq!(
            run("unknown", "sd", DeviceKind::Gpu, 64 * GIB, d()),
            (768, 30)
        );
        assert_eq!(
            run("unknown", "sd", DeviceKind::Gpu, 10 * GIB, d()),
            (512, 25)
        );
        assert_eq!(
            run("unknown", "sd", DeviceKind::Cpu, 8 * GIB, d()),
            (512, 20)
        );
        let mut photo = d();
        photo.image_steps = 6;
        photo.image_cfg = 1.4;
        assert_eq!(
            run(
                "unknown",
                "sd-turbo",
                DeviceKind::Gpu,
                64 * GIB,
                photo.clone()
            ),
            (512, 8)
        );
        assert_eq!(
            run("unknown", "sd-turbo", DeviceKind::Cpu, 64 * GIB, photo),
            (512, 6)
        );
        let mut custom = d();
        custom.image_steps = 22;
        custom.image_cfg = 3.0;
        custom.image_width = 800;
        custom.image_height = 800;
        assert_eq!(
            run("qwen_image21", "q", DeviceKind::Gpu, 64 * GIB, custom),
            (800, 22)
        );
        let mut fixed = d();
        fixed.adapt = false;
        assert_eq!(
            run("qwen_image21", "q", DeviceKind::Cpu, 8 * GIB, fixed),
            (1024, 35)
        );
    }
}
