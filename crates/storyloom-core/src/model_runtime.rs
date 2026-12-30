//! Picks the runtime a particular model needs and tells whether it can read images.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::runners::{CancelCheck, ProcessOutput, ProcessRunner};
use crate::settings::Settings;

const VLM_FAMILIES: &[&str] = &[
    "aya_vision",
    "bunny-llama",
    "cohere2_vision",
    "deepseek_vl_v2",
    "ernie4_5_moe_vl",
    "fastvlm",
    "gemma3",
    "gemma3n",
    "gemma4",
    "gemma4_unified",
    "glm4v",
    "glm4v_moe",
    "granite-vision",
    "granite4-vision",
    "granite4_vision",
    "granite_vision",
    "hunyuan_vl",
    "idefics2",
    "idefics3",
    "internvl",
    "internvl_chat",
    "jina_vlm",
    "jvlm",
    "kimi_k25",
    "kimi_vl",
    "lfm2-vl",
    "lfm2_vl",
    "lfm3_omni",
    "lfm3_vl",
    "llama4",
    "llava",
    "llava-qwen2",
    "llava_bunny",
    "llava_next",
    "llava_onevision",
    "llava_onevision2",
    "llava_qwen2",
    "llmjpvl",
    "mage_vl",
    "minicpmo",
    "minicpmv4_6",
    "minicpmv4_7",
    "minimax_m3_vl",
    "mistral3",
    "mllama",
    "molmo",
    "molmo2",
    "molmo3",
    "moondream1",
    "moondream2",
    "moondream3",
    "nemotron_h_nano_omni",
    "nemotron_h_omni",
    "paligemma",
    "phi3_v",
    "phi4-siglip",
    "phi4_siglip",
    "phi4mm",
    "pixtral",
    "plamo2vl",
    "qwen2_5_vl",
    "qwen2_vl",
    "qwen3_5",
    "qwen3_5_moe",
    "qwen3_omni_moe",
    "qwen3_vl",
    "qwen3_vl_moe",
    "qwen4",
    "qwen4_exp",
    "qwen4_moe",
    "smolvlm",
    "youtu_vl",
    "zaya1_vl",
];

pub fn config(dir: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(dir.join("config.json")).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn model_type(config: &serde_json::Value) -> &str {
    config
        .get("model_type")
        .and_then(|value| value.as_str())
        .unwrap_or("")
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    found.sort();
    found
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

/// Reads only the header of a safetensors file.
fn tensor_names(path: &Path) -> Vec<String> {
    let read = || -> Option<Vec<String>> {
        let mut file = std::fs::File::open(path).ok()?;
        let mut size = [0_u8; 8];
        file.read_exact(&mut size).ok()?;
        let size = u64::from_le_bytes(size);
        if size == 0 || size > 64 << 20 {
            return None;
        }
        let mut header = vec![0_u8; size as usize];
        file.read_exact(&mut header).ok()?;
        let value: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&header).ok()?;
        Some(value.into_iter().map(|(key, _)| key).collect())
    };
    read().unwrap_or_default()
}

fn vision_tensor(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    [
        "vision",
        "visual",
        "vpm.",
        "image_encoder",
        "image_embed",
        "vit.",
        "vit_",
        "multi_modal_projector",
        "mm_projector",
        "siglip",
        "patch_embed",
    ]
    .iter()
    .any(|mark| name.contains(mark))
}

fn has_vision_weights(dir: &Path) -> bool {
    let index = std::fs::read_to_string(dir.join("model.safetensors.index.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    if let Some(map) = index
        .as_ref()
        .and_then(|index| index.get("weight_map"))
        .and_then(|map| map.as_object())
    {
        return map.keys().any(|name| vision_tensor(name));
    }
    files_in(dir)
        .iter()
        .filter(|path| file_name(path).ends_with(".safetensors"))
        .any(|path| tensor_names(path).iter().any(|name| vision_tensor(name)))
}

/// An MLX model that reads images and runs with MLX-VLM.
pub fn mlx_multimodal(dir: &Path) -> bool {
    let Some(config) = config(dir) else {
        return false;
    };
    if !VLM_FAMILIES.contains(&model_type(&config)) {
        return false;
    }
    let described = [
        "vision_config",
        "vision_tower",
        "mm_vision_tower",
        "vit_config",
        "vision_cfg",
    ]
    .iter()
    .any(|key| config.get(key).is_some_and(|value| !value.is_null()));
    (described
        || model_type(&config).starts_with("moondream")
        || model_type(&config).starts_with("molmo"))
        && has_vision_weights(dir)
}

pub fn projector_dir(model: &Path) -> PathBuf {
    let mut name = model.file_name().unwrap_or_default().to_os_string();
    name.push(".vision");
    model.with_file_name(name)
}

fn is_projector(path: &Path) -> bool {
    let name = file_name(path);
    name.ends_with(".gguf") && name.contains("mmproj")
}

/// The vision projector that belongs to a GGUF chat model.
pub fn gguf_projector(model: &InstalledModel) -> Option<PathBuf> {
    if !model.path.is_file() {
        return None;
    }
    let projectors = |dir: &Path| files_in(dir).into_iter().find(|path| is_projector(path));
    projectors(&projector_dir(&model.path)).or_else(|| {
        // Only a model imported in place keeps its own projector beside it.
        if model.id.starts_with("local:") {
            projectors(model.path.parent()?)
        } else {
            None
        }
    })
}

pub fn sees_images(model: &InstalledModel) -> bool {
    match model.format {
        ModelFormat::Vision => true,
        ModelFormat::Mlx => mlx_multimodal(&model.path),
        ModelFormat::Gguf => gguf_projector(model).is_some(),
        _ => false,
    }
}

pub fn mflux_dir(dir: &Path) -> bool {
    if dir.join("config.json").exists() {
        return false;
    }
    ["transformer", "vae", "text_encoder"].iter().all(|part| {
        files_in(&dir.join(part))
            .iter()
            .any(|path| file_name(path).ends_with(".safetensors"))
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MfluxModel {
    pub command: &'static str,
    pub edit: Option<&'static str>,
    pub base: &'static str,
    pub family: &'static str,
}

pub fn mflux_model(model: &InstalledModel) -> Option<MfluxModel> {
    if model.format != ModelFormat::Image
        || (model.id != crate::catalog::MFLUX_MODEL_ID && !mflux_dir(&model.path))
    {
        return None;
    }
    let name =
        format!("{} {} {}", model.id, model.name, file_name(&model.path)).to_ascii_lowercase();
    if name.contains("z-image") || name.contains("z_image") || name.contains("zimage") {
        return Some(MfluxModel {
            command: "mflux-generate-z-image-turbo",
            edit: None,
            base: "z-image-turbo",
            family: "z_image_turbo",
        });
    }
    let nine = name.contains("9b");
    Some(MfluxModel {
        command: "mflux-generate-flux2",
        edit: Some("mflux-generate-flux2-edit"),
        base: if nine {
            "flux2-klein-9b"
        } else {
            "flux2-klein-4b"
        },
        family: if nine { "flux2_klein9" } else { "flux2_klein4" },
    })
}

pub fn gguf_audio_dir(dir: &Path) -> bool {
    let files = files_in(dir);
    !dir.join("config.json").exists()
        && files.iter().any(|path| is_projector(path))
        && files
            .iter()
            .any(|path| file_name(path).ends_with(".gguf") && !is_projector(path))
}

/// The runner a model needs. Some audio and image models only run on one runtime.
pub fn runner_id<'a>(model: &InstalledModel, settings: &'a Settings) -> &'a str {
    let chosen = crate::settings::runtime_for_format(settings, model.format);
    if chosen == crate::mock::MOCK_RUNNER_ID {
        return chosen;
    }
    match model.format {
        ModelFormat::Audio if gguf_audio_dir(&model.path) => "llama.cpp",
        ModelFormat::Audio if chosen == "llama.cpp" && model.path.join("config.json").exists() => {
            "kokoro"
        }
        ModelFormat::Image if mflux_model(model).is_some() => "mflux",
        ModelFormat::Image if chosen == "mflux" => "stable-diffusion.cpp",
        _ => chosen,
    }
}

pub fn split_speech(text: &str) -> String {
    let mut lines = Vec::new();
    for paragraph in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let mut current = String::new();
        let mut chars = paragraph.chars().peekable();
        while let Some(ch) = chars.next() {
            current.push(ch);
            let boundary = matches!(ch, '.' | '!' | '?' | ';' | ':' | '…')
                || (ch == ',' && current.chars().count() > 200);
            if (boundary && chars.peek().is_none_or(|next| *next == ' '))
                || (ch == ' ' && current.chars().count() > 300)
            {
                let line = current.trim();
                if !line.is_empty() {
                    lines.push(line.to_string());
                }
                current.clear();
            }
        }
        if !current.trim().is_empty() {
            lines.push(current.trim().to_string());
        }
    }
    lines.join("\n")
}

static STOPS: std::sync::Mutex<Vec<(PathBuf, std::sync::Arc<AtomicU64>)>> =
    std::sync::Mutex::new(Vec::new());

fn stops(paths: &AppPaths) -> std::sync::Arc<AtomicU64> {
    let mut all = STOPS.lock().unwrap_or_else(|err| err.into_inner());
    if let Some((_, count)) = all.iter().find(|(home, _)| *home == paths.home) {
        return count.clone();
    }
    let count = std::sync::Arc::new(AtomicU64::new(0));
    all.push((paths.home.clone(), count.clone()));
    count
}

/// Ends speech, audio, and image recognition work that is running now.
pub fn stop_media(paths: &AppPaths) {
    stops(paths).fetch_add(1, Ordering::SeqCst);
}

pub struct MediaCancel {
    count: std::sync::Arc<AtomicU64>,
    started: u64,
    preempted: Option<crate::scheduler::GenerationCancel>,
}

impl MediaCancel {
    pub fn new(paths: &AppPaths, permit: Option<&crate::scheduler::Permit>) -> Self {
        let count = stops(paths);
        Self {
            started: count.load(Ordering::SeqCst),
            count,
            preempted: permit.map(|permit| {
                let mut cancel = crate::scheduler::GenerationCancel::new(PathBuf::new(), permit);
                cancel.background = true;
                cancel
            }),
        }
    }
}

impl CancelCheck for MediaCancel {
    fn cancelled(&self) -> bool {
        self.count.load(Ordering::SeqCst) != self.started
            || crate::scheduler::shutting_down()
            || self
                .preempted
                .as_ref()
                .is_some_and(|cancel| cancel.cancelled())
    }
}

/// Runs a one-shot process that Stop can end.
pub struct Cancellable<'a> {
    pub inner: &'a dyn ProcessRunner,
    pub cancel: &'a dyn CancelCheck,
}

impl ProcessRunner for Cancellable<'_> {
    fn run_env(
        &self,
        program: &str,
        args: &[String],
        cwd: Option<&PathBuf>,
        env: &[(String, String)],
    ) -> Result<ProcessOutput> {
        let ran = self
            .inner
            .run_stream_env(program, args, cwd, env, self.cancel, &mut |_| Ok(()))?;
        if ran.stopped {
            return Err(Error::msg(crate::scheduler::STOPPED));
        }
        Ok(ran.output)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn weights(path: &Path, names: &[&str]) {
        let header: serde_json::Map<String, serde_json::Value> = names
            .iter()
            .map(|name| (name.to_string(), serde_json::json!({})))
            .collect();
        let header = serde_json::to_vec(&header).unwrap();
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend(header);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    pub fn installed(format: ModelFormat, path: &Path) -> InstalledModel {
        InstalledModel {
            id: "test-model".into(),
            name: "Test".into(),
            format,
            path: path.to_path_buf(),
            size_bytes: 1,
        }
    }

    pub fn mflux_folder(dir: &Path) {
        for part in ["transformer", "vae", "text_encoder"] {
            weights(&dir.join(part).join("0.safetensors"), &["w"]);
        }
    }

    #[test]
    fn finds_models_that_read_images() {
        let dir = tempfile::tempdir().unwrap();
        let mlx = dir.path().join("mlx");
        std::fs::create_dir_all(&mlx).unwrap();
        let model = installed(ModelFormat::Mlx, &mlx);
        assert!(!sees_images(&model));
        std::fs::write(mlx.join("config.json"), r#"{"model_type":"llama"}"#).unwrap();
        assert!(!sees_images(&model));
        std::fs::write(
            mlx.join("config.json"),
            r#"{"model_type":"qwen3_5","vision_config":{}}"#,
        )
        .unwrap();
        std::fs::write(mlx.join("broken.safetensors"), b"x").unwrap();
        weights(&mlx.join("model.safetensors"), &["language_model.w"]);
        assert!(!sees_images(&model));
        weights(&mlx.join("model.safetensors"), &["vision_tower.w"]);
        assert!(sees_images(&model));
        std::fs::write(
            mlx.join("model.safetensors.index.json"),
            r#"{"weight_map":{"model.visual.w":"model.safetensors"}}"#,
        )
        .unwrap();
        assert!(sees_images(&model));

        let gguf = dir.path().join("gguf").join("chat.gguf");
        std::fs::create_dir_all(gguf.parent().unwrap()).unwrap();
        let mut model = installed(ModelFormat::Gguf, &gguf);
        assert!(!sees_images(&model));
        std::fs::write(&gguf, b"g").unwrap();
        let beside = gguf.with_file_name("mmproj-chat.gguf");
        std::fs::write(&beside, b"p").unwrap();
        assert!(!sees_images(&model));
        model.id = "local:chat.gguf".into();
        assert_eq!(gguf_projector(&model).unwrap(), beside);
        let stored = projector_dir(&gguf).join("mmproj-F16.gguf");
        std::fs::create_dir_all(stored.parent().unwrap()).unwrap();
        std::fs::write(&stored, b"p").unwrap();
        assert_eq!(gguf_projector(&model).unwrap(), stored);
        assert!(sees_images(&installed(ModelFormat::Vision, dir.path())));
        assert!(!sees_images(&installed(ModelFormat::Image, dir.path())));
    }

    #[test]
    fn chooses_the_runner_each_model_needs() {
        let dir = tempfile::tempdir().unwrap();
        let mut settings = Settings::default();
        let audio = dir.path().join("audio");
        std::fs::create_dir_all(&audio).unwrap();
        std::fs::write(audio.join("voice.gguf"), b"a").unwrap();
        std::fs::write(audio.join("mmproj-voice.gguf"), b"b").unwrap();
        assert_eq!(
            runner_id(&installed(ModelFormat::Audio, &audio), &settings),
            "llama.cpp"
        );
        let kokoro = dir.path().join("kokoro");
        std::fs::create_dir_all(&kokoro).unwrap();
        std::fs::write(kokoro.join("config.json"), b"{}").unwrap();
        settings.runtime_audio = "llama.cpp".into();
        assert_eq!(
            runner_id(&installed(ModelFormat::Audio, &kokoro), &settings),
            "kokoro"
        );

        let flux = dir.path().join("flux");
        mflux_folder(&flux);
        let mut image = installed(ModelFormat::Image, &flux);
        assert_eq!(runner_id(&image, &settings), "mflux");
        assert_eq!(mflux_model(&image).unwrap().base, "flux2-klein-4b");
        image.name = "klein 9B".into();
        assert_eq!(mflux_model(&image).unwrap().family, "flux2_klein9");
        image.name = "Z-Image Turbo".into();
        assert_eq!(mflux_model(&image).unwrap().base, "z-image-turbo");
        settings.runtime_image = "mflux".into();
        let single = installed(ModelFormat::Image, &kokoro.join("config.json"));
        assert_eq!(runner_id(&single, &settings), "stable-diffusion.cpp");
        settings.runtime_gguf = crate::mock::MOCK_RUNNER_ID.into();
        assert_eq!(
            runner_id(&installed(ModelFormat::Gguf, &kokoro), &settings),
            crate::mock::MOCK_RUNNER_ID
        );
    }

    #[test]
    fn split_speech_and_stops_media() {
        assert_eq!(
            split_speech("Olá. Tudo bem?\n\nSim"),
            "Olá.\nTudo bem?\nSim"
        );
        assert_eq!(split_speech("1.5 segundos"), "1.5 segundos");
        let long = format!("{}, fim", "a".repeat(210));
        assert_eq!(split_speech(&long).lines().count(), 2);
        let words = "palavra ".repeat(60);
        assert_eq!(split_speech(&words).lines().count(), 2);

        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let cancel = MediaCancel::new(&paths, None);
        assert!(!cancel.cancelled());
        let fake = crate::runners::StdProcessRunner;
        let wrapped = Cancellable {
            inner: &fake,
            cancel: &cancel,
        };
        stop_media(&paths);
        assert!(cancel.cancelled());
        assert_eq!(
            wrapped.run("true", &[], None).unwrap_err().to_string(),
            crate::scheduler::STOPPED
        );
    }
}
