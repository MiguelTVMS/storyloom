use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::settings::Settings;

const QWEN_IMAGE_21_STEPS: u32 = 35;
const QWEN_IMAGE_21_CFG: f32 = 6.0;
const QWEN_IMAGE_21_SIZE: u32 = 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePartOption {
    pub role: String,
    pub label: String,
    pub repo: String,
    pub file: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePart {
    pub role: String,
    pub label: String,
    pub present: bool,
    pub path: Option<PathBuf>,
    pub options: Vec<ImagePartOption>,
    /// `present`, `missing`, or `incomplete`.
    #[serde(default)]
    pub status: String,
    /// True when the user chose this file.
    #[serde(default)]
    pub chosen: bool,
    /// The file the app picks on its own.
    #[serde(default)]
    pub automatic: Option<PathBuf>,
    /// Compatible files already on this computer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ImagePartChoice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePartChoice {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImagePartCheck {
    pub path: PathBuf,
    /// `present`, `missing`, `incomplete`, or `unsupported`.
    pub status: String,
}

const PRESENT: &str = "present";
const MISSING: &str = "missing";
const INCOMPLETE: &str = "incomplete";

fn status_name(present: bool) -> String {
    if present { PRESENT } else { MISSING }.into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageSettings {
    pub steps: u32,
    pub cfg: f32,
    pub width: u32,
    pub height: u32,
}

impl ImageSettings {
    fn of(settings: &Settings) -> Self {
        Self {
            steps: settings.image_steps,
            cfg: settings.image_cfg,
            width: settings.image_width,
            height: settings.image_height,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageLayout {
    pub model_id: String,
    pub layout: String,
    pub family: String,
    pub ready: bool,
    pub missing: Vec<String>,
    pub parts: Vec<ImagePart>,
    pub note: String,
    /// What generation uses on this computer when the saved image settings are the defaults.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended: Option<ImageSettings>,
    /// What generation uses on this computer with the saved image settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effective: Option<ImageSettings>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageLaunch {
    pub split: bool,
    pub diffusion: PathBuf,
    pub text_encoder: Option<PathBuf>,
    pub vae: Option<PathBuf>,
    pub sampling: String,
    pub blank_negative: bool,
    pub reference: bool,
    pub extra_references: Vec<PathBuf>,
    pub vision_projector: Option<PathBuf>,
    pub qwen_edit: bool,
}

impl ImageLaunch {
    pub fn single(path: &Path) -> Self {
        Self {
            split: false,
            diffusion: path.to_path_buf(),
            text_encoder: None,
            vae: None,
            sampling: "euler_a".into(),
            blank_negative: false,
            reference: false,
            extra_references: Vec::new(),
            vision_projector: None,
            qwen_edit: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct SavedParts {
    #[serde(default)]
    text_encoder: Option<PathBuf>,
    #[serde(default)]
    vae: Option<PathBuf>,
    #[serde(default)]
    transformer: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    vision_projector: Option<PathBuf>,
}

impl SavedParts {
    fn slot(&mut self, role: &str) -> Result<&mut Option<PathBuf>> {
        Ok(match normalize_role(role)? {
            "text_encoder" => &mut self.text_encoder,
            "vae" => &mut self.vae,
            "transformer" => &mut self.transformer,
            _ => &mut self.vision_projector,
        })
    }

    fn get(&self, role: &str) -> Option<PathBuf> {
        match role {
            "text_encoder" => self.text_encoder.clone(),
            "vae" => self.vae.clone(),
            "transformer" => self.transformer.clone(),
            _ => self.vision_projector.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileRole {
    Complete,
    Transformer,
    TextEncoder,
    Vae,
    Unknown,
}

pub fn inspect_image_model(paths: &AppPaths, model: &InstalledModel) -> Result<ImageLayout> {
    if let Some(kind) = crate::model_runtime::mflux_model(model) {
        let ready = crate::model_runtime::mflux_dir(&model.path);
        let missing = if ready {
            Vec::new()
        } else {
            vec!["model".to_string()]
        };
        return Ok(ImageLayout {
            recommended: None,
            effective: None,
            model_id: model.id.clone(),
            layout: "single".into(),
            family: kind.family.into(),
            ready,
            missing,
            parts: vec![ImagePart {
                role: "model".into(),
                label: "Image model".into(),
                present: ready,
                path: Some(model.path.clone()),
                options: Vec::new(),
                status: status_name(ready),
                chosen: false,
                automatic: Some(model.path.clone()),
                choices: Vec::new(),
            }],
            note: "This mflux model folder holds every part it needs.".into(),
        });
    }
    let saved = load_saved(paths, &model.id)?;
    let found = collect_files(&model.path);
    let (partials, files): (Vec<PathBuf>, Vec<PathBuf>) =
        found.into_iter().partition(|file| unfinished(file));
    let mut partials = partials;
    let mut transformer = None;
    let mut text_encoder = None;
    let mut vae = None;
    let mut complete = None;
    let mut family = family_from_name(&model.path);
    let mut saw_transformer = false;
    let mut readable = false;

    let roles: Vec<(&PathBuf, FileRole)> = files
        .iter()
        .map(|file| (file, classify_file(file)))
        .collect();
    if family == "unknown" {
        family = roles
            .iter()
            .filter(|(_, role)| matches!(role, FileRole::Transformer | FileRole::Complete))
            .chain(roles.iter())
            .map(|(file, _)| family_from_file(file))
            .find(|detected| detected != "unknown")
            .unwrap_or(family);
    }
    let mut folder_encoder = None;
    let mut folder_vae = None;
    for (file, role) in roles {
        if role != FileRole::Unknown {
            readable = true;
        }
        match role {
            FileRole::Complete => complete = Some(file.clone()),
            FileRole::Transformer => {
                saw_transformer = true;
                if transformer.is_none() && !is_uncond(file) {
                    transformer = Some(file.clone());
                }
            }
            FileRole::TextEncoder => {
                if text_encoder.is_none() && encoder_matches(file, &family) {
                    text_encoder = Some(file.clone());
                }
                folder_encoder.get_or_insert_with(|| file.clone());
            }
            FileRole::Vae => {
                if vae.is_none() && vae_matches(file, &family) {
                    vae = Some(file.clone());
                }
                folder_vae.get_or_insert_with(|| file.clone());
            }
            FileRole::Unknown => {}
        }
    }
    if model.path.is_dir() && family != "qwen_image21" {
        // A part the user placed in the model's own folder is the intended one.
        text_encoder = text_encoder.or(folder_encoder);
        vae = vae.or(folder_vae);
    }

    if text_encoder.is_none() || vae.is_none() {
        for file in nearby_files(paths, model) {
            if unfinished(&file) {
                partials.push(file);
                continue;
            }
            let role = classify_file(&file);
            if role == FileRole::TextEncoder
                && text_encoder.is_none()
                && encoder_matches(&file, &family)
            {
                text_encoder = Some(file);
            } else if role == FileRole::Vae && vae.is_none() && vae_matches(&file, &family) {
                vae = Some(file);
            }
        }
    }

    let layout = if complete.is_some() && !saw_transformer {
        "single"
    } else if model.path.is_dir() {
        "folder"
    } else if saw_transformer && text_encoder.is_some() && vae.is_some() {
        "split"
    } else if saw_transformer || !readable {
        if readable {
            "incomplete"
        } else {
            "single"
        }
    } else {
        "incomplete"
    };

    if layout == "single" {
        let path = complete.unwrap_or_else(|| model.path.clone());
        let ready = path.exists() && !unfinished(&path);
        return Ok(ImageLayout {
            recommended: None,
            effective: None,
            model_id: model.id.clone(),
            layout: layout.into(),
            family: if family == "unknown" {
                "single".into()
            } else {
                family
            },
            ready,
            missing: if unfinished(&path) {
                vec!["Image model".into()]
            } else {
                Vec::new()
            },
            parts: vec![ImagePart {
                role: "model".into(),
                label: "Image model".into(),
                present: ready,
                status: if unfinished(&path) {
                    INCOMPLETE.into()
                } else {
                    status_name(ready)
                },
                chosen: false,
                automatic: Some(path.clone()),
                choices: Vec::new(),
                path: Some(path),
                options: Vec::new(),
            }],
            note: "This image model is one complete file.".into(),
        });
    }

    if family == "unknown" {
        family = "split".into();
    }
    let transformer_path = transformer.or_else(|| model.path.is_file().then(|| model.path.clone()));
    let mut parts = Vec::new();
    for (role, label, automatic) in [
        ("transformer", "Transformer", transformer_path),
        ("text_encoder", "Text encoder", text_encoder),
        ("vae", "VAE", vae),
    ] {
        let mut item = part(role, label, automatic, saved.get(role), &family);
        if item.path.is_none() {
            mark_unfinished(&mut item, &partials, model, &family);
        }
        parts.push(item);
    }
    let missing: Vec<String> = parts
        .iter()
        .filter(|part| !part.present)
        .map(|part| part.label.clone())
        .collect();
    let ready = missing.is_empty();
    if let Some(projector_family) = projector_family(model, &family) {
        let used = |index: usize| {
            let item: &ImagePart = &parts[index];
            if item.present {
                item.path.clone()
            } else {
                item.automatic.clone()
            }
        };
        let projector = automatic_projector(
            paths,
            model,
            projector_family,
            used(0).as_deref(),
            used(1).as_deref(),
        );
        let mut item = part(
            PROJECTOR_ROLE,
            "Vision projector",
            projector,
            saved.get(PROJECTOR_ROLE),
            projector_family,
        );
        if item.path.is_none() {
            mark_unfinished(&mut item, &partials, model, projector_family);
        }
        parts.push(item);
    }
    let note = if ready {
        "This image model is a split set. The transformer, text encoder, and VAE are present."
            .into()
    } else {
        format!("This image model is missing: {}.", missing.join(", "))
    };
    Ok(ImageLayout {
        recommended: None,
        effective: None,
        model_id: model.id.clone(),
        layout: if ready && layout == "incomplete" {
            "split".into()
        } else {
            layout.into()
        },
        family,
        ready,
        missing,
        parts,
        note,
    })
}

pub fn launch_for(paths: &AppPaths, model: &InstalledModel) -> Result<ImageLaunch> {
    let layout = inspect_image_model(paths, model)?;
    if !layout.ready {
        return Err(Error::msg(format!(
            "image model is missing {}",
            layout.missing.join(", ")
        )));
    }
    if layout.layout == "single" {
        let path = layout
            .parts
            .first()
            .and_then(|part| part.path.clone())
            .unwrap_or_else(|| model.path.clone());
        return Ok(ImageLaunch::single(&path));
    }
    let diffusion = path_for(&layout, "transformer").unwrap_or_else(|| model.path.clone());
    Ok(ImageLaunch {
        split: true,
        diffusion,
        text_encoder: path_for(&layout, "text_encoder"),
        vae: path_for(&layout, "vae"),
        sampling: if layout.family == "qwen_image21" || family_defaults(&layout.family).is_some() {
            "euler".into()
        } else {
            "euler_a".into()
        },
        blank_negative: layout.family == "qwen_image21",
        reference: false,
        extra_references: Vec::new(),
        vision_projector: None,
        qwen_edit: false,
    })
}

/// Recommended steps and guidance for families other than Qwen Image 2.1.
pub fn family_defaults(family: &str) -> Option<(u32, f32)> {
    match family {
        "ideogram46" => Some((12, 1.0)),
        "ideogram4" => Some((20, 7.0)),
        "z_image_turbo" => Some((8, 1.0)),
        "z_image" => Some((28, 5.0)),
        "flux2" => Some((28, 1.0)),
        "flux2_klein4" | "flux2_klein9" => Some((4, 1.0)),
        "flux3" => Some((16, 1.0)),
        _ => None,
    }
}

pub fn fit_settings(settings: &mut Settings, layout: &ImageLayout) {
    let (steps, cfg) = if layout.family == "qwen_image21" {
        (QWEN_IMAGE_21_STEPS, QWEN_IMAGE_21_CFG)
    } else if let Some(defaults) = family_defaults(&layout.family) {
        defaults
    } else {
        return;
    };
    if settings.image_steps == 4 && (settings.image_cfg - 1.0).abs() < f32::EPSILON {
        settings.image_steps = steps;
        settings.image_cfg = cfg;
    }
    if settings.image_width == 512 && settings.image_height == 512 {
        settings.image_width = QWEN_IMAGE_21_SIZE;
        settings.image_height = QWEN_IMAGE_21_SIZE;
    }
    settings.image_width = round_32(settings.image_width);
    settings.image_height = round_32(settings.image_height);
}

/// Fills in the recommended and effective image settings for this model.
#[allow(clippy::too_many_arguments)]
pub fn describe_settings(
    layout: &mut ImageLayout,
    model: &InstalledModel,
    weights: u64,
    settings: &Settings,
    hardware: &crate::hardware::HardwareInfo,
    device: crate::hardware::DeviceKind,
    limit: u64,
) {
    let fit = |base: &Settings| {
        let mut fitted = base.clone();
        crate::resources::size_image(&mut fitted, layout, model, hardware, device, weights, limit);
        if crate::references::is_qwen_edit(model) {
            let defaults = base.image_steps == 4
                && ((base.image_cfg - 1.0).abs() < f32::EPSILON
                    || (base.image_cfg - 1.4).abs() < f32::EPSILON);
            if defaults && !crate::references::is_qwen_edit_turbo(model) {
                fitted.image_steps = if base.adapt { 20 } else { 40 };
                fitted.image_cfg = 2.5;
            }
            fitted.image_width = (fitted.image_width / 16).max(1) * 16;
            fitted.image_height = (fitted.image_height / 16).max(1) * 16;
        }
        ImageSettings::of(&fitted)
    };
    let defaults = Settings::default();
    let plain = Settings {
        image_steps: defaults.image_steps,
        image_cfg: defaults.image_cfg,
        image_width: defaults.image_width,
        image_height: defaults.image_height,
        ..settings.clone()
    };
    let (recommended, effective) = (fit(&plain), fit(settings));
    layout.recommended = Some(recommended);
    layout.effective = Some(effective);
}

pub fn companion_allowed(family: &str, role: &str, repo: &str, file: &str) -> bool {
    if repo.trim().is_empty() || file.contains("..") || file.starts_with('/') {
        return false;
    }
    if role == PROJECTOR_ROLE {
        let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
        return is_projector_name(&name)
            && matches!(family, "qwen_image21" | "qwen_edit")
            && projector_fits(&name, &repo.to_ascii_lowercase(), family);
    }
    if companion_options(family, role)
        .iter()
        .any(|option| option.repo == repo && option.file == file)
    {
        return true;
    }
    let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    let Some((encoder, vae)) = family_parts(family) else {
        return false;
    };
    match role {
        "text_encoder" => {
            name.ends_with(".gguf") && !name.contains("mmproj") && encoder.matches(&name)
        }
        "vae" => name.ends_with(".safetensors") && vae.matches(&name),
        _ => false,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoder {
    Qwen3Vl8,
    Qwen3Vl4,
    Qwen25Vl7,
    Qwen34,
    Qwen38,
    MistralSmall,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Vae {
    QwenImage21,
    QwenImage,
    Flux2,
    Flux1,
}

fn compact(name: &str) -> String {
    name.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .collect()
}

fn family_parts(family: &str) -> Option<(Encoder, Vae)> {
    Some(match family {
        "qwen_image21" => (Encoder::Qwen3Vl8, Vae::QwenImage21),
        "qwen_image" => (Encoder::Qwen25Vl7, Vae::QwenImage),
        "ideogram46" | "ideogram4" => (Encoder::Qwen3Vl8, Vae::Flux2),
        "z_image" | "z_image_turbo" => (Encoder::Qwen34, Vae::Flux1),
        "flux2" => (Encoder::MistralSmall, Vae::Flux2),
        "flux2_klein4" => (Encoder::Qwen34, Vae::Flux2),
        "flux2_klein9" => (Encoder::Qwen38, Vae::Flux2),
        "flux3" => (Encoder::Qwen3Vl4, Vae::Flux2),
        _ => return None,
    })
}

impl Encoder {
    fn matches(self, name: &str) -> bool {
        let key = compact(name);
        let qwen3vl = key.contains("qwen3vl");
        match self {
            Self::Qwen3Vl8 => qwen3vl && !key.contains("qwen3vl4b") && !key.contains("qwen3vl2b"),
            Self::Qwen3Vl4 => qwen3vl && key.contains("4b"),
            Self::Qwen25Vl7 => key.contains("qwen25vl") || key.contains("qwen2vl"),
            Self::Qwen34 => !qwen3vl && key.contains("qwen34b"),
            Self::Qwen38 => !qwen3vl && key.contains("qwen38b"),
            Self::MistralSmall => key.contains("mistralsmall") || key.contains("mistral3small"),
        }
    }

    /// Choices from the highest quality down.
    fn options(self) -> Vec<ImagePartOption> {
        let rows: &[(&str, &str, &str, u64)] = match self {
            Self::Qwen3Vl8 => &[
                (
                    "Qwen3-VL 8B Instruct abliterated F16",
                    "mradermacher/Qwen3-VL-8B-Instruct-abliterated-GGUF",
                    "Qwen3-VL-8B-Instruct-abliterated.f16.gguf",
                    16_388_045_888,
                ),
                (
                    "Qwen3-VL 8B Instruct abliterated Q8_0",
                    "mradermacher/Qwen3-VL-8B-Instruct-abliterated-GGUF",
                    "Qwen3-VL-8B-Instruct-abliterated.Q8_0.gguf",
                    8_709_520_448,
                ),
                (
                    "Qwen3-VL 8B Instruct Q8_0",
                    "Qwen/Qwen3-VL-8B-Instruct-GGUF",
                    "Qwen3VL-8B-Instruct-Q8_0.gguf",
                    8_709_519_456,
                ),
                (
                    "Qwen3-VL 8B Instruct Q4_K_M",
                    "Qwen/Qwen3-VL-8B-Instruct-GGUF",
                    "Qwen3VL-8B-Instruct-Q4_K_M.gguf",
                    5_027_784_800,
                ),
            ],
            Self::Qwen3Vl4 => &[
                (
                    "Qwen3-VL 4B Instruct F16",
                    "Qwen/Qwen3-VL-4B-Instruct-GGUF",
                    "Qwen3VL-4B-Instruct-F16.gguf",
                    8_051_286_144,
                ),
                (
                    "Qwen3-VL 4B Instruct Q8_0",
                    "Qwen/Qwen3-VL-4B-Instruct-GGUF",
                    "Qwen3VL-4B-Instruct-Q8_0.gguf",
                    4_280_406_144,
                ),
                (
                    "Qwen3-VL 4B Instruct Q4_K_M",
                    "Qwen/Qwen3-VL-4B-Instruct-GGUF",
                    "Qwen3VL-4B-Instruct-Q4_K_M.gguf",
                    2_497_281_664,
                ),
            ],
            Self::Qwen25Vl7 => &[
                (
                    "Qwen2.5-VL 7B Instruct F16",
                    "mradermacher/Qwen2.5-VL-7B-Instruct-GGUF",
                    "Qwen2.5-VL-7B-Instruct.f16.gguf",
                    15_237_852_160,
                ),
                (
                    "Qwen2.5-VL 7B Instruct Q8_0",
                    "mradermacher/Qwen2.5-VL-7B-Instruct-GGUF",
                    "Qwen2.5-VL-7B-Instruct.Q8_0.gguf",
                    8_098_524_160,
                ),
                (
                    "Qwen2.5-VL 7B Instruct Q4_K_M",
                    "mradermacher/Qwen2.5-VL-7B-Instruct-GGUF",
                    "Qwen2.5-VL-7B-Instruct.Q4_K_M.gguf",
                    4_683_072_512,
                ),
            ],
            Self::Qwen34 => &[
                (
                    "Qwen3 4B BF16",
                    "unsloth/Qwen3-4B-GGUF",
                    "Qwen3-4B-BF16.gguf",
                    8_051_285_536,
                ),
                (
                    "Qwen3 4B Q8_0",
                    "unsloth/Qwen3-4B-GGUF",
                    "Qwen3-4B-Q8_0.gguf",
                    4_280_405_792,
                ),
                (
                    "Qwen3 4B Q4_K_M",
                    "unsloth/Qwen3-4B-GGUF",
                    "Qwen3-4B-Q4_K_M.gguf",
                    2_497_281_312,
                ),
            ],
            Self::Qwen38 => &[
                (
                    "Qwen3 8B BF16",
                    "unsloth/Qwen3-8B-GGUF",
                    "Qwen3-8B-BF16.gguf",
                    16_388_044_384,
                ),
                (
                    "Qwen3 8B Q8_0",
                    "unsloth/Qwen3-8B-GGUF",
                    "Qwen3-8B-Q8_0.gguf",
                    8_709_519_168,
                ),
                (
                    "Qwen3 8B Q4_K_M",
                    "unsloth/Qwen3-8B-GGUF",
                    "Qwen3-8B-Q4_K_M.gguf",
                    5_027_784_512,
                ),
            ],
            Self::MistralSmall => &[
                (
                    "Mistral Small 3.2 24B BF16",
                    "unsloth/Mistral-Small-3.2-24B-Instruct-2506-GGUF",
                    "Mistral-Small-3.2-24B-Instruct-2506-BF16.gguf",
                    47_153_532_160,
                ),
                (
                    "Mistral Small 3.2 24B Q8_0",
                    "unsloth/Mistral-Small-3.2-24B-Instruct-2506-GGUF",
                    "Mistral-Small-3.2-24B-Instruct-2506-Q8_0.gguf",
                    25_054_793_248,
                ),
                (
                    "Mistral Small 3.2 24B Q4_K_M",
                    "unsloth/Mistral-Small-3.2-24B-Instruct-2506-GGUF",
                    "Mistral-Small-3.2-24B-Instruct-2506-Q4_K_M.gguf",
                    14_333_922_848,
                ),
            ],
        };
        rows.iter()
            .map(|(label, repo, file, size)| option("text_encoder", label, repo, file, *size))
            .collect()
    }
}

impl Vae {
    fn matches(self, name: &str) -> bool {
        let key = compact(name);
        let qwen21 = key.contains("qwenimage21");
        let named =
            key.contains("vae") || key.ends_with("aesafetensors") || key.contains("flux2ae");
        if !named {
            return false;
        }
        match self {
            Self::QwenImage21 => qwen21,
            Self::QwenImage => key.contains("qwenimage") && !qwen21,
            Self::Flux2 => key.contains("flux2") || key.contains("ideogram"),
            Self::Flux1 => {
                key == "aesafetensors" || key.contains("flux1") || key.contains("zimage")
            }
        }
    }

    fn option(self) -> ImagePartOption {
        let (label, repo, file, size) = match self {
            Self::QwenImage21 => (
                "Qwen Image 2.1 VAE BF16",
                "Comfy-Org/Qwen-Image-2.1",
                "vae/qwen_image_2.1_vae_bf16.safetensors",
                675_509_688,
            ),
            Self::QwenImage => (
                "Qwen Image VAE",
                "Comfy-Org/Qwen-Image_ComfyUI",
                "split_files/vae/qwen_image_vae.safetensors",
                253_806_246,
            ),
            Self::Flux2 => (
                "FLUX.2 VAE",
                "Comfy-Org/flux2-klein-4B",
                "split_files/vae/flux2-vae.safetensors",
                336_211_292,
            ),
            Self::Flux1 => (
                "FLUX VAE",
                "Comfy-Org/z_image_turbo",
                "split_files/vae/ae.safetensors",
                335_304_388,
            ),
        };
        option("vae", label, repo, file, size)
    }
}

fn option(role: &str, label: &str, repo: &str, file: &str, size_bytes: u64) -> ImagePartOption {
    ImagePartOption {
        role: role.into(),
        label: label.into(),
        repo: repo.into(),
        file: file.into(),
        size_bytes,
    }
}

/// Keeps the encoder choices that fit beside the transformer on this machine,
/// with the best fitting choice first.
pub fn fit_options(layout: &mut ImageLayout, hardware: &crate::hardware::HardwareInfo) {
    let transformer = path_for(layout, "transformer")
        .filter(|path| part_status(path) == PRESENT)
        .map(|path| crate::resources::path_bytes(&path))
        .unwrap_or(0);
    let gpu = hardware
        .gpu
        .as_ref()
        .and_then(|gpu| gpu.memory_bytes)
        .filter(|bytes| *bytes > 0);
    let memory = gpu.unwrap_or(hardware.ram_bytes / 100 * 85);
    if memory == 0 {
        return;
    }
    let room = memory
        .saturating_sub(transformer)
        .saturating_sub(2 * crate::resources::GIB);
    for part in &mut layout.parts {
        if part.role != "text_encoder" || part.options.is_empty() {
            continue;
        }
        let smallest = part.options.last().cloned();
        let (mut fitting, larger): (Vec<_>, Vec<_>) = part
            .options
            .drain(..)
            .partition(|option| option.size_bytes <= room);
        if fitting.is_empty() {
            fitting.extend(smallest);
        }
        // sd.cpp can keep weights in system memory, so a larger encoder also works
        // when it alone fits the GPU and the whole set fits in RAM.
        let alone = memory.saturating_sub(2 * crate::resources::GIB);
        let system = hardware.ram_bytes / 4 * 3;
        for option in larger {
            if option.size_bytes <= alone
                && option.size_bytes.saturating_add(transformer) <= system
                && !fitting.contains(&option)
            {
                fitting.push(option);
            }
        }
        part.options = fitting;
    }
}

pub fn remember_part(
    paths: &AppPaths,
    model_id: &str,
    role: &str,
    path: &Path,
) -> Result<ImageLayout> {
    if !path.is_file() {
        return Err(Error::msg("that image part is not a file"));
    }
    let model = model_by_installed(paths, model_id)?;
    let layout = inspect_image_model(paths, &model)?;
    let role = normalize_role(role)?;
    let family = if role == PROJECTOR_ROLE {
        projector_family(&model, &layout.family).unwrap_or("")
    } else {
        layout.family.as_str()
    };
    if !part_matches(path, role, family) {
        return Err(Error::msg(format!("that file is not a matching {role}")));
    }
    let mut saved = load_saved(paths, model_id)?;
    *saved.slot(role)? = Some(path.to_path_buf());
    save_saved(paths, model_id, &saved)?;
    inspect_image_model(paths, &model)
}

/// An unfinished download, such as `encoder.gguf.part`.
pub fn unfinished(path: &Path) -> bool {
    let name = file_name(path);
    [
        ".part",
        ".part.json",
        ".partial",
        ".crdownload",
        ".incomplete",
    ]
    .iter()
    .any(|suffix| name.ends_with(suffix))
}

fn finished_name(path: &Path) -> Option<PathBuf> {
    let name = file_name(path);
    let base = [".part", ".partial", ".crdownload", ".incomplete"]
        .iter()
        .find_map(|suffix| name.strip_suffix(suffix))?;
    Some(PathBuf::from(if base.contains('.') {
        base.to_string()
    } else {
        format!("{base}.gguf")
    }))
}

fn mark_unfinished(
    item: &mut ImagePart,
    partials: &[PathBuf],
    model: &InstalledModel,
    family: &str,
) {
    let found = partials.iter().find(|partial| {
        let Some(name) = finished_name(partial) else {
            return false;
        };
        let own = partial.parent() == Some(model.path.as_path());
        // A growing GGUF changes its cache key on every write. Never open it
        // to parse tensor metadata during a status refresh.
        let filename = file_name(&name);
        if is_projector_name(&filename) {
            let folder = partial.parent().map(file_name).unwrap_or_default();
            return item.role == PROJECTOR_ROLE && projector_fits(&filename, &folder, family);
        }
        let encoder = encoder_name(&filename)
            || filename.contains("text_encoder")
            || filename.contains("text-encoder");
        let vae = filename.contains("vae")
            || filename.ends_with("ae.safetensors")
            || filename.contains("flux2_ae");
        match item.role.as_str() {
            "transformer" => own && weight_file(&name) && !encoder && !vae && !is_uncond(partial),
            "text_encoder" => encoder && encoder_matches(&name, family),
            "vae" => vae && vae_matches(&name, family),
            _ => false,
        }
    });
    if let Some(partial) = found {
        item.path = Some(partial.clone());
        item.status = INCOMPLETE.into();
    }
}

fn part_status(path: &Path) -> &'static str {
    if unfinished(path) {
        INCOMPLETE
    } else if path.is_file() {
        PRESENT
    } else {
        MISSING
    }
}

fn weight_file(path: &Path) -> bool {
    let name = file_name(path);
    [".gguf", ".safetensors", ".sft", ".ckpt"]
        .iter()
        .any(|suffix| name.ends_with(suffix))
}

/// Reports whether a file can be chosen as an image model part.
pub fn check_part_text(path: &str) -> ImagePartCheck {
    check_part(Path::new(clean_path(path)))
}

fn clean_path(path: &str) -> &str {
    path.trim().trim_matches('"').trim()
}

fn check_part(path: &Path) -> ImagePartCheck {
    let mut status = part_status(path);
    if status == PRESENT
        && !weight_file(path)
        && tensor_names(path).is_none_or(|names| names.is_empty())
    {
        status = "unsupported";
    }
    ImagePartCheck {
        path: path.to_path_buf(),
        status: status.into(),
    }
}

/// Saves the user's choices for several parts at once. An empty path goes back to the automatic choice.
pub fn choose_parts(paths: &AppPaths, model_id: &str, choices: &[(String, String)]) -> Result<()> {
    let saved = checked_choices(paths, model_id, choices)?;
    save_saved(paths, model_id, &saved)
}

pub fn check_choices(paths: &AppPaths, model_id: &str, choices: &[(String, String)]) -> Result<()> {
    checked_choices(paths, model_id, choices).map(|_| ())
}

fn checked_choices(
    paths: &AppPaths,
    model_id: &str,
    choices: &[(String, String)],
) -> Result<SavedParts> {
    let model = model_by_installed(paths, model_id)?;
    let layout = inspect_image_model(paths, &model)?;
    let mut saved = load_saved(paths, model_id)?;
    for (role, path) in choices {
        let role = normalize_role(role)?;
        if !layout.parts.iter().any(|part| part.role == role) {
            return Err(Error::msg(format!(
                "this image model does not use a {role}"
            )));
        }
        let path = clean_path(path);
        let slot = saved.slot(role)?;
        if path.is_empty() || path.eq_ignore_ascii_case("auto") {
            *slot = None;
            continue;
        }
        let path = std::path::absolute(path)?;
        match check_part(&path).status.as_str() {
            PRESENT => *slot = Some(path),
            INCOMPLETE => return Err(Error::msg("that image part is an unfinished download")),
            MISSING => return Err(Error::msg("that image part is not a file")),
            _ => {
                return Err(Error::msg(
                    "that file is not a GGUF or safetensors model file",
                ))
            }
        }
    }
    Ok(saved)
}

/// Lists the compatible files already on this computer for each part.
pub fn list_choices(paths: &AppPaths, model: &InstalledModel, layout: &mut ImageLayout) {
    if layout.layout == "single" {
        return;
    }
    let mut files = collect_files(&model.path);
    files.extend(nearby_files(paths, model));
    for item in crate::models::load_installed(paths).unwrap_or_default() {
        if !item.path.starts_with(paths.models_dir()) {
            collect_into_any(&item.path, &mut files);
        }
    }
    files.retain(|file| {
        weight_file(file)
            && crate::download_options::shard_of(&file_name(file))
                .is_none_or(|(_, index, _)| index == 1)
    });
    files.sort();
    files.dedup();
    let projectors = projector_family(model, &layout.family).unwrap_or("");
    for part in &mut layout.parts {
        let family = if part.role == PROJECTOR_ROLE {
            projectors
        } else {
            layout.family.as_str()
        };
        let mut found: Vec<PathBuf> = files
            .iter()
            .filter(|file| choice_fits(file, &part.role, family))
            .cloned()
            .collect();
        if let Some(automatic) = &part.automatic {
            if !found.contains(automatic) {
                found.insert(0, automatic.clone());
            }
        }
        part.choices = found
            .into_iter()
            .map(|path| ImagePartChoice {
                name: path
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
                size_bytes: crate::resources::path_bytes(&path),
                path,
            })
            .collect();
    }
}

fn choice_fits(path: &Path, role: &str, family: &str) -> bool {
    if role == "transformer" {
        if classify_file(path) != FileRole::Transformer || is_uncond(path) {
            return false;
        }
        let other = cached_family(path);
        return other == family || (other == "unknown" && family == "split");
    }
    part_matches(path, role, family)
}

pub fn companion_options(family: &str, role: &str) -> Vec<ImagePartOption> {
    if role.trim() == PROJECTOR_ROLE {
        let rows: &[(&str, &str, &str, u64)] = match family {
            "qwen_image21" => &[
                (
                    "Qwen3-VL 8B projector F16",
                    "Qwen/Qwen3-VL-8B-Instruct-GGUF",
                    "mmproj-Qwen3VL-8B-Instruct-F16.gguf",
                    1_159_029_824,
                ),
                (
                    "Qwen3-VL 8B projector Q8_0",
                    "Qwen/Qwen3-VL-8B-Instruct-GGUF",
                    "mmproj-Qwen3VL-8B-Instruct-Q8_0.gguf",
                    752_289_728,
                ),
            ],
            "qwen_edit" => &[
                (
                    "Qwen2.5-VL 7B projector F16",
                    "mradermacher/Qwen2.5-VL-7B-Instruct-GGUF",
                    "Qwen2.5-VL-7B-Instruct.mmproj-f16.gguf",
                    1_354_162_912,
                ),
                (
                    "Qwen2.5-VL 7B projector Q8_0",
                    "mradermacher/Qwen2.5-VL-7B-Instruct-GGUF",
                    "Qwen2.5-VL-7B-Instruct.mmproj-Q8_0.gguf",
                    853_119_712,
                ),
            ],
            _ => &[],
        };
        return rows
            .iter()
            .map(|(label, repo, file, size)| option(PROJECTOR_ROLE, label, repo, file, *size))
            .collect();
    }
    let Some((encoder, vae)) = family_parts(family) else {
        return Vec::new();
    };
    match role.trim() {
        "text_encoder" => encoder.options(),
        "vae" => vec![vae.option()],
        _ => Vec::new(),
    }
}

pub fn companion_url(repo: &str, file: &str) -> String {
    format!("https://huggingface.co/{repo}/resolve/main/{file}")
}

pub fn companion_dest(paths: &AppPaths, model_id: &str, file: &str) -> PathBuf {
    let name = file.rsplit('/').next().unwrap_or(file);
    paths
        .models_dir()
        .join("image-parts")
        .join(safe_id(model_id))
        .join(name)
}

/// The vision projector lets a Qwen image model read reference photos.
pub const PROJECTOR_ROLE: &str = "vision_projector";

pub fn projector_family_of(paths: &AppPaths, model_id: &str) -> Result<&'static str> {
    let model = model_by_installed(paths, model_id)?;
    let layout = inspect_image_model(paths, &model)?;
    projector_family(&model, &layout.family)
        .ok_or_else(|| Error::msg("this image model does not use a vision projector"))
}

/// The family whose vision projector this model uses for reference photos.
pub fn projector_family(model: &InstalledModel, family: &str) -> Option<&'static str> {
    if crate::references::is_qwen_edit(model) {
        Some("qwen_edit")
    } else if family == "qwen_image21" || crate::references::is_qwen21(model) {
        Some("qwen_image21")
    } else {
        None
    }
}

fn is_projector_name(name: &str) -> bool {
    name.ends_with(".gguf") && name.contains("mmproj")
}

fn projector_named(key: &str, family: &str) -> bool {
    if family == "qwen_image21" {
        Encoder::Qwen3Vl8.matches(key)
    } else {
        key.contains("qwen25vl")
    }
}

/// A projector fits when its name, or the repository or folder holding a generic one, is the right encoder.
fn projector_fits(name: &str, holder: &str, family: &str) -> bool {
    let key = compact(name);
    if key.contains("qwen") {
        return projector_named(&key, family);
    }
    let holder = compact(holder);
    let names_encoder = [
        "qwen3vl", "qwen25vl", "gemma", "llama", "mistral", "smolvlm", "cohere",
    ]
    .iter()
    .any(|encoder| holder.contains(encoder));
    !names_encoder || projector_named(&holder, family)
}

/// Finds the vision projector beside the model, in its parts folder, or anywhere in the models folder.
pub fn find_projector(
    paths: &AppPaths,
    model: &InstalledModel,
    family: &str,
    diffusion: Option<&Path>,
    text_encoder: Option<&Path>,
) -> Option<PathBuf> {
    if let Some(saved) = load_saved(paths, &model.id)
        .ok()
        .and_then(|saved| saved.vision_projector)
    {
        return (part_status(&saved) == PRESENT).then_some(saved);
    }
    automatic_projector(paths, model, family, diffusion, text_encoder)
}

fn automatic_projector(
    paths: &AppPaths,
    model: &InstalledModel,
    family: &str,
    diffusion: Option<&Path>,
    text_encoder: Option<&Path>,
) -> Option<PathBuf> {
    let own = companion_dest(paths, &model.id, "mmproj.gguf");
    let own = own.parent().map(Path::to_path_buf);
    let mut dirs: Vec<PathBuf> = own.iter().cloned().collect();
    for path in [text_encoder, diffusion, Some(model.path.as_path())]
        .into_iter()
        .flatten()
    {
        let dir = if path.is_dir() {
            Some(path)
        } else {
            path.parent()
        };
        if let Some(dir) = dir {
            if !dirs.iter().any(|known| known == dir) {
                dirs.push(dir.to_path_buf());
            }
        }
    }
    for dir in &dirs {
        for path in collect_files(dir) {
            let name = file_name(&path);
            if !is_projector_name(&name) {
                continue;
            }
            let key = compact(&name);
            let dedicated = *dir != paths.models_dir()
                && (model.path == *dir
                    || model.path.parent() == Some(dir.as_path())
                    || own.as_ref() == Some(dir));
            let generic = name.starts_with("mmproj") && !key.contains("qwen");
            if projector_named(&key, family) || (dedicated && generic) {
                return Some(path);
            }
        }
    }
    // Encoders and projectors downloaded on their own, or shared from another image model.
    let mut shared = Vec::new();
    collect_into(&paths.models_dir(), &mut shared, 0);
    if let Ok(installed) = crate::models::load_installed(paths) {
        for item in installed {
            if !item.path.starts_with(paths.models_dir()) {
                collect_into_any(&item.path, &mut shared);
            }
        }
    }
    shared.retain(|path| is_projector_name(&file_name(path)));
    shared.sort();
    shared.dedup();
    let named = shared
        .iter()
        .find(|path| projector_named(&compact(&file_name(path)), family));
    named.cloned().or_else(|| {
        shared.into_iter().find(|path| {
            let key = compact(&file_name(path));
            !key.contains("qwen")
                && path
                    .parent()
                    .is_some_and(|dir| projector_named(&compact(&file_name(dir)), family))
        })
    })
}

fn collect_into_any(path: &Path, files: &mut Vec<PathBuf>) {
    if path.is_dir() {
        files.extend(collect_files(path));
    } else if path.is_file() {
        files.push(path.to_path_buf());
    }
}

fn part(
    role: &str,
    label: &str,
    automatic: Option<PathBuf>,
    saved: Option<PathBuf>,
    family: &str,
) -> ImagePart {
    let automatic = automatic.filter(|path| part_status(path) == PRESENT);
    let chosen = saved.is_some();
    let path = saved.or_else(|| automatic.clone());
    let status = path.as_deref().map_or(MISSING, part_status);
    let present = status == PRESENT;
    ImagePart {
        role: role.into(),
        label: label.into(),
        present,
        path,
        options: if present {
            Vec::new()
        } else {
            companion_options(family, role)
        },
        status: status.into(),
        chosen,
        automatic,
        choices: Vec::new(),
    }
}

fn path_for(layout: &ImageLayout, role: &str) -> Option<PathBuf> {
    layout
        .parts
        .iter()
        .find(|part| part.role == role)
        .and_then(|part| part.path.clone())
}

fn model_by_installed(paths: &AppPaths, model_id: &str) -> Result<InstalledModel> {
    crate::models::load_installed(paths)?
        .into_iter()
        .find(|model| model.id == model_id)
        .ok_or_else(|| Error::msg("image model is not installed"))
}

pub fn normalize_part_role(role: &str) -> Result<&'static str> {
    normalize_role(role)
}

fn normalize_role(role: &str) -> Result<&'static str> {
    match compact(&role.to_ascii_lowercase()).as_str() {
        "textencoder" | "encoder" | "llm" => Ok("text_encoder"),
        "vae" => Ok("vae"),
        "transformer" | "diffusionmodel" => Ok("transformer"),
        "visionprojector" | "projector" | "mmproj" | "llmvision" => Ok(PROJECTOR_ROLE),
        _ => Err(Error::msg("unknown image part")),
    }
}

fn part_matches(path: &Path, role: &str, family: &str) -> bool {
    if role == PROJECTOR_ROLE {
        let name = file_name(path);
        let folder = path.parent().map(file_name).unwrap_or_default();
        return !family.is_empty()
            && is_projector_name(&name)
            && projector_fits(&name, &folder, family);
    }
    match (classify_file(path), role) {
        (FileRole::TextEncoder, "text_encoder") => encoder_matches(path, family),
        (FileRole::Vae, "vae") => vae_matches(path, family),
        (FileRole::Transformer, "transformer") => true,
        (FileRole::Complete, "transformer") => true,
        _ => false,
    }
}

fn encoder_matches(path: &Path, family: &str) -> bool {
    family_parts(family).is_none_or(|(encoder, _)| encoder.matches(&file_name(path)))
}

fn vae_matches(path: &Path, family: &str) -> bool {
    family_parts(family).is_none_or(|(_, vae)| vae.matches(&file_name(path)))
}

fn is_uncond(path: &Path) -> bool {
    file_name(path).contains("uncond")
}

/// The separate unconditional transformer that Ideogram 4 keeps beside its main one.
pub fn uncond_transformer(diffusion: &Path) -> Option<PathBuf> {
    if family_from_file(diffusion) != "ideogram4" {
        return None;
    }
    collect_files(diffusion.parent()?).into_iter().find(|file| {
        is_uncond(file) && !unfinished(file) && classify_file(file) == FileRole::Transformer
    })
}

fn family_from_name(path: &Path) -> String {
    let key = compact(&file_name(path));
    let family = if key.contains("qwenimage21") {
        "qwen_image21"
    } else if key.contains("qwenimage") {
        "qwen_image"
    } else if key.contains("ideogram46") {
        "ideogram46"
    } else if key.contains("ideogram4") {
        "ideogram4"
    } else if key.contains("zimageturbo") {
        "z_image_turbo"
    } else if key.contains("zimage") {
        "z_image"
    } else if key.contains("flux2klein") && key.contains("9b") {
        "flux2_klein9"
    } else if key.contains("flux2klein") {
        "flux2_klein4"
    } else if key.contains("flux2dev") {
        "flux2"
    } else if key.contains("flux3") {
        "flux3"
    } else {
        "unknown"
    };
    family.into()
}

fn family_from_file(path: &Path) -> String {
    let named = family_from_name(path);
    if named != "unknown" {
        return named;
    }
    let arch = gguf_architecture(path).unwrap_or_default();
    match arch.as_str() {
        "qwen_image21" | "qwen_image_21" => return "qwen_image21".into(),
        "qwen_image" => return "qwen_image".into(),
        _ => {}
    }
    let named = family_from_name(Path::new(&arch));
    if named != "unknown" {
        return named;
    }
    if classify_file(path) != FileRole::Transformer {
        return named;
    }
    let tensors = tensor_names(path).unwrap_or_default();
    let has = |needle: &str| tensors.iter().any(|name| name.contains(needle));
    if has("embed_image_indicator") && has("llm_cond_proj") {
        if has("ref_latent_proj") {
            "ideogram46".into()
        } else {
            "ideogram4".into()
        }
    } else {
        named
    }
}

fn classify_file(path: &Path) -> FileRole {
    if let Some(role) = cached_role(path) {
        return role;
    }
    let role = classify_file_uncached(path);
    remember_role(path, role);
    role
}

fn classify_file_uncached(path: &Path) -> FileRole {
    let name = file_name(path);
    if name.contains("mmproj") {
        return FileRole::Unknown;
    }
    if name.contains("vae") || name == "ae.safetensors" || name.contains("flux2_ae") {
        return FileRole::Vae;
    }
    let role = gguf_architecture(path)
        .and_then(|arch| architecture_role(&arch.to_ascii_lowercase()))
        .or_else(|| tensor_names(path).and_then(|tensors| tensor_role(&tensors)));
    if let Some(role) = role {
        return role;
    }
    if name.contains("qwen3vl")
        || name.contains("qwen3-vl")
        || name.contains("text_encoder")
        || name.contains("text-encoder")
    {
        return FileRole::TextEncoder;
    }
    FileRole::Unknown
}

fn tensor_role(tensors: &[String]) -> Option<FileRole> {
    let joined = tensors.join("\n").to_ascii_lowercase();
    let has_conditioner = joined.contains("conditioner.")
        || joined.contains("text_encoders.")
        || joined.contains("cond_stage_model.");
    let has_vae = joined.contains("first_stage_model.") || joined.contains("vae.");
    let has_transformer = [
        "transformer_blocks.",
        "diffusion_model.",
        "double_blocks.",
        "single_blocks.",
        "joint_blocks.",
        "double_stream_blocks.",
        "single_stream_blocks.",
        "embed_image_indicator",
        "llm_cond_proj",
        "adaln_modulation",
        "t_embedding",
        "t_embedder",
        "time_embed",
        "timestep_embed",
        "noise_refiner",
        "cap_embedder",
        "x_embedder",
        "img_in.",
        "context_embedder",
        "input_blocks.",
    ]
    .iter()
    .any(|marker| joined.contains(marker));
    if has_conditioner && has_vae && (has_transformer || joined.contains("denoiser.")) {
        Some(FileRole::Complete)
    } else if has_transformer && !has_conditioner && !has_vae {
        Some(FileRole::Transformer)
    } else if joined.contains("embed_tokens") || joined.contains("token_embd") {
        Some(FileRole::TextEncoder)
    } else if has_vae && !has_transformer {
        Some(FileRole::Vae)
    } else {
        None
    }
}

fn collect_files(path: &Path) -> Vec<PathBuf> {
    if path.is_file() {
        return vec![path.to_path_buf()];
    }
    let mut files = Vec::new();
    let Ok(entries) = std::fs::read_dir(path) else {
        return files;
    };
    for entry in entries.flatten() {
        let child = entry.path();
        if child.is_file() {
            files.push(child);
        }
    }
    files.sort();
    files
}

fn nearby_files(paths: &AppPaths, model: &InstalledModel) -> Vec<PathBuf> {
    let model_path = model.path.as_path();
    let mut files = Vec::new();
    let own = companion_dest(paths, &model.id, "part");
    if let Some(dir) = own.parent() {
        collect_into(dir, &mut files, 3);
    }
    if let Some(parent) = model_path.parent() {
        files.extend(collect_files(parent));
    }
    let mut roots = vec![paths.models_dir()];
    if let Some(parent) = model_path.parent() {
        roots.push(parent.to_path_buf());
    }
    for root in roots {
        collect_into(&root, &mut files, 0);
    }
    files
}

fn collect_into(dir: &Path, files: &mut Vec<PathBuf>, depth: u8) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            files.push(path);
        } else if path.is_dir() {
            collect_into(&path, files, depth + 1);
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn round_32(value: u32) -> u32 {
    let rounded = ((value + 16) / 32) * 32;
    rounded.max(32)
}

fn safe_id(model_id: &str) -> String {
    model_id
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect()
}

fn parts_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("image-parts.json")
}

fn load_all(paths: &AppPaths) -> Result<HashMap<String, SavedParts>> {
    let path = parts_path(paths);
    if !path.exists() {
        return Ok(HashMap::new());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

fn load_saved(paths: &AppPaths, model_id: &str) -> Result<SavedParts> {
    Ok(load_all(paths)?.remove(model_id).unwrap_or_default())
}

fn save_saved(paths: &AppPaths, model_id: &str, saved: &SavedParts) -> Result<()> {
    paths.ensure_layout()?;
    let mut all = load_all(paths)?;
    all.insert(model_id.to_string(), saved.clone());
    std::fs::write(parts_path(paths), serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

static FAMILY_CACHE: Mutex<Option<HashMap<PathBuf, (u64, Option<SystemTime>, String)>>> =
    Mutex::new(None);

fn cached_family(path: &Path) -> String {
    let Some((len, modified)) = file_stamp(path) else {
        return family_from_file(path);
    };
    let known = FAMILY_CACHE
        .lock()
        .ok()
        .and_then(|cache| cache.as_ref()?.get(path).cloned());
    if let Some((size, stamp, family)) = known {
        if size == len && stamp == modified {
            return family;
        }
    }
    let family = family_from_file(path);
    if let Ok(mut cache) = FAMILY_CACHE.lock() {
        cache
            .get_or_insert_with(HashMap::new)
            .insert(path.to_path_buf(), (len, modified, family.clone()));
    }
    family
}

fn gguf_architecture(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    read_architecture(&mut BufReader::new(file))
}

fn read_architecture<R: Read + Seek>(file: &mut R) -> Option<String> {
    let header = read_gguf_header(file)?;
    for _ in 0..header.kv_count {
        let key = read_string(file)?;
        let kind = read_u32(file)?;
        if key == "general.architecture" && kind == 8 {
            return read_string(file);
        }
        skip_value(file, kind)?;
    }
    None
}

/// The split image family named in `name` whose text encoder and VAE the app offers.
pub(crate) fn runnable_family(name: &str) -> Option<String> {
    let family = family_from_name(Path::new(name));
    // Ideogram 4 needs a second transformer that a single download leaves behind.
    (family != "ideogram4" && family_parts(&family).is_some()).then_some(family)
}

/// Whether two image families use the same text encoder and VAE.
pub(crate) fn same_parts(left: &str, right: &str) -> bool {
    family_parts(left) == family_parts(right)
}

/// Whether `name` is the text encoder of an image family the app runs.
pub(crate) fn encoder_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        Encoder::Qwen3Vl8,
        Encoder::Qwen25Vl7,
        Encoder::Qwen34,
        Encoder::Qwen38,
        Encoder::MistralSmall,
    ]
    .iter()
    .any(|encoder| encoder.matches(&lower))
}

/// What the start of a remote GGUF says about running it as `name`.
/// `None` when the bytes end before the tensor list.
pub(crate) fn remote_runnable(bytes: &[u8], name: &str) -> Option<bool> {
    let arch = read_architecture(&mut Cursor::new(bytes))
        .unwrap_or_default()
        .to_ascii_lowercase();
    let role = match architecture_role(&arch) {
        Some(role) => Some(role),
        None if LLM_ARCHITECTURES
            .iter()
            .any(|prefix| arch.starts_with(prefix)) =>
        {
            Some(FileRole::TextEncoder)
        }
        None => tensor_role(&gguf_tensor_names(&mut Cursor::new(bytes))?),
    };
    Some(match role {
        Some(FileRole::Complete) => true,
        Some(FileRole::Transformer) => runnable_family(name).is_some(),
        _ => false,
    })
}

/// Language model architectures, whose headers are large and hold no image transformer.
const LLM_ARCHITECTURES: [&str; 7] = [
    "qwen2", "qwen3", "qwen4", "llama", "gemma", "mistral", "nemotron",
];

fn architecture_role(arch: &str) -> Option<FileRole> {
    if arch.starts_with("qwen_image")
        || ["ideogram", "z_image", "zimage", "lumina2"]
            .iter()
            .any(|prefix| arch.starts_with(prefix))
    {
        return Some(FileRole::Transformer);
    }
    if arch.contains("qwen3vl")
        || arch.contains("qwen2vl")
        || arch == "clip"
        || arch.starts_with("t5")
    {
        return Some(FileRole::TextEncoder);
    }
    None
}

fn tensor_names(path: &Path) -> Option<Vec<String>> {
    let file = File::open(path).ok()?;
    let mut file = BufReader::new(file);
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic == b"GGUF" {
        file.seek(SeekFrom::Start(0)).ok()?;
        return gguf_tensor_names(&mut file);
    }
    file.seek(SeekFrom::Start(0)).ok()?;
    safetensors_names(&mut file)
}

struct GgufHeader {
    tensor_count: u64,
    kv_count: u64,
}

fn read_gguf_header<R: Read + Seek>(file: &mut R) -> Option<GgufHeader> {
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" {
        return None;
    }
    let version = read_u32(file)?;
    let (tensor_count, kv_count) = if version >= 2 {
        (read_u64(file)?, read_u64(file)?)
    } else {
        (read_u32(file)? as u64, read_u32(file)? as u64)
    };
    if kv_count > 10_000 || tensor_count > 100_000 {
        return None;
    }
    Some(GgufHeader {
        tensor_count,
        kv_count,
    })
}

fn gguf_tensor_names<R: Read + Seek>(file: &mut R) -> Option<Vec<String>> {
    let header = read_gguf_header(file)?;
    for _ in 0..header.kv_count {
        let _key = read_string(file)?;
        let kind = read_u32(file)?;
        skip_value(file, kind)?;
    }
    let mut names = Vec::new();
    for _ in 0..header.tensor_count {
        let name = read_string(file)?;
        let dims = read_u32(file)?;
        if dims > 8 {
            return None;
        }
        skip_bytes(file, u64::from(dims) * 8)?;
        skip_bytes(file, 4)?;
        skip_bytes(file, 8)?;
        names.push(name);
    }
    Some(names)
}

fn safetensors_names<R: Read + Seek>(file: &mut R) -> Option<Vec<String>> {
    let mut len_buf = [0_u8; 8];
    file.read_exact(&mut len_buf).ok()?;
    let len = u64::from_le_bytes(len_buf);
    if len == 0 || len > 16_000_000 {
        return None;
    }
    let mut buf = vec![0_u8; len as usize];
    file.read_exact(&mut buf).ok()?;
    let value: serde_json::Value = serde_json::from_slice(&buf).ok()?;
    let object = value.as_object()?;
    Some(
        object
            .keys()
            .filter(|key| *key != "__metadata__")
            .cloned()
            .collect(),
    )
}

fn skip_value<R: Read + Seek>(file: &mut R, kind: u32) -> Option<()> {
    match kind {
        0 | 1 | 7 => skip_bytes(file, 1),
        2 | 3 => skip_bytes(file, 2),
        4 | 5 | 6 => skip_bytes(file, 4),
        8 => {
            let len = read_u64(file)?;
            skip_bytes(file, len)
        }
        9 => {
            let item = read_u32(file)?;
            let count = read_u64(file)?;
            if count > 1_000_000 {
                return None;
            }
            if let Some(width) = fixed_width(item) {
                return skip_bytes(file, count.saturating_mul(width));
            }
            if item == 8 {
                for _ in 0..count {
                    let len = read_u64(file)?;
                    skip_bytes(file, len)?;
                }
                return Some(());
            }
            for _ in 0..count {
                skip_value(file, item)?;
            }
            Some(())
        }
        10 | 11 | 12 => skip_bytes(file, 8),
        _ => None,
    }
}

fn fixed_width(kind: u32) -> Option<u64> {
    match kind {
        0 | 1 | 7 => Some(1),
        2 | 3 => Some(2),
        4 | 5 | 6 => Some(4),
        10 | 11 | 12 => Some(8),
        _ => None,
    }
}

fn skip_bytes<R: Seek>(file: &mut R, count: u64) -> Option<()> {
    let offset = i64::try_from(count).ok()?;
    file.seek_relative(offset).ok()?;
    Some(())
}

fn read_u32<R: Read>(file: &mut R) -> Option<u32> {
    let mut buf = [0_u8; 4];
    file.read_exact(&mut buf).ok()?;
    Some(u32::from_le_bytes(buf))
}

fn read_u64<R: Read>(file: &mut R) -> Option<u64> {
    let mut buf = [0_u8; 8];
    file.read_exact(&mut buf).ok()?;
    Some(u64::from_le_bytes(buf))
}

fn read_string<R: Read>(file: &mut R) -> Option<String> {
    let len = read_u64(file)?;
    if len > 1_000_000 {
        return None;
    }
    let mut buf = vec![0_u8; len as usize];
    file.read_exact(&mut buf).ok()?;
    String::from_utf8(buf).ok()
}

struct RoleCache {
    len: u64,
    modified: Option<SystemTime>,
    role: FileRole,
}

static ROLE_CACHE: Mutex<Option<HashMap<PathBuf, RoleCache>>> = Mutex::new(None);

fn file_stamp(path: &Path) -> Option<(u64, Option<SystemTime>)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()))
}

fn cached_role(path: &Path) -> Option<FileRole> {
    let (len, modified) = file_stamp(path)?;
    let cache = ROLE_CACHE.lock().ok()?;
    let entry = cache.as_ref()?.get(path)?;
    if entry.len == len && entry.modified == modified {
        Some(entry.role)
    } else {
        None
    }
}

fn remember_role(path: &Path, role: FileRole) {
    let Some((len, modified)) = file_stamp(path) else {
        return;
    };
    if let Ok(mut cache) = ROLE_CACHE.lock() {
        cache.get_or_insert_with(HashMap::new).insert(
            path.to_path_buf(),
            RoleCache {
                len,
                modified,
                role,
            },
        );
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::catalog::ModelFormat;
    use tempfile::tempdir;

    fn write_gguf(path: &Path, architecture: &str, tensors: &[&str]) {
        std::fs::write(path, gguf_bytes(architecture, tensors)).unwrap();
    }

    pub(crate) fn gguf_bytes(architecture: &str, tensors: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&(tensors.len() as u64).to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, architecture);
        for name in tensors {
            write_string(&mut bytes, name);
            bytes.extend_from_slice(&1_u32.to_le_bytes());
            bytes.extend_from_slice(&1_u64.to_le_bytes());
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            bytes.extend_from_slice(&0_u64.to_le_bytes());
        }
        bytes
    }

    #[test]
    fn judges_remote_image_headers() {
        let transformer = gguf_bytes("", &["transformer_blocks.0.w"]);
        let complete = gguf_bytes(
            "",
            &["conditioner.w", "first_stage_model.w", "diffusion_model.w"],
        );
        assert_eq!(
            remote_runnable(&transformer, "z-image-turbo.gguf"),
            Some(true)
        );
        assert_eq!(remote_runnable(&transformer, "flux1-dev.gguf"), Some(false));
        assert_eq!(
            remote_runnable(&transformer, "ideogram-4.gguf"),
            Some(false)
        );
        assert_eq!(remote_runnable(&complete, "sd-turbo.gguf"), Some(true));
        assert_eq!(
            remote_runnable(&gguf_bytes("qwen_image", &[]), "qwen-image.gguf"),
            Some(true)
        );
        assert_eq!(
            remote_runnable(&gguf_bytes("qwen3", &[]), "qwen-image.gguf"),
            Some(false)
        );
        assert_eq!(
            remote_runnable(&gguf_bytes("qwen3vl", &[]), "qwen-image.gguf"),
            Some(false)
        );
        assert_eq!(remote_runnable(&transformer[..30], "z-image.gguf"), None);
        assert!(same_parts("z_image", "z_image_turbo"));
        assert!(!same_parts("qwen_image", "qwen_image21"));
    }

    fn write_string(bytes: &mut Vec<u8>, value: &str) {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }

    fn write_safetensors(path: &Path, tensor: &str) {
        let json =
            format!("{{\"{tensor}\":{{\"dtype\":\"F32\",\"shape\":[1],\"data_offsets\":[0,4]}}}}");
        let mut bytes = (json.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(json.as_bytes());
        bytes.extend_from_slice(&[0, 0, 0, 0]);
        std::fs::write(path, bytes).unwrap();
    }

    fn model(id: &str, path: PathBuf) -> InstalledModel {
        InstalledModel {
            id: id.into(),
            name: id.into(),
            format: ModelFormat::Image,
            path,
            size_bytes: 1,
        }
    }

    #[test]
    fn finds_and_offers_the_vision_projector() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path().join("home"));
        paths.ensure_layout().unwrap();
        let folder = paths.models_dir().join("qwen-image-2.1-omni");
        std::fs::create_dir_all(&folder).unwrap();
        write_gguf(
            &folder.join("qwen-image-2.1-omni.gguf"),
            "qwen_image21",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        write_gguf(
            &folder.join("Qwen3VL-8B-Q8_0.gguf"),
            "qwen3vl",
            &["model.embed_tokens.weight"],
        );
        write_safetensors(
            &folder.join("qwen_image_2.1_vae_bf16.safetensors"),
            "decoder.conv_in.weight",
        );
        let qwen = model("local:image:qwen-image-2.1-omni", folder.clone());
        crate::models::register_installed_model(&paths, qwen.clone()).unwrap();
        let projector = |layout: &ImageLayout| {
            layout
                .parts
                .iter()
                .find(|part| part.role == PROJECTOR_ROLE)
                .cloned()
                .unwrap()
        };

        let layout = inspect_image_model(&paths, &qwen).unwrap();
        assert!(layout.ready);
        let missing = projector(&layout);
        assert!(!missing.present);
        assert_eq!(
            missing.options[0].file,
            "mmproj-Qwen3VL-8B-Instruct-F16.gguf"
        );
        assert_eq!(
            projector_family_of(&paths, &qwen.id).unwrap(),
            "qwen_image21"
        );
        assert_eq!(normalize_part_role("mmproj").unwrap(), PROJECTOR_ROLE);
        assert_eq!(companion_options("qwen_edit", PROJECTOR_ROLE).len(), 2);
        assert!(companion_options("flux2", PROJECTOR_ROLE).is_empty());
        for (family, repo, file, allowed) in [
            (
                "qwen_image21",
                "a/Qwen3-VL-8B-GGUF",
                "mmproj-F16.gguf",
                true,
            ),
            (
                "qwen_image21",
                "a/Qwen3-VL-4B-GGUF",
                "mmproj-Qwen3VL-4B-F16.gguf",
                false,
            ),
            (
                "qwen_edit",
                "a/Qwen2.5-VL-7B-GGUF",
                "mmproj-Qwen2.5-VL-7B-f16.gguf",
                true,
            ),
            ("qwen_edit", "a/Qwen3-VL-8B-GGUF", "mmproj-F16.gguf", false),
            ("qwen_image21", "a/b", "Qwen3VL-8B.gguf", false),
            ("flux2", "a/b", "mmproj.gguf", false),
        ] {
            assert_eq!(
                companion_allowed(family, PROJECTOR_ROLE, repo, file),
                allowed,
                "{file}"
            );
        }

        let elsewhere = dir.path().join("Qwen3-VL-8B-Instruct");
        std::fs::create_dir_all(&elsewhere).unwrap();
        let generic = elsewhere.join("mmproj-f16.gguf");
        std::fs::write(&generic, b"projector").unwrap();
        let mut vision = model("vision", elsewhere.clone());
        vision.format = ModelFormat::Vision;
        crate::models::register_installed_model(&paths, vision).unwrap();
        let loose = dir.path().join("loose-mmproj.gguf");
        std::fs::write(&loose, b"projector").unwrap();
        crate::models::register_installed_model(&paths, model("loose", loose.clone())).unwrap();
        assert_eq!(
            projector(&inspect_image_model(&paths, &qwen).unwrap()).path,
            Some(generic.clone())
        );

        // A projector downloaded on its own into the models folder.
        let downloaded = paths
            .models_dir()
            .join("mradermacher--Qwen3-VL-8B.mmproj-f16.gguf");
        std::fs::write(&downloaded, b"projector").unwrap();
        let launch = launch_for(&paths, &qwen).unwrap();
        assert_eq!(
            crate::references::vision_projector(&paths, &qwen, &launch),
            Some(downloaded.clone())
        );
        assert!(remember_part(
            &paths,
            &qwen.id,
            PROJECTOR_ROLE,
            &folder.join("Qwen3VL-8B-Q8_0.gguf")
        )
        .is_err());
        let layout = remember_part(&paths, &qwen.id, "projector", &loose).unwrap();
        assert_eq!(projector(&layout).path, Some(loose));
        assert!(projector_family_of(&paths, "loose").is_err());

        let edit_dir = paths.models_dir().join("qwen-image-edit-2511");
        std::fs::create_dir_all(&edit_dir).unwrap();
        write_gguf(
            &edit_dir.join("qwen-image-edit-2511.gguf"),
            "qwen_image",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        let local = edit_dir.join("mmproj.gguf");
        std::fs::write(&local, b"projector").unwrap();
        let layout = inspect_image_model(&paths, &model("qwen-image-edit-2511", edit_dir)).unwrap();
        assert_eq!(projector(&layout).path, Some(local));
    }

    #[test]
    fn detects_single_split_folder_and_incomplete_layouts() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();

        let single = paths.models_dir().join("sd_turbo_q4_0.gguf");
        write_gguf(
            &single,
            "sd",
            &[
                "conditioner.embedders.0.model.token_embedding.weight",
                "model.diffusion_model.input_blocks.0.0.weight",
                "first_stage_model.decoder.conv_in.weight",
            ],
        );
        let layout = inspect_image_model(&paths, &model("sd-turbo-q4", single.clone())).unwrap();
        assert_eq!(layout.layout, "single");
        assert!(layout.ready);
        assert!(
            launch_for(&paths, &model("sd-turbo-q4", single))
                .unwrap()
                .split
                == false
        );

        let qwen = paths
            .models_dir()
            .join("qwen-image-2.1-step90000-Q4_K_M.gguf");
        write_gguf(
            &qwen,
            "qwen_image21",
            &[
                "transformer_blocks.0.attn.to_q.weight",
                "txt_in.in_layer.weight",
            ],
        );
        let missing = inspect_image_model(&paths, &model("qwen", qwen.clone())).unwrap();
        assert_eq!(missing.layout, "incomplete");
        assert_eq!(missing.family, "qwen_image21");
        assert_eq!(
            missing.missing,
            vec!["Text encoder".to_string(), "VAE".to_string()]
        );
        assert!(launch_for(&paths, &model("qwen", qwen.clone())).is_err());
        assert!(missing
            .parts
            .iter()
            .any(|part| part.role == "text_encoder" && !part.options.is_empty()));

        let encoder = paths.models_dir().join("Qwen3VL-8B-Instruct-Q4_K_M.gguf");
        write_gguf(&encoder, "qwen3vl", &["model.embed_tokens.weight"]);
        let vae = paths
            .models_dir()
            .join("qwen_image_2.1_vae_bf16.safetensors");
        write_safetensors(&vae, "decoder.conv_in.weight");
        let ready = inspect_image_model(&paths, &model("qwen", qwen.clone())).unwrap();
        assert_eq!(ready.layout, "split");
        assert!(ready.ready);
        let launch = launch_for(&paths, &model("qwen", qwen)).unwrap();
        assert!(launch.split);
        assert_eq!(launch.sampling, "euler");
        assert!(launch.blank_negative);

        let folder = paths.models_dir().join("split-folder");
        std::fs::create_dir_all(&folder).unwrap();
        write_gguf(
            &folder.join("transformer.gguf"),
            "qwen_image21",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        let folder_layout = inspect_image_model(&paths, &model("folder", folder)).unwrap();
        assert_eq!(folder_layout.layout, "folder");
        assert!(folder_layout.ready);

        let junk = paths.models_dir().join("legacy.gguf");
        std::fs::write(&junk, b"model").unwrap();
        let legacy = inspect_image_model(&paths, &model("legacy", junk)).unwrap();
        assert_eq!(legacy.layout, "single");
        assert!(legacy.ready);
    }

    #[test]
    fn recognizes_ideogram_and_similar_transformers() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let folder = paths.models_dir().join("ideogram-4.6-bf16");
        std::fs::create_dir_all(&folder).unwrap();
        let tensors = [
            "embed_image_indicator.weight",
            "llm_cond_proj.weight",
            "ref_latent_proj.weight",
        ];
        let diffusion = folder.join("ideogram-4.6-dev-BF16.gguf");
        write_gguf(&diffusion, "", &tensors);
        let encoder = folder.join("Qwen3-VL-8B-Instruct-abliterated.Q8_0.gguf");
        write_gguf(&encoder, "qwen3vl", &["token_embd.weight"]);
        let vae = folder.join("flux2-vae.safetensors");
        write_safetensors(&vae, "decoder.conv_in.weight");
        write_safetensors(
            &paths
                .models_dir()
                .join("qwen_image_2.1_vae_bf16.safetensors"),
            "decoder.conv_in.weight",
        );

        let layout = inspect_image_model(&paths, &model("ideo", folder.clone())).unwrap();
        assert_eq!(layout.family, "ideogram46");
        assert!(layout.ready);
        let launch = launch_for(&paths, &model("ideo-file", diffusion.clone())).unwrap();
        assert!(launch.split);
        assert_eq!(launch.text_encoder, Some(encoder));
        assert_eq!(launch.vae, Some(vae));
        assert_eq!(launch.sampling, "euler");
        let mut settings = Settings::default();
        fit_settings(&mut settings, &layout);
        assert_eq!(settings.image_steps, 12);
        assert_eq!(settings.image_cfg, 1.0);
        assert_eq!(settings.image_width, 1024);
        assert!(uncond_transformer(&diffusion).is_none());

        let renamed = dir.path().join("weights.gguf");
        write_gguf(&renamed, "", &tensors);
        assert_eq!(family_from_file(&renamed), "ideogram46");
        let old = dir.path().join("older.gguf");
        write_gguf(&old, "", &tensors[..2]);
        assert_eq!(family_from_file(&old), "ideogram4");
        let uncond = dir.path().join("older_uncond.gguf");
        write_gguf(&uncond, "", &tensors[..2]);
        assert_eq!(uncond_transformer(&old), Some(uncond));
        let arch = dir.path().join("arch.gguf");
        write_gguf(&arch, "z_image", &["noise_refiner.0.weight"]);
        assert_eq!(family_from_file(&arch), "z_image");
        let other = dir.path().join("other.gguf");
        write_gguf(&other, "", &["t_embedder.weight"]);
        assert_eq!(classify_file(&other), FileRole::Transformer);
        assert_eq!(family_from_file(&other), "unknown");

        for (name, family) in [
            ("ideogram4-Q8_0.gguf", "ideogram4"),
            ("z_image_turbo.gguf", "z_image_turbo"),
            ("Z-Image.gguf", "z_image"),
            ("FLUX.2-klein-9B.gguf", "flux2_klein9"),
            ("flux-2-klein-4b.gguf", "flux2_klein4"),
            ("FLUX.2-dev.gguf", "flux2"),
            ("flux-3-image-klein.gguf", "flux3"),
            ("qwen-image.gguf", "qwen_image"),
        ] {
            assert_eq!(family_from_name(Path::new(name)), family);
            for role in ["text_encoder", "vae"] {
                let options = companion_options(family, role);
                assert!(!options.is_empty());
                for item in options {
                    let file = Path::new(&item.file);
                    let name = file_name(file);
                    let (encoder, vae) = family_parts(family).unwrap();
                    assert!(if role == "vae" {
                        vae.matches(&name)
                    } else {
                        encoder.matches(&name)
                    });
                }
            }
            assert!(companion_options(family, "transformer").is_empty());
            assert!(!companion_allowed(family, "transformer", "a/b", "c.gguf"));
        }
        assert!(family_defaults("split").is_none());
        assert_eq!(normalize_role("Text Encoder").unwrap(), "text_encoder");

        let custom = paths.models_dir().join("z-image-folder");
        std::fs::create_dir_all(&custom).unwrap();
        write_gguf(&custom.join("model.gguf"), "", &["cap_embedder.0.weight"]);
        write_gguf(
            &custom.join("encoder.gguf"),
            "qwen3",
            &["token_embd.weight"],
        );
        write_safetensors(&custom.join("custom_vae.safetensors"), "decoder.weight");
        assert!(
            inspect_image_model(&paths, &model("custom", custom))
                .unwrap()
                .ready
        );
    }

    #[test]
    fn offers_encoder_choices_that_fit_the_machine() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let file = paths.models_dir().join("ideogram-4.6.gguf");
        write_gguf(&file, "", &["embed_image_indicator.weight"]);
        let layout = inspect_image_model(&paths, &model("ideo", file)).unwrap();
        let gib = crate::resources::GIB;
        let mut hardware = crate::hardware::HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 64 * gib,
            apple_silicon: false,
            gpu: None,
            gpus: Vec::new(),
        };
        let encoders = |layout: &ImageLayout| layout.parts[1].options.clone();
        let mut large = layout.clone();
        fit_options(&mut large, &hardware);
        assert!(encoders(&large)[0].label.contains("F16"));
        hardware.gpu = Some(crate::hardware::GpuInfo {
            name: "gpu".into(),
            metal: false,
            cores: None,
            id: String::new(),
            memory_bytes: Some(12 * gib),
        });
        let mut medium = layout.clone();
        fit_options(&mut medium, &hardware);
        assert!(encoders(&medium)[0].label.contains("Q8_0"));
        assert!(!encoders(&medium)
            .iter()
            .any(|option| option.label.contains("F16")));
        hardware.gpu = None;
        hardware.ram_bytes = 4 * gib;
        let mut small = layout.clone();
        fit_options(&mut small, &hardware);
        assert_eq!(encoders(&small).len(), 1);
        assert!(encoders(&small)[0].label.contains("Q4_K_M"));
        hardware.ram_bytes = 0;
        let mut unknown = layout.clone();
        fit_options(&mut unknown, &hardware);
        assert_eq!(unknown, layout);
    }

    #[test]
    fn remembers_a_pointed_file_and_rejects_a_mismatch() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let qwen = paths.models_dir().join("qwen-image-2.1.gguf");
        write_gguf(
            &qwen,
            "qwen_image21",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        crate::models::save_installed(&paths, &[model("qwen", qwen)]).unwrap();

        let wrong = dir.path().join("other-vae.safetensors");
        write_safetensors(&wrong, "decoder.conv_in.weight");
        assert!(remember_part(&paths, "qwen", "vae", &wrong).is_err());

        let vae = dir.path().join("qwen_image_2.1_vae_bf16.safetensors");
        write_safetensors(&vae, "decoder.conv_in.weight");
        let layout = remember_part(&paths, "qwen", "vae", &vae).unwrap();
        assert!(layout.missing.contains(&"Text encoder".to_string()));
        assert!(!layout.missing.contains(&"VAE".to_string()));

        let mut settings = Settings::default();
        let before = inspect_image_model(
            &paths,
            &model("qwen", paths.models_dir().join("qwen-image-2.1.gguf")),
        )
        .unwrap();
        fit_settings(&mut settings, &before);
        assert_eq!(settings.image_steps, 35);
        assert_eq!(settings.image_cfg, 6.0);
        assert_eq!(settings.image_width, 1024);
        let dest = companion_dest(
            &paths,
            "qwen/image",
            "vae/qwen_image_2.1_vae_bf16.safetensors",
        );
        assert!(dest.ends_with("qwen_image_2.1_vae_bf16.safetensors"));
        assert!(companion_url(
            "Comfy-Org/Qwen-Image-2.1",
            "vae/qwen_image_2.1_vae_bf16.safetensors"
        )
        .contains("resolve/main"));
        assert!(companion_allowed(
            "qwen_image21",
            "vae",
            "Comfy-Org/Qwen-Image-2.1",
            "vae/qwen_image_2.1_vae_bf16.safetensors"
        ));
        assert!(!companion_allowed(
            "qwen_image21",
            "vae",
            "example/other",
            "weights.bin"
        ));
        assert!(!companion_allowed(
            "qwen_image21",
            "vae",
            "",
            "qwen_image_2.1_vae.safetensors"
        ));
        let mut custom = Settings::default();
        custom.image_steps = 20;
        custom.image_cfg = 3.5;
        custom.image_width = 768;
        custom.image_height = 768;
        fit_settings(&mut custom, &before);
        assert_eq!(custom.image_steps, 20);
        assert_eq!(custom.image_width, 768);
        assert!(remember_part(
            &paths,
            "qwen",
            "vae",
            &dir.path().join("missing.safetensors")
        )
        .is_err());
        assert!(remember_part(&paths, "missing", "vae", &vae).is_err());
        assert!(normalize_role("nope").is_err());
    }

    #[test]
    fn reports_a_downloading_klein_encoder_before_its_header_is_available() {
        let folder = PathBuf::from("flux2-klein-4b");
        let model = model("klein", folder.clone());
        let partial = folder.join("Qwen3-4B-Q8_0.gguf.part");
        let mut item = ImagePart {
            role: "text_encoder".into(),
            label: "Encoder".into(),
            present: false,
            path: None,
            options: vec![],
            status: MISSING.into(),
            chosen: false,
            automatic: None,
            choices: vec![],
        };
        mark_unfinished(
            &mut item,
            std::slice::from_ref(&partial),
            &model,
            "flux2_klein4",
        );
        assert_eq!(item.status, INCOMPLETE);
        assert_eq!(item.path, Some(partial));
    }

    #[test]
    fn skips_unfinished_files_and_keeps_chosen_parts() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path().join("home"));
        paths.ensure_layout().unwrap();
        let folder = paths.models_dir().join("qwen-image-2.1-omni");
        std::fs::create_dir_all(&folder).unwrap();
        let transformer = folder.join("qwen-image-2.1-Q4.gguf");
        write_gguf(
            &transformer,
            "qwen_image21",
            &["transformer_blocks.0.weight"],
        );
        let encoder = folder.join("Qwen3VL-8B-Q8_0.gguf");
        let encoder_part = crate::fetch::part_path(&encoder);
        write_gguf(&encoder_part, "qwen3vl", &["token_embd.weight"]);
        std::fs::write(folder.join("notes.json.part.json"), b"{}").unwrap();
        let vae_part = folder.join("qwen_image_2.1_vae_bf16.safetensors.part");
        write_safetensors(&vae_part, "decoder.weight");
        std::fs::write(folder.join("mmproj-Qwen3VL-8B.gguf.part"), b"GGUF").unwrap();
        let qwen = model("omni", folder.clone());
        crate::models::register_installed_model(&paths, qwen.clone()).unwrap();

        let layout = inspect_image_model(&paths, &qwen).unwrap();
        assert!(!layout.ready);
        assert_eq!(layout.parts[1].status, "incomplete");
        assert_eq!(layout.parts[1].path, Some(encoder_part.clone()));
        assert!(!layout.parts[1].options.is_empty());
        assert_eq!(layout.parts[2].status, "incomplete");
        assert_eq!(layout.parts[3].status, "incomplete");
        assert!(launch_for(&paths, &qwen).is_err());

        std::fs::rename(&encoder_part, &encoder).unwrap();
        let vae = folder.join("qwen_image_2.1_vae_bf16.safetensors");
        std::fs::rename(&vae_part, &vae).unwrap();
        let other = paths.models_dir().join("Qwen3VL-8B-Q4.gguf");
        write_gguf(&other, "qwen3vl", &["token_embd.weight"]);
        write_gguf(
            &paths.models_dir().join("diffusion-00002-of-00002.gguf"),
            "qwen_image21",
            &["img_in.weight"],
        );
        let swap = paths.models_dir().join("qwen-image-2.1-Q8.gguf");
        write_gguf(&swap, "qwen_image21", &["img_in.weight"]);
        let loose = dir.path().join("custom.safetensors");
        write_safetensors(&loose, "decoder.weight");
        crate::models::register_installed_model(&paths, model("loose", loose.clone())).unwrap();

        let mut layout = inspect_image_model(&paths, &qwen).unwrap();
        assert!(layout.ready);
        list_choices(&paths, &qwen, &mut layout);
        let listed = |index: usize| {
            layout.parts[index]
                .choices
                .iter()
                .map(|c| c.path.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(listed(0), vec![swap.clone(), transformer.clone()]);
        assert_eq!(listed(1), vec![other.clone(), encoder.clone()]);
        assert_eq!(listed(2), vec![vae.clone()]);

        let choose = |role: &str, path: &Path| {
            choose_parts(
                &paths,
                "omni",
                &[(role.into(), path.to_string_lossy().into())],
            )
        };
        choose("text_encoder", &other).unwrap();
        choose("vae", &loose).unwrap();
        choose("vision_projector", &swap).unwrap();
        let layout = inspect_image_model(&paths, &qwen).unwrap();
        assert!(layout.parts[1].chosen);
        assert_eq!(layout.parts[1].automatic, Some(encoder.clone()));
        let launch = launch_for(&paths, &qwen).unwrap();
        assert_eq!(launch.text_encoder, Some(other.clone()));
        assert_eq!(launch.vae, Some(loose.clone()));

        std::fs::remove_file(&other).unwrap();
        std::fs::remove_file(&swap).unwrap();
        let layout = inspect_image_model(&paths, &qwen).unwrap();
        assert!(!layout.ready);
        assert_eq!(layout.parts[1].status, "missing");
        assert_eq!(layout.parts[1].path, Some(other.clone()));
        assert_eq!(
            crate::references::vision_projector(&paths, &qwen, &launch),
            None
        );

        let partial = folder.join("x.gguf.part");
        std::fs::write(&partial, b"GGUF").unwrap();
        let mut saved = load_saved(&paths, "omni").unwrap();
        saved.vae = Some(partial.clone());
        save_saved(&paths, "omni", &saved).unwrap();
        assert_eq!(
            inspect_image_model(&paths, &qwen).unwrap().parts[2].status,
            "incomplete"
        );

        assert!(choose("vae", &partial).is_err());
        assert!(choose("vae", &other).is_err());
        let text = dir.path().join("notes.txt");
        std::fs::write(&text, b"hello").unwrap();
        assert!(choose("vae", &text).is_err());
        assert!(choose("nope", &vae).is_err());
        let choices: Vec<(String, String)> =
            ["text_encoder", "vae", "vision_projector", "transformer"]
                .iter()
                .map(|role| (role.to_string(), "auto".to_string()))
                .collect();
        check_choices(&paths, "omni", &choices).unwrap();
        choose_parts(&paths, "omni", &choices).unwrap();
        assert!(inspect_image_model(&paths, &qwen).unwrap().ready);
        assert_eq!(
            check_part_text(&format!("\"{}\"", vae.display())).status,
            "present"
        );
        assert_eq!(
            finished_name(Path::new("legacy.part")),
            Some(PathBuf::from("legacy.gguf"))
        );

        let only_partial = paths.models_dir().join("flux-folder");
        std::fs::create_dir_all(&only_partial).unwrap();
        write_gguf(
            &only_partial.join("flux.gguf.part"),
            "flux",
            &["double_blocks.0.weight"],
        );
        write_safetensors(&only_partial.join("ae.safetensors"), "decoder.weight");
        let flux = model("flux", only_partial);
        crate::models::register_installed_model(&paths, flux.clone()).unwrap();
        let mut layout = inspect_image_model(&paths, &flux).unwrap();
        assert_eq!(layout.parts[0].status, "incomplete");
        list_choices(&paths, &flux, &mut layout);
        assert!(choose_parts(&paths, "flux", &[("mmproj".into(), "".into())]).is_err());

        let custom = paths.models_dir().join("custom-flux");
        std::fs::create_dir_all(&custom).unwrap();
        write_gguf(
            &custom.join("flux-3.gguf"),
            "flux",
            &["double_blocks.0.weight"],
        );
        write_safetensors(&custom.join("my_vae.safetensors"), "decoder.weight");
        let custom = model("custom", custom);
        let mut layout = inspect_image_model(&paths, &custom).unwrap();
        list_choices(&paths, &custom, &mut layout);
        assert_eq!(layout.parts[2].choices[0].name, "my_vae.safetensors");

        let half = dir.path().join("half.gguf.part");
        std::fs::write(&half, b"GGUF").unwrap();
        let single = model("half", half);
        let mut layout = inspect_image_model(&paths, &single).unwrap();
        assert_eq!(layout.parts[0].status, "incomplete");
        assert_eq!(layout.missing, vec!["Image model".to_string()]);
        list_choices(&paths, &single, &mut layout);
        assert!(layout.parts[0].choices.is_empty());
        assert_eq!(cached_family(&transformer), "qwen_image21");
        assert_eq!(cached_family(&swap), "qwen_image21");
    }

    fn write_gguf_v1(
        path: &Path,
        architecture: &str,
        tensors: &[&str],
        extras: &[(&str, u32, Vec<u8>)],
    ) {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&(tensors.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&((1 + extras.len()) as u32).to_le_bytes());
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, architecture);
        for (key, kind, payload) in extras {
            write_string(&mut bytes, key);
            bytes.extend_from_slice(&kind.to_le_bytes());
            bytes.extend_from_slice(payload);
        }
        for name in tensors {
            write_string(&mut bytes, name);
            bytes.extend_from_slice(&1_u32.to_le_bytes());
            bytes.extend_from_slice(&1_u64.to_le_bytes());
            bytes.extend_from_slice(&0_u32.to_le_bytes());
            bytes.extend_from_slice(&0_u64.to_le_bytes());
        }
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn covers_split_companions_and_header_branches() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();

        let named = paths.models_dir().join("qwen-image-plain.gguf");
        write_gguf(&named, "qwen_image", &["img_in.weight"]);
        let named_layout = inspect_image_model(&paths, &model("plain", named)).unwrap();
        assert_eq!(named_layout.family, "qwen_image");
        assert!(!named_layout.ready);

        let bare = paths.models_dir().join("bare-parts");
        std::fs::create_dir_all(&bare).unwrap();
        write_gguf(
            &bare.join("diffusion.gguf"),
            "flux",
            &["double_blocks.0.weight"],
        );
        let bare_layout = inspect_image_model(&paths, &model("bare", bare)).unwrap();
        assert_eq!(bare_layout.layout, "folder");
        assert!(!bare_layout.ready);

        let folder = paths.models_dir().join("parts");
        std::fs::create_dir_all(&folder).unwrap();
        write_gguf(
            &folder.join("diffusion.gguf"),
            "flux",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        write_gguf(&folder.join("clip.gguf"), "clip", &["token_embd.weight"]);
        write_safetensors(
            &folder.join("ae.safetensors"),
            "first_stage_model.decoder.conv_in.weight",
        );
        std::fs::write(folder.join("mmproj.gguf"), b"GGUF").unwrap();
        let folder_layout = inspect_image_model(&paths, &model("parts", folder.clone())).unwrap();
        assert_eq!(folder_layout.layout, "folder");
        assert!(folder_layout.ready);
        assert!(launch_for(&paths, &model("parts", folder)).unwrap().split);

        let encoder_only = paths.models_dir().join("encoder-name.gguf");
        std::fs::write(&encoder_only, b"not-a-header").unwrap();
        assert_eq!(classify_file(&encoder_only), FileRole::Unknown);
        let named_encoder = paths.models_dir().join("text_encoder.gguf");
        std::fs::write(&named_encoder, b"nope").unwrap();
        assert_eq!(classify_file(&named_encoder), FileRole::TextEncoder);

        let v1 = paths.models_dir().join("v1-encoder.gguf");
        let mut array = Vec::new();
        array.extend_from_slice(&4_u32.to_le_bytes());
        array.extend_from_slice(&1_u64.to_le_bytes());
        array.extend_from_slice(&7_u32.to_le_bytes());
        write_gguf_v1(
            &v1,
            "qwen3vl",
            &["model.embed_tokens.weight"],
            &[
                ("flag", 7, vec![1]),
                ("small", 2, 3_u16.to_le_bytes().to_vec()),
                ("wide", 4, 9_u32.to_le_bytes().to_vec()),
                ("long", 10, 11_u64.to_le_bytes().to_vec()),
                ("list", 9, array),
            ],
        );
        assert_eq!(classify_file(&v1), FileRole::TextEncoder);
        assert_eq!(gguf_architecture(&v1).as_deref(), Some("qwen3vl"));

        let vocab = paths.models_dir().join("vocab-complete.gguf");
        let mut tokens = Vec::new();
        tokens.extend_from_slice(&8_u32.to_le_bytes());
        tokens.extend_from_slice(&2_u64.to_le_bytes());
        write_string(&mut tokens, "hello");
        write_string(&mut tokens, "world");
        write_gguf_v1(
            &vocab,
            "sd",
            &[
                "conditioner.embedders.0.model.token_embedding.weight",
                "model.diffusion_model.input_blocks.0.0.weight",
                "first_stage_model.decoder.conv_in.weight",
            ],
            &[("tokenizer.ggml.tokens", 9, tokens)],
        );
        assert_eq!(classify_file(&vocab), FileRole::Complete);

        let vae_only = paths.models_dir().join("decoder.safetensors");
        write_safetensors(&vae_only, "vae.decoder.conv_in.weight");
        assert_eq!(classify_file(&vae_only), FileRole::Vae);
        let transformer_only = paths.models_dir().join("blocks.gguf");
        write_gguf(&transformer_only, "flux", &["transformer_blocks.0.weight"]);
        assert_eq!(classify_file(&transformer_only), FileRole::Transformer);

        let qwen = paths.models_dir().join("qwen-image-2.1-local.gguf");
        write_gguf(
            &qwen,
            "qwen_image21",
            &["transformer_blocks.0.attn.to_q.weight"],
        );
        crate::models::save_installed(&paths, &[model("local", qwen.clone())]).unwrap();
        let encoder = dir.path().join("Qwen3-VL-8B.gguf");
        write_gguf(&encoder, "qwen3vl", &["model.embed_tokens.weight"]);
        let remembered = remember_part(&paths, "local", "Text encoder", &encoder).unwrap();
        assert!(!remembered.missing.contains(&"Text encoder".to_string()));
        let again = remember_part(&paths, "local", "Transformer", &qwen).unwrap();
        assert!(again
            .parts
            .iter()
            .any(|part| part.role == "transformer" && part.present));
        assert!(companion_allowed(
            "qwen_image21",
            "text_encoder",
            "other/repo",
            "Qwen3VL-8B-Instruct-Q5_K_M.gguf"
        ));
        assert!(!companion_allowed(
            "qwen_image21",
            "text_encoder",
            "other/repo",
            "Qwen3VL-4B-Instruct-Q4_K_M.gguf"
        ));
        assert!(!companion_allowed(
            "qwen_image21",
            "text_encoder",
            "other/repo",
            "notes.txt"
        ));
        assert!(!companion_allowed(
            "split",
            "vae",
            "other/repo",
            "qwen_image_2.1_vae.safetensors"
        ));
        assert!(companion_allowed(
            "qwen_image21",
            "vae",
            "other/repo",
            "nested/qwen-image-2.1-vae.safetensors"
        ));
        assert_eq!(normalize_role("Transformer").unwrap(), "transformer");
        assert!(collect_files(&paths.models_dir().join("missing-folder")).is_empty());
        assert_eq!(round_32(1), 32);
        let single = inspect_image_model(
            &paths,
            &model("gone", paths.models_dir().join("absent.gguf")),
        )
        .unwrap();
        assert_eq!(single.layout, "single");
        assert!(!single.ready);
    }

    #[test]
    fn describes_recommended_and_custom_image_settings() {
        let hardware = crate::hardware::HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 64 * 1024 * 1024 * 1024,
            apple_silicon: false,
            gpu: None,
            gpus: Vec::new(),
        };
        let device = crate::hardware::DeviceKind::Gpu;
        let model = model("qwen-image-edit-2509", PathBuf::from("edit.gguf"));
        let mut layout = ImageLayout {
            model_id: model.id.clone(),
            layout: "split".into(),
            family: "qwen_image".into(),
            ready: true,
            missing: Vec::new(),
            parts: Vec::new(),
            note: String::new(),
            recommended: None,
            effective: None,
        };
        let mut settings = Settings::default();
        describe_settings(
            &mut layout,
            &model,
            0,
            &settings,
            &hardware,
            device,
            hardware.ram_bytes,
        );
        let recommended = layout.recommended.clone().unwrap();
        assert_eq!((recommended.steps, recommended.cfg), (20, 2.5));
        assert_eq!(layout.effective.as_ref(), Some(&recommended));

        settings.adapt = false;
        settings.image_steps = 9;
        settings.image_cfg = 3.0;
        settings.image_width = 700;
        describe_settings(
            &mut layout,
            &model,
            0,
            &settings,
            &hardware,
            device,
            hardware.ram_bytes,
        );
        assert_eq!(layout.recommended.as_ref().unwrap().steps, 40);
        let effective = layout.effective.unwrap();
        assert_eq!(
            (effective.steps, effective.cfg, effective.width),
            (9, 3.0, 688)
        );
    }
}
