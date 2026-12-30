use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::hardware::HardwareInfo;

pub const LLAMA_CPP_VERSION: &str = "b13721";
pub const SD_CPP_VERSION: &str = "master-1307-0a45f1e";
pub const KOKORO_VERSION: &str = "mlx-audio";
pub const SMOKE_MODEL_ID: &str = "smollm2-135m-instruct-q4";
pub const MLX_SMOKE_MODEL_ID: &str = "smollm-135m-instruct-mlx-4bit";
pub const IMAGE_MODEL_ID: &str = "sd-turbo-q4";
pub const AUDIO_MODEL_ID: &str = "kokoro-82m-4bit";
pub const MLX_LM_VERSION: &str = "0.32.2";
pub const MLX_VLM_VERSION: &str = "0.8.6";
pub const MLX_AUDIO_VERSION: &str = "0.6.13";
pub const MFLUX_VERSION: &str = "0.25.0";
pub const QWEN_TTS_MODEL_ID: &str = "qwen3-tts-0.6b-customvoice-8bit";
pub const GGUF_TTS_MODEL_ID: &str = "chatterbox-multilingual-q8";
pub const MFLUX_MODEL_ID: &str = "mflux-flux2-klein-4b-q4";
pub const VISION_MODEL_ID: &str = "smolvlm-256m-instruct-q8";
pub const LARGE_CHAT_MODEL_ID: &str = "qwen2.5-7b-instruct-q4";
pub const MOCK_RUNNER_ID: &str = "mock";
pub const MOCK_CHAT_MODEL_ID: &str = "mock-chat";
pub const MOCK_IMAGE_MODEL_ID: &str = "mock-image";
pub const MOCK_AUDIO_MODEL_ID: &str = "mock-audio";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelFormat {
    Gguf,
    Mlx,
    Image,
    Audio,
    Vision,
    Embedding,
}

impl ModelFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gguf => "GGUF",
            Self::Mlx => "MLX",
            Self::Image => "Image",
            Self::Audio => "Audio",
            Self::Vision => "Vision",
            Self::Embedding => "Embedding",
        }
    }

    pub fn is_text(self) -> bool {
        matches!(self, Self::Gguf | Self::Mlx | Self::Vision)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerSpec {
    pub id: String,
    pub name: String,
    pub version: String,
    pub formats: Vec<ModelFormat>,
    pub apple_silicon_only: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunnerBackend {
    Cuda,
    Vulkan,
    Metal,
    Gpu,
    Cpu,
    Mlx,
    Mock,
}

impl RunnerBackend {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cuda => "cuda",
            Self::Vulkan => "vulkan",
            Self::Metal => "metal",
            Self::Gpu => "gpu",
            Self::Cpu => "cpu",
            Self::Mlx => "mlx",
            Self::Mock => "mock",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelSpec {
    pub id: String,
    pub name: String,
    pub format: ModelFormat,
    pub url: String,
    pub filename: String,
    pub files: Vec<String>,
    pub size_bytes: u64,
    pub smoke: bool,
}

impl ModelSpec {
    pub fn is_directory(&self) -> bool {
        !self.files.is_empty()
    }

    pub fn file_url(&self, file: &str) -> String {
        format!("{}/{}", self.url.trim_end_matches('/'), file)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recommendation {
    pub formats: Vec<ModelFormat>,
    pub preferred_format: ModelFormat,
    pub preferred_runner: String,
    pub reason: String,
    /// Identifies `reason` so the UI can show it in the app language.
    #[serde(default)]
    pub reason_code: String,
}

pub fn runner_catalog() -> Vec<RunnerSpec> {
    vec![
        RunnerSpec {
            id: "mlx".into(),
            name: "MLX-LM / MLX-VLM".into(),
            version: "mlx-lm".into(),
            formats: vec![ModelFormat::Mlx],
            apple_silicon_only: true,
        },
        RunnerSpec {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: LLAMA_CPP_VERSION.into(),
            formats: vec![ModelFormat::Gguf, ModelFormat::Vision, ModelFormat::Audio],
            apple_silicon_only: false,
        },
        RunnerSpec {
            id: "stable-diffusion.cpp".into(),
            name: "stable-diffusion.cpp".into(),
            version: SD_CPP_VERSION.into(),
            formats: vec![ModelFormat::Image],
            apple_silicon_only: false,
        },
        RunnerSpec {
            id: "kokoro".into(),
            name: "MLX-Audio".into(),
            version: KOKORO_VERSION.into(),
            formats: vec![ModelFormat::Audio],
            apple_silicon_only: true,
        },
        RunnerSpec {
            id: "mflux".into(),
            name: "mflux".into(),
            version: MFLUX_VERSION.into(),
            formats: vec![ModelFormat::Image],
            apple_silicon_only: true,
        },
        RunnerSpec {
            id: MOCK_RUNNER_ID.into(),
            name: "Mock".into(),
            version: "1".into(),
            formats: vec![ModelFormat::Gguf, ModelFormat::Image, ModelFormat::Audio],
            apple_silicon_only: false,
        },
    ]
}

pub fn model_catalog() -> Vec<ModelSpec> {
    vec![ModelSpec {
        id: SMOKE_MODEL_ID.into(),
        name: "SmolLM2 135M Instruct Q4_K_M".into(),
        format: ModelFormat::Gguf,
        url: "https://huggingface.co/bartowski/SmolLM2-135M-Instruct-GGUF/resolve/main/SmolLM2-135M-Instruct-Q4_K_M.gguf".into(),
        filename: "SmolLM2-135M-Instruct-Q4_K_M.gguf".into(),
        files: Vec::new(),
        size_bytes: 105_454_432,
        smoke: true,
    },
    ModelSpec {
        id: MLX_SMOKE_MODEL_ID.into(),
        name: "SmolLM 135M Instruct MLX 4bit".into(),
        format: ModelFormat::Mlx,
        url: "https://huggingface.co/mlx-community/SmolLM-135M-Instruct-4bit/resolve/main".into(),
        filename: "SmolLM-135M-Instruct-4bit".into(),
        files: vec![
            "config.json".into(),
            "merges.txt".into(),
            "model.safetensors".into(),
            "model.safetensors.index.json".into(),
            "special_tokens_map.json".into(),
            "tokenizer.json".into(),
            "tokenizer_config.json".into(),
            "vocab.json".into(),
        ],
        size_bytes: 79_217_711,
        smoke: true,
    },
    ModelSpec {
        id: IMAGE_MODEL_ID.into(),
        name: "SD-Turbo Q4".into(),
        format: ModelFormat::Image,
        url: "https://huggingface.co/samoudi/sd-turbo-gguf/resolve/main/sd_turbo_q4_0.gguf".into(),
        filename: "sd_turbo_q4_0.gguf".into(),
        files: Vec::new(),
        size_bytes: 1_847_909_248,
        smoke: true,
    },
    ModelSpec {
        id: AUDIO_MODEL_ID.into(),
        name: "Kokoro 82M 4bit".into(),
        format: ModelFormat::Audio,
        url: "https://huggingface.co/mlx-community/Kokoro-82M-4bit/resolve/main".into(),
        filename: "Kokoro-82M-4bit".into(),
        files: vec![
            "config.json".into(),
            "kokoro-v1_0.safetensors".into(),
            "voices/af_heart.safetensors".into(),
            "voices/am_michael.safetensors".into(),
            "voices/pf_dora.safetensors".into(),
            "voices/pm_alex.safetensors".into(),
        ],
        size_bytes: 284_840_814,
        smoke: true,
    },
    ModelSpec {
        id: VISION_MODEL_ID.into(),
        name: "SmolVLM 256M Instruct Q8".into(),
        format: ModelFormat::Vision,
        url: "https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main".into(),
        filename: "smolvlm-256m-instruct-q8".into(),
        files: vec![
            "SmolVLM-256M-Instruct-Q8_0.gguf".into(),
            "mmproj-SmolVLM-256M-Instruct-Q8_0.gguf".into(),
        ],
        size_bytes: 278_824_384,
        smoke: true,
    },
    ModelSpec {
        id: LARGE_CHAT_MODEL_ID.into(),
        name: "Qwen2.5 7B Instruct Q4_K_M".into(),
        format: ModelFormat::Gguf,
        url: "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main/Qwen2.5-7B-Instruct-Q4_K_M.gguf".into(),
        filename: "Qwen2.5-7B-Instruct-Q4_K_M.gguf".into(),
        files: Vec::new(),
        size_bytes: 4_683_074_240,
        smoke: false,
    },
    ModelSpec {
        id: QWEN_TTS_MODEL_ID.into(),
        name: "Qwen3-TTS 0.6B CustomVoice MLX 8bit".into(),
        format: ModelFormat::Audio,
        url: "https://huggingface.co/mlx-community/Qwen3-TTS-12Hz-0.6B-CustomVoice-8bit/resolve/049ef77fe8816b536193c0c25f9a214d17921282".into(),
        filename: "Qwen3-TTS-12Hz-0.6B-CustomVoice-8bit".into(),
        files: [
            "config.json",
            "generation_config.json",
            "merges.txt",
            "model.safetensors",
            "model.safetensors.index.json",
            "preprocessor_config.json",
            "speech_tokenizer/config.json",
            "speech_tokenizer/configuration.json",
            "speech_tokenizer/model.safetensors",
            "speech_tokenizer/preprocessor_config.json",
            "tokenizer_config.json",
            "vocab.json",
        ]
        .map(String::from)
        .to_vec(),
        size_bytes: 1_973_572_801,
        smoke: false,
    },
    ModelSpec {
        id: GGUF_TTS_MODEL_ID.into(),
        name: "Chatterbox Multilingual V3 Q8_0".into(),
        format: ModelFormat::Audio,
        url: "https://huggingface.co/ggml-org/chatterbox-GGUF/resolve/a5c19d4a1377a265a3488d13d9ef53314cc06e81".into(),
        filename: "chatterbox-multilingual-q8".into(),
        files: vec![
            "chatterbox-Q8_0.gguf".into(),
            "mmproj-chatterbox-F16.gguf".into(),
        ],
        size_bytes: 1_153_705_760,
        smoke: false,
    },
    ModelSpec {
        id: MFLUX_MODEL_ID.into(),
        name: "FLUX.2 Klein 4B mflux Q4".into(),
        format: ModelFormat::Image,
        url: "https://huggingface.co/mflux-community/flux2-klein-4b-mflux-q4/resolve/794cd159538149ad9830848508c31f0ea7088e58".into(),
        filename: "flux2-klein-4b-mflux-q4".into(),
        files: [
            "text_encoder/0.safetensors",
            "text_encoder/1.safetensors",
            "text_encoder/model.safetensors.index.json",
            "tokenizer/chat_template.jinja",
            "tokenizer/tokenizer.json",
            "tokenizer/tokenizer_config.json",
            "transformer/0.safetensors",
            "transformer/1.safetensors",
            "transformer/model.safetensors.index.json",
            "vae/0.safetensors",
            "vae/model.safetensors.index.json",
        ]
        .map(String::from)
        .to_vec(),
        size_bytes: 4_619_699_678,
        smoke: false,
    },
    ModelSpec {
        id: MOCK_CHAT_MODEL_ID.into(),
        name: "Mock Chat".into(),
        format: ModelFormat::Gguf,
        url: String::new(),
        filename: "mock-chat.gguf".into(),
        files: Vec::new(),
        size_bytes: 16,
        smoke: false,
    },
    ModelSpec {
        id: MOCK_IMAGE_MODEL_ID.into(),
        name: "Mock Image".into(),
        format: ModelFormat::Image,
        url: String::new(),
        filename: "mock-image.png".into(),
        files: Vec::new(),
        size_bytes: 136,
        smoke: false,
    },
    ModelSpec {
        id: MOCK_AUDIO_MODEL_ID.into(),
        name: "Mock Audio".into(),
        format: ModelFormat::Audio,
        url: String::new(),
        filename: "mock-audio".into(),
        files: vec!["mock.txt".into()],
        size_bytes: 16,
        smoke: false,
    }]
}

pub fn runner_by_id(id: &str) -> Result<RunnerSpec> {
    runner_catalog()
        .into_iter()
        .find(|runner| runner.id == id)
        .ok_or_else(|| Error::msg(format!("unknown runner: {id}")))
}

pub fn model_by_id(id: &str) -> Result<ModelSpec> {
    model_catalog()
        .into_iter()
        .find(|model| model.id == id)
        .or_else(|| crate::model_options::catalog_spec(id))
        .ok_or_else(|| Error::msg(format!("unknown model: {id}")))
}

pub fn recommend(hardware: &HardwareInfo) -> Recommendation {
    if hardware.apple_silicon && hardware.gpu.as_ref().is_some_and(|gpu| gpu.metal) {
        Recommendation {
            formats: vec![
                ModelFormat::Mlx,
                ModelFormat::Gguf,
                ModelFormat::Image,
                ModelFormat::Audio,
                ModelFormat::Vision,
            ],
            preferred_format: ModelFormat::Mlx,
            preferred_runner: "mlx".into(),
            reason_code: "apple_silicon".into(),
            reason: "This Mac has Apple Silicon and Metal, so MLX is recommended. GGUF, local images, local audio, and vision models are also supported.".into(),
        }
    } else if hardware.gpu_available() {
        let (code, reason) = if hardware.os == "windows" && nvidia_gpu(hardware) {
            ("cuda", "This machine has an NVIDIA GPU, so CUDA llama.cpp and stable-diffusion.cpp builds are recommended. GGUF, local images, local audio, and vision models are supported.")
        } else if hardware.os == "windows" {
            ("vulkan", "A Windows GPU is available, so Vulkan llama.cpp and stable-diffusion.cpp builds are recommended. GGUF, local images, local audio, and vision models are supported.")
        } else {
            ("gpu", "A GPU is available, so GGUF with GPU offload is recommended. Local images, local audio, and vision models are also supported.")
        };
        Recommendation {
            formats: vec![
                ModelFormat::Gguf,
                ModelFormat::Image,
                ModelFormat::Audio,
                ModelFormat::Vision,
            ],
            preferred_format: ModelFormat::Gguf,
            preferred_runner: "llama.cpp".into(),
            reason: reason.into(),
            reason_code: code.into(),
        }
    } else {
        Recommendation {
            formats: vec![ModelFormat::Gguf, ModelFormat::Image, ModelFormat::Audio, ModelFormat::Vision],
            preferred_format: ModelFormat::Gguf,
            preferred_runner: "llama.cpp".into(),
            reason_code: "cpu".into(),
            reason: "No GPU was detected, so GGUF on CPU is recommended. Local images, local audio, and vision models can also run on CPU.".into(),
        }
    }
}

fn nvidia_gpu(hardware: &HardwareInfo) -> bool {
    hardware
        .gpu
        .as_ref()
        .is_some_and(|gpu| gpu.name.to_ascii_lowercase().contains("nvidia"))
}

pub fn runner_backend(hardware: &HardwareInfo, runner_id: &str) -> RunnerBackend {
    match runner_id {
        MOCK_RUNNER_ID => RunnerBackend::Mock,
        "mlx" | "kokoro" | "mflux" => RunnerBackend::Mlx,
        "llama.cpp" | "stable-diffusion.cpp" => gpu_backend(hardware),
        _ => RunnerBackend::Cpu,
    }
}

fn gpu_backend(hardware: &HardwareInfo) -> RunnerBackend {
    if hardware.apple_silicon && hardware.gpu.as_ref().is_some_and(|gpu| gpu.metal) {
        RunnerBackend::Metal
    } else if hardware.os == "windows" && nvidia_gpu(hardware) && hardware.gpu_available() {
        RunnerBackend::Cuda
    } else if hardware.os == "windows" && hardware.gpu_available() {
        RunnerBackend::Vulkan
    } else if hardware.gpu_available() {
        RunnerBackend::Gpu
    } else {
        RunnerBackend::Cpu
    }
}

pub fn runner_supported(hardware: &HardwareInfo, spec: &RunnerSpec) -> bool {
    if spec.apple_silicon_only && !hardware.apple_silicon {
        return false;
    }
    match spec.id.as_str() {
        MOCK_RUNNER_ID => true,
        "mlx" | "kokoro" | "mflux" => hardware.apple_silicon,
        "llama.cpp" => llama_cpp_asset_for(
            &hardware.os,
            &hardware.arch,
            &spec.version,
            hardware.gpu_available(),
            nvidia_gpu(hardware),
        )
        .is_ok(),
        "stable-diffusion.cpp" => sd_cpp_asset_for(
            &hardware.os,
            &hardware.arch,
            &spec.version,
            hardware.gpu_available(),
            nvidia_gpu(hardware),
        )
        .is_ok(),
        _ => false,
    }
}

pub fn format_supported(hardware: &HardwareInfo, format: ModelFormat) -> bool {
    match format {
        ModelFormat::Mlx => hardware.apple_silicon,
        ModelFormat::Audio if hardware.apple_silicon => true,
        ModelFormat::Gguf | ModelFormat::Vision | ModelFormat::Audio => runner_by_id("llama.cpp")
            .ok()
            .is_some_and(|spec| runner_supported(hardware, &spec)),
        ModelFormat::Image => runner_by_id("stable-diffusion.cpp")
            .ok()
            .is_some_and(|spec| runner_supported(hardware, &spec)),
        ModelFormat::Embedding => true,
    }
}

pub fn model_supported(hardware: &HardwareInfo, spec: &ModelSpec) -> bool {
    if spec.id == MOCK_CHAT_MODEL_ID
        || spec.id == MOCK_IMAGE_MODEL_ID
        || spec.id == MOCK_AUDIO_MODEL_ID
    {
        return true;
    }
    let runner = if spec.id == MFLUX_MODEL_ID {
        Some("mflux")
    } else if spec.format == ModelFormat::Audio {
        Some(if spec.files.iter().any(|file| file.ends_with(".gguf")) {
            "llama.cpp"
        } else {
            "kokoro"
        })
    } else {
        None
    };
    match runner {
        Some(id) => runner_by_id(id).is_ok_and(|spec| runner_supported(hardware, &spec)),
        None => format_supported(hardware, spec.format),
    }
}

pub fn ensure_format_supported(hardware: &HardwareInfo, format: ModelFormat) -> Result<()> {
    if format_supported(hardware, format) {
        Ok(())
    } else {
        Err(Error::Unsupported(format!(
            "{} models are not supported on this machine",
            format.as_str()
        )))
    }
}

pub fn ensure_model_supported(hardware: &HardwareInfo, spec: &ModelSpec) -> Result<()> {
    if model_supported(hardware, spec) {
        Ok(())
    } else {
        Err(Error::Unsupported(format!(
            "{} is not supported on this machine",
            spec.name
        )))
    }
}

pub fn ensure_runner_supported(hardware: &HardwareInfo, spec: &RunnerSpec) -> Result<()> {
    if runner_supported(hardware, spec) {
        Ok(())
    } else {
        Err(Error::Unsupported(format!(
            "{} is not supported on this machine",
            spec.name
        )))
    }
}

pub fn sd_cpp_asset(os: &str, arch: &str, version: &str) -> Result<String> {
    sd_cpp_asset_for(os, arch, version, false, false)
}

pub fn sd_cpp_asset_for(
    os: &str,
    arch: &str,
    version: &str,
    gpu: bool,
    nvidia: bool,
) -> Result<String> {
    let commit = version.rsplit('-').next().unwrap_or(version);
    let asset = match (os, arch) {
        ("macos", "aarch64") => {
            format!("sd-master-{commit}-bin-Darwin-macOS-26.7.3-arm64.zip")
        }
        ("linux", "x86_64") => {
            format!("sd-master-{commit}-bin-Linux-Ubuntu-24.04-x86_64.zip")
        }
        ("windows", "x86_64") if nvidia => "sd-master-0a45f1e-bin-win-cuda12-x64.zip".into(),
        ("windows", "x86_64") if gpu => "sd-master-0a45f1e-bin-win-vulkan-x64.zip".into(),
        ("windows", "x86_64") => "sd-master-0a45f1e-bin-win-cpu-x64.zip".into(),
        _ => {
            return Err(Error::Unsupported(format!(
                "no stable-diffusion.cpp build for {os}/{arch}"
            )))
        }
    };
    Ok(asset)
}

pub fn sd_cpp_url(os: &str, arch: &str, version: &str) -> Result<String> {
    let asset = sd_cpp_asset(os, arch, version)?;
    Ok(format!(
        "https://github.com/leejet/stable-diffusion.cpp/releases/download/{version}/{asset}"
    ))
}

pub fn sd_cpp_url_for(hardware: &HardwareInfo, version: &str) -> Result<String> {
    let asset = sd_cpp_asset_for(
        &hardware.os,
        &hardware.arch,
        version,
        hardware.gpu_available(),
        nvidia_gpu(hardware),
    )?;
    Ok(format!(
        "https://github.com/leejet/stable-diffusion.cpp/releases/download/{version}/{asset}"
    ))
}

pub fn sd_cpp_cudart_url(hardware: &HardwareInfo, version: &str) -> Option<String> {
    if hardware.os == "windows" && hardware.arch == "x86_64" && nvidia_gpu(hardware) {
        Some(format!(
            "https://github.com/leejet/stable-diffusion.cpp/releases/download/{version}/cudart-sd-bin-win-cu12-x64.zip"
        ))
    } else {
        None
    }
}

pub fn llama_cpp_asset(os: &str, arch: &str, version: &str) -> Result<String> {
    llama_cpp_asset_for(os, arch, version, false, false)
}

pub fn llama_cpp_asset_for(
    os: &str,
    arch: &str,
    version: &str,
    gpu: bool,
    nvidia: bool,
) -> Result<String> {
    let asset = match (os, arch) {
        ("macos", "aarch64") => format!("llama-{version}-bin-macos-arm64.tar.gz"),
        ("linux", "aarch64") => format!("llama-{version}-bin-ubuntu-arm64.tar.gz"),
        ("linux", "x86_64") => format!("llama-{version}-bin-ubuntu-x64.tar.gz"),
        ("windows", "x86_64") if nvidia => format!("llama-{version}-bin-win-cuda-13.5-x64.zip"),
        ("windows", "x86_64") if gpu => format!("llama-{version}-bin-win-vulkan-x64.zip"),
        ("windows", "x86_64") => format!("llama-{version}-bin-win-cpu-x64.zip"),
        ("windows", "aarch64") if nvidia => format!("llama-{version}-bin-win-cuda-13.5-arm64.zip"),
        ("windows", "aarch64") if gpu => format!("llama-{version}-bin-win-vulkan-arm64.zip"),
        ("windows", "aarch64") => format!("llama-{version}-bin-win-cpu-arm64.zip"),
        _ => {
            return Err(Error::Unsupported(format!(
                "no llama.cpp build for {os}/{arch}"
            )))
        }
    };
    Ok(asset)
}

pub fn llama_cpp_url(os: &str, arch: &str, version: &str) -> Result<String> {
    let asset = llama_cpp_asset(os, arch, version)?;
    Ok(format!(
        "https://github.com/ggml-org/llama.cpp/releases/download/{version}/{asset}"
    ))
}

pub fn llama_cpp_url_for(hardware: &HardwareInfo, version: &str) -> Result<String> {
    let asset = llama_cpp_asset_for(
        &hardware.os,
        &hardware.arch,
        version,
        hardware.gpu_available(),
        nvidia_gpu(hardware),
    )?;
    Ok(format!(
        "https://github.com/ggml-org/llama.cpp/releases/download/{version}/{asset}"
    ))
}

pub fn llama_cpp_cudart_url(hardware: &HardwareInfo, version: &str) -> Option<String> {
    if hardware.os != "windows" || !nvidia_gpu(hardware) {
        return None;
    }
    let asset = match hardware.arch.as_str() {
        "x86_64" => "cudart-llama-bin-win-cuda-13.5-x64.zip",
        "aarch64" => "cudart-llama-bin-win-cuda-13.5-arm64.zip",
        _ => return None,
    };
    Some(format!(
        "https://github.com/ggml-org/llama.cpp/releases/download/{version}/{asset}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hardware::{GpuInfo, HardwareInfo};

    fn hardware(apple: bool, gpu: bool) -> HardwareInfo {
        HardwareInfo {
            os: if apple { "macos" } else { "linux" }.into(),
            arch: if apple { "aarch64" } else { "x86_64" }.into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 16,
            apple_silicon: apple,
            gpu: gpu.then(|| GpuInfo {
                name: "GPU".into(),
                metal: apple,
                cores: Some(8),
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        }
    }

    #[test]
    fn recommends_mlx_then_gguf_on_apple_silicon() {
        let rec = recommend(&hardware(true, true));
        assert_eq!(rec.preferred_format, ModelFormat::Mlx);
        assert_eq!(
            rec.formats,
            vec![
                ModelFormat::Mlx,
                ModelFormat::Gguf,
                ModelFormat::Image,
                ModelFormat::Audio,
                ModelFormat::Vision
            ]
        );
        assert_eq!(rec.preferred_runner, "mlx");
        assert_eq!(ModelFormat::Mlx.as_str(), "MLX");
        assert_eq!(ModelFormat::Gguf.as_str(), "GGUF");
        assert_eq!(ModelFormat::Image.as_str(), "Image");
        assert_eq!(ModelFormat::Audio.as_str(), "Audio");
        assert_eq!(ModelFormat::Vision.as_str(), "Vision");
        assert!(ModelFormat::Vision.is_text());
        assert!(!ModelFormat::Image.is_text());
    }

    #[test]
    fn recommends_gguf_on_gpu_or_cpu() {
        let gpu = recommend(&hardware(false, true));
        assert_eq!(gpu.preferred_format, ModelFormat::Gguf);
        assert_eq!(gpu.preferred_runner, "llama.cpp");
        let cpu = recommend(&hardware(false, false));
        assert!(cpu.reason.contains("CPU"));
        let nvidia = HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 16,
            apple_silicon: false,
            gpu: Some(GpuInfo {
                name: "NVIDIA GeForce RTX 5090".into(),
                metal: false,
                cores: None,
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        };
        assert!(recommend(&nvidia).reason.contains("CUDA"));
        let mut vulkan = nvidia.clone();
        vulkan.gpu = Some(GpuInfo {
            name: "AMD Radeon Graphics".into(),
            metal: false,
            cores: None,
            id: "0".into(),
            memory_bytes: None,
        });
        assert!(recommend(&vulkan).reason.contains("Vulkan"));
        let english: serde_json::Value =
            serde_json::from_str(include_str!("../../../ui/locales/en-US/app.json")).unwrap();
        let mac = recommend(&hardware(true, true));
        let cases = [
            (&mac, "apple_silicon"),
            (&gpu, "gpu"),
            (&cpu, "cpu"),
            (&recommend(&nvidia), "cuda"),
            (&recommend(&vulkan), "vulkan"),
        ];
        for (found, code) in cases {
            assert_eq!(found.reason_code, code);
            assert_eq!(english["hardwareReasons"][code], found.reason.as_str());
        }
        assert_eq!(
            english["hardwareReasons"].as_object().unwrap().len(),
            cases.len()
        );
    }

    #[test]
    fn marks_cuda_runners_and_blocks_unsupported_ones() {
        let nvidia = HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 16,
            apple_silicon: false,
            gpu: Some(GpuInfo {
                name: "NVIDIA GeForce RTX 5090".into(),
                metal: false,
                cores: None,
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        };
        let llama = runner_by_id("llama.cpp").unwrap();
        let sd = runner_by_id("stable-diffusion.cpp").unwrap();
        let mlx = runner_by_id("mlx").unwrap();
        assert_eq!(runner_backend(&nvidia, "llama.cpp"), RunnerBackend::Cuda);
        assert_eq!(
            runner_backend(&nvidia, "stable-diffusion.cpp"),
            RunnerBackend::Cuda
        );
        assert_eq!(runner_backend(&nvidia, "mock"), RunnerBackend::Mock);
        assert_eq!(RunnerBackend::Cuda.as_str(), "cuda");
        assert_eq!(RunnerBackend::Vulkan.as_str(), "vulkan");
        assert_eq!(RunnerBackend::Metal.as_str(), "metal");
        assert_eq!(RunnerBackend::Gpu.as_str(), "gpu");
        assert_eq!(RunnerBackend::Cpu.as_str(), "cpu");
        assert_eq!(RunnerBackend::Mlx.as_str(), "mlx");
        assert_eq!(RunnerBackend::Mock.as_str(), "mock");
        assert!(runner_supported(&nvidia, &llama));
        assert!(runner_supported(&nvidia, &sd));
        assert!(!runner_supported(&nvidia, &mlx));
        assert!(ensure_runner_supported(&nvidia, &llama).is_ok());
        assert!(ensure_runner_supported(&nvidia, &mlx).is_err());
        assert!(model_supported(
            &nvidia,
            &model_by_id(SMOKE_MODEL_ID).unwrap()
        ));
        assert!(model_supported(
            &nvidia,
            &model_by_id(IMAGE_MODEL_ID).unwrap()
        ));
        assert!(model_supported(
            &nvidia,
            &model_by_id(MOCK_CHAT_MODEL_ID).unwrap()
        ));
        assert!(!model_supported(
            &nvidia,
            &model_by_id(MLX_SMOKE_MODEL_ID).unwrap()
        ));
        assert!(!model_supported(
            &nvidia,
            &model_by_id(AUDIO_MODEL_ID).unwrap()
        ));
        assert!(ensure_model_supported(&nvidia, &model_by_id(SMOKE_MODEL_ID).unwrap()).is_ok());
        assert!(ensure_format_supported(&nvidia, ModelFormat::Gguf).is_ok());
        assert!(ensure_format_supported(&nvidia, ModelFormat::Mlx).is_err());
        let mut vulkan = nvidia.clone();
        vulkan.gpu = Some(GpuInfo {
            name: "AMD Radeon Graphics".into(),
            metal: false,
            cores: None,
            id: "0".into(),
            memory_bytes: None,
        });
        assert_eq!(runner_backend(&vulkan, "llama.cpp"), RunnerBackend::Vulkan);
        let mut cpu = nvidia.clone();
        cpu.gpu = None;
        assert_eq!(runner_backend(&cpu, "llama.cpp"), RunnerBackend::Cpu);
        assert!(runner_supported(&cpu, &llama));
        let mac = hardware(true, true);
        assert_eq!(runner_backend(&mac, "llama.cpp"), RunnerBackend::Metal);
        assert_eq!(runner_backend(&mac, "mlx"), RunnerBackend::Mlx);
        assert!(runner_supported(&mac, &mlx));
        assert!(model_supported(
            &mac,
            &model_by_id(MLX_SMOKE_MODEL_ID).unwrap()
        ));
        let linux_gpu = hardware(false, true);
        assert_eq!(runner_backend(&linux_gpu, "llama.cpp"), RunnerBackend::Gpu);
        let mut intel_mac = mac.clone();
        intel_mac.arch = "x86_64".into();
        intel_mac.apple_silicon = false;
        intel_mac.gpu = None;
        assert!(!runner_supported(&intel_mac, &llama));
        let mut linux_arm = hardware(false, false);
        linux_arm.arch = "aarch64".into();
        assert!(!runner_supported(&linux_arm, &sd));
        assert!(!model_supported(
            &linux_arm,
            &model_by_id(IMAGE_MODEL_ID).unwrap()
        ));
        assert_eq!(runner_backend(&nvidia, "unknown"), RunnerBackend::Cpu);
        assert!(!runner_supported(
            &nvidia,
            &RunnerSpec {
                id: "unknown".into(),
                name: "Unknown".into(),
                version: "1".into(),
                formats: vec![],
                apple_silicon_only: false,
            }
        ));
    }

    #[test]
    fn catalogs_include_smoke_model_and_runners() {
        assert_eq!(
            runner_by_id("llama.cpp").unwrap().version,
            LLAMA_CPP_VERSION
        );
        assert!(runner_by_id("missing").is_err());
        let smoke = model_by_id(SMOKE_MODEL_ID).unwrap();
        assert!(smoke.smoke);
        assert!(smoke.size_bytes < 200_000_000);
        assert_eq!(smoke.format, ModelFormat::Gguf);
        assert!(model_by_id("nope").is_err());
        assert_eq!(runner_catalog().len(), 6);
        assert_eq!(model_catalog().len(), 12);
        let qwen = model_by_id(QWEN_TTS_MODEL_ID).unwrap();
        assert!(qwen
            .files
            .contains(&"speech_tokenizer/model.safetensors".to_string()));
        let mac = hardware(true, true);
        let linux = hardware(false, false);
        for id in [QWEN_TTS_MODEL_ID, MFLUX_MODEL_ID] {
            let spec = model_by_id(id).unwrap();
            assert!(model_supported(&mac, &spec));
            assert!(!model_supported(&linux, &spec));
        }
        assert!(model_supported(
            &linux,
            &model_by_id(GGUF_TTS_MODEL_ID).unwrap()
        ));
        assert!(format_supported(&linux, ModelFormat::Audio));
        assert!(runner_supported(&mac, &runner_by_id("mflux").unwrap()));
        assert_eq!(runner_backend(&mac, "mflux"), RunnerBackend::Mlx);
        assert!(sd_cpp_asset("macos", "aarch64", SD_CPP_VERSION)
            .unwrap()
            .starts_with("sd-master-0a45f1e-bin-"));
        assert!(sd_cpp_asset("linux", "x86_64", SD_CPP_VERSION)
            .unwrap()
            .starts_with("sd-master-0a45f1e-bin-"));
        let large = model_by_id(LARGE_CHAT_MODEL_ID).unwrap();
        assert_eq!(large.size_bytes, 4_683_074_240);
        assert!(!large.smoke);
        assert!(runner_by_id(MOCK_RUNNER_ID).is_ok());
        assert_eq!(model_by_id(MOCK_CHAT_MODEL_ID).unwrap().name, "Mock Chat");
        let image = model_by_id(IMAGE_MODEL_ID).unwrap();
        assert_eq!(image.format, ModelFormat::Image);
        assert!(!image.is_directory());
        let audio = model_by_id(AUDIO_MODEL_ID).unwrap();
        assert_eq!(audio.format, ModelFormat::Audio);
        assert!(audio.is_directory());
        let vision = model_by_id(VISION_MODEL_ID).unwrap();
        assert_eq!(vision.format, ModelFormat::Vision);
        assert!(vision.files.iter().any(|file| file.contains("mmproj")));
        assert!(runner_by_id("stable-diffusion.cpp").is_ok());
        assert!(runner_by_id("kokoro").unwrap().apple_silicon_only);
        let mlx = model_by_id(MLX_SMOKE_MODEL_ID).unwrap();
        assert_eq!(mlx.format, ModelFormat::Mlx);
        assert!(mlx.is_directory());
        assert!(mlx.size_bytes < 200_000_000);
        assert!(mlx.file_url("config.json").ends_with("/config.json"));
        assert!(!smoke.is_directory());
    }

    #[test]
    fn maps_llama_cpp_assets() {
        assert_eq!(
            llama_cpp_asset("macos", "aarch64", "b1").unwrap(),
            "llama-b1-bin-macos-arm64.tar.gz"
        );
        assert!(llama_cpp_url("macos", "aarch64", "b13721")
            .unwrap()
            .contains("macos-arm64"));
        assert!(llama_cpp_asset("linux", "aarch64", "b1").is_ok());
        assert!(llama_cpp_asset("linux", "x86_64", "b1").is_ok());
        assert!(llama_cpp_asset("windows", "x86_64", "b1").is_ok());
        assert!(llama_cpp_asset("windows", "aarch64", "b1").is_ok());
        assert!(llama_cpp_asset("macos", "x86_64", "b1").is_err());
        assert!(sd_cpp_url("macos", "aarch64", SD_CPP_VERSION)
            .unwrap()
            .contains("Darwin-macOS"));
        assert!(sd_cpp_asset("linux", "x86_64", SD_CPP_VERSION).is_ok());
        assert!(sd_cpp_asset("windows", "x86_64", SD_CPP_VERSION).is_ok());
        assert!(sd_cpp_asset("linux", "aarch64", SD_CPP_VERSION).is_err());
        assert_eq!(
            llama_cpp_asset_for("windows", "x86_64", "b1", true, true).unwrap(),
            "llama-b1-bin-win-cuda-13.5-x64.zip"
        );
        assert_eq!(
            llama_cpp_asset_for("windows", "x86_64", "b1", true, false).unwrap(),
            "llama-b1-bin-win-vulkan-x64.zip"
        );
        assert_eq!(
            llama_cpp_asset_for("windows", "aarch64", "b1", true, true).unwrap(),
            "llama-b1-bin-win-cuda-13.5-arm64.zip"
        );
        assert_eq!(
            sd_cpp_asset_for("windows", "x86_64", SD_CPP_VERSION, true, true).unwrap(),
            "sd-master-0a45f1e-bin-win-cuda12-x64.zip"
        );
        assert_eq!(
            sd_cpp_asset_for("windows", "x86_64", SD_CPP_VERSION, true, false).unwrap(),
            "sd-master-0a45f1e-bin-win-vulkan-x64.zip"
        );
        let nvidia = HardwareInfo {
            os: "windows".into(),
            arch: "x86_64".into(),
            cpu_brand: "cpu".into(),
            cpu_cores: 8,
            ram_bytes: 16,
            apple_silicon: false,
            gpu: Some(GpuInfo {
                name: "NVIDIA GeForce RTX 5090".into(),
                metal: false,
                cores: None,
                id: "0".into(),
                memory_bytes: None,
            }),
            gpus: Vec::new(),
        };
        assert!(llama_cpp_url_for(&nvidia, "b13721")
            .unwrap()
            .contains("cuda-13.5"));
        assert!(llama_cpp_cudart_url(&nvidia, "b13721")
            .unwrap()
            .contains("cudart-llama-bin-win-cuda-13.5-x64.zip"));
        assert!(sd_cpp_url_for(&nvidia, SD_CPP_VERSION)
            .unwrap()
            .contains("cuda12"));
        assert!(sd_cpp_cudart_url(&nvidia, SD_CPP_VERSION)
            .unwrap()
            .contains("cudart-sd-bin-win-cu12-x64.zip"));
        let mut vulkan = nvidia.clone();
        vulkan.gpu = Some(GpuInfo {
            name: "AMD Radeon Graphics".into(),
            metal: false,
            cores: None,
            id: "0".into(),
            memory_bytes: None,
        });
        assert!(llama_cpp_cudart_url(&vulkan, "b13721").is_none());
        assert!(sd_cpp_cudart_url(&vulkan, SD_CPP_VERSION).is_none());
        let mut cpu = nvidia.clone();
        cpu.gpu = None;
        assert!(llama_cpp_url_for(&cpu, "b1")
            .unwrap()
            .contains("win-cpu-x64"));
        assert!(llama_cpp_cudart_url(&cpu, "b1").is_none());
        let mut arm = nvidia.clone();
        arm.arch = "aarch64".into();
        assert!(llama_cpp_url_for(&arm, "b1")
            .unwrap()
            .contains("cuda-13.5-arm64"));
        assert!(llama_cpp_cudart_url(&arm, "b1").unwrap().contains("arm64"));
        let mac = hardware(true, true);
        assert!(llama_cpp_cudart_url(&mac, "b1").is_none());
        assert!(sd_cpp_cudart_url(&mac, SD_CPP_VERSION).is_none());
        let mut unknown = nvidia.clone();
        unknown.arch = "riscv64".into();
        assert!(llama_cpp_cudart_url(&unknown, "b1").is_none());
        assert!(llama_cpp_asset_for("windows", "aarch64", "b1", true, false)
            .unwrap()
            .contains("vulkan-arm64"));
        assert!(
            llama_cpp_asset_for("windows", "aarch64", "b1", false, false)
                .unwrap()
                .contains("cpu-arm64")
        );
    }
}
