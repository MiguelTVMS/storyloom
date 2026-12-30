use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::hardware::DeviceKind;
use crate::models::InstalledModel;
use crate::runners::{CancelCheck, InstalledRunner, ProcessRunner};
use crate::settings::Settings;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateRequest {
    pub prompt: String,
    pub model_id: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GenerateResult {
    pub text: String,
    pub device: DeviceKind,
    pub runner_id: String,
    pub model_id: String,
    pub offline: bool,
    #[serde(default)]
    pub stopped: bool,
}

pub fn completion_args(
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<Vec<String>> {
    if prompt.trim().is_empty() {
        return Err(Error::msg("prompt is empty"));
    }
    match model.format {
        ModelFormat::Gguf | ModelFormat::Vision => gguf_args(model, prompt, settings, device),
        ModelFormat::Mlx => mlx_args(model, prompt, settings, device),
        ModelFormat::Image | ModelFormat::Audio | ModelFormat::Embedding => {
            Err(Error::msg(format!(
                "{} models use their own generate command",
                model.format.as_str()
            )))
        }
    }
}

pub fn text_weights(model: &InstalledModel) -> Result<PathBuf> {
    if model.format != ModelFormat::Vision || model.path.is_file() {
        return Ok(model.path.clone());
    }
    if !model.path.is_dir() {
        return Err(Error::NotFound(model.path.clone()));
    }
    let mut weights = Vec::new();
    for entry in std::fs::read_dir(&model.path)?.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !path.is_file()
            || !name.ends_with(".gguf")
            || name.contains("mmproj")
            || name.contains("ple")
        {
            continue;
        }
        weights.push(path);
    }
    weights.sort();
    weights
        .into_iter()
        .next()
        .ok_or_else(|| Error::msg(format!("no chat GGUF in {}", model.path.display())))
}

fn gguf_args(
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<Vec<String>> {
    let ngl = match device {
        DeviceKind::Gpu => "99",
        DeviceKind::Cpu => "0",
    };
    let mut args: Vec<String> = vec![
        "-m".into(),
        text_weights(model)?.to_string_lossy().into(),
        "-p".into(),
        prompt.to_string(),
        "-n".into(),
        settings.max_tokens.to_string(),
        "-c".into(),
        settings.context_length.to_string(),
        "--temp".into(),
        settings.temperature.to_string(),
        "--top-p".into(),
        settings.top_p.to_string(),
        "--top-k".into(),
        settings.top_k.to_string(),
        "--threads".into(),
        crate::resources::inference_threads(),
        "--threads-batch".into(),
        crate::resources::inference_threads(),
        "-ngl".into(),
        ngl.into(),
        "--offline".into(),
        "--no-display-prompt".into(),
        "-no-cnv".into(),
        "-st".into(),
        #[cfg(not(windows))]
        "--color".into(),
        #[cfg(not(windows))]
        "off".into(),
        "--simple-io".into(),
        "--no-warmup".into(),
    ];
    if let Some(thinking) = crate::thinking::enabled(settings) {
        args.retain(|arg| arg != "-no-cnv");
        args.extend([
            "-cnv".into(),
            "--jinja".into(),
            "--reasoning".into(),
            if thinking { "on" } else { "off" }.into(),
        ]);
    }
    Ok(args)
}

fn mlx_args(
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    _device: DeviceKind,
) -> Result<Vec<String>> {
    if prompt.trim().is_empty() {
        return Err(Error::msg("prompt is empty"));
    }
    if !model.path.is_dir() {
        return Err(Error::msg(format!(
            "MLX model directory is missing: {}",
            model.path.display()
        )));
    }
    let mut args: Vec<String> = vec![
        "--model".into(),
        model.path.to_string_lossy().into(),
        "--prompt".into(),
        prompt.to_string(),
        "--max-tokens".into(),
        settings.max_tokens.to_string(),
        "--temp".into(),
        settings.temperature.to_string(),
        "--top-p".into(),
        settings.top_p.to_string(),
        "--verbose".into(),
        "False".into(),
    ];
    if let Some(kwargs) = crate::thinking::template_kwargs(settings) {
        args.extend(["--chat-template-config".into(), kwargs.to_string()]);
    }
    Ok(args)
}

const RAW_PROMPT: &str = r#"{"raw":true}"#;

fn template_arg(settings: &Settings) -> String {
    if settings.thinking == crate::thinking::ThinkingChoice::Raw {
        return RAW_PROMPT.into();
    }
    crate::thinking::template_kwargs(settings)
        .map(|kwargs| kwargs.to_string())
        .unwrap_or_else(|| "{}".into())
}

const MLX_CPU_SNIPPET: &str = "import sys\nimport mlx.core as mx\nmx.set_default_device(mx.cpu)\nsys.argv = ['mlx_lm.generate', *sys.argv[1:]]\nfrom mlx_lm.generate import main\nmain()\n";

const MLX_STREAM_SNIPPET: &str = "import json, sys\ndevice, model_path, prompt, max_tokens, temperature, top_p, top_k, template = sys.argv[1:9]\nimport mlx.core as mx\nif device == 'cpu':\n    mx.set_default_device(mx.cpu)\nfrom mlx_lm import load, stream_generate\nfrom mlx_lm.sample_utils import make_sampler\nmodel, tokenizer = load(model_path)\ntext = prompt\nif json.loads(template).get('raw'):\n    text = [tokenizer.bos_token_id] + tokenizer.encode(prompt, add_special_tokens=False)\nelif getattr(tokenizer, 'has_chat_template', False):\n    text = tokenizer.apply_chat_template([{'role': 'user', 'content': prompt}], tokenize=False, add_generation_prompt=True, **json.loads(template))\nif isinstance(text, str) and text.rstrip().endswith('<think>'):\n    sys.stdout.write('<think>')\nsampler = make_sampler(temp=float(temperature), top_p=float(top_p), top_k=int(top_k))\nfor response in stream_generate(model, tokenizer, text, max_tokens=int(max_tokens), sampler=sampler):\n    if response.text:\n        sys.stdout.write(response.text)\n        sys.stdout.flush()\n";

const MLX_VLM_STREAM_SNIPPET: &str = "import json, sys\ndevice, model_path, prompt, max_tokens, temperature, top_p, top_k, template = sys.argv[1:9]\nimport mlx.core as mx\nif device == 'cpu':\n    mx.set_default_device(mx.cpu)\nfrom mlx_vlm import load, stream_generate\nfrom mlx_vlm.prompt_utils import apply_chat_template\nmodel, processor = load(model_path)\ntext = prompt\nif json.loads(template).get('raw'):\n    text = getattr(getattr(processor, 'tokenizer', processor), 'bos_token', '') + prompt\nelse:\n  try:\n    text = apply_chat_template(processor, model.config, prompt, num_images=0, **json.loads(template))\n  except Exception:\n    pass\nif isinstance(text, str) and text.rstrip().endswith('<think>'):\n    sys.stdout.write('<think>')\nfor response in stream_generate(model, processor, text, max_tokens=int(max_tokens), temperature=float(temperature), top_p=float(top_p)):\n    chunk = getattr(response, 'text', None)\n    if chunk:\n        sys.stdout.write(chunk)\n        sys.stdout.flush()\n";

const MLX_VLM_IMAGE_SNIPPET: &str = "import json, sys\ndevice, model_path, prompt, max_tokens, temperature, top_p, top_k, template, image = sys.argv[1:10]\nimport mlx.core as mx\nif device == 'cpu':\n    mx.set_default_device(mx.cpu)\nfrom mlx_vlm import load, stream_generate\nfrom mlx_vlm.prompt_utils import apply_chat_template\nmodel, processor = load(model_path)\ntext = apply_chat_template(processor, model.config, prompt, num_images=1, **json.loads(template))\nif isinstance(text, str) and text.rstrip().endswith('<think>'):\n    sys.stdout.write('<think>')\nfor response in stream_generate(model, processor, text, image=[image], max_tokens=int(max_tokens), temperature=float(temperature), top_p=float(top_p)):\n    chunk = getattr(response, 'text', None)\n    if chunk:\n        sys.stdout.write(chunk)\n        sys.stdout.flush()\n";

pub fn mlx_uses_vlm(model: &InstalledModel) -> bool {
    let Some(config) = crate::model_runtime::config(&model.path) else {
        return false;
    };
    matches!(
        crate::model_runtime::model_type(&config),
        "qwen4" | "qwen4_exp" | "qwen4_moe"
    ) || crate::model_runtime::mlx_multimodal(&model.path)
}

pub fn mlx_image_command(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    image: &std::path::Path,
    settings: &Settings,
    device: DeviceKind,
) -> Result<(String, Vec<String>)> {
    let python = mlx_python(runner)?;
    let mut args = vec!["-c".to_string(), MLX_VLM_IMAGE_SNIPPET.to_string()];
    args.extend(mlx_vlm_args(model, prompt, settings, device)?);
    args.push(image.to_string_lossy().into());
    Ok((python.to_string_lossy().into(), args))
}

fn mlx_command(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<(String, Vec<String>)> {
    let args = mlx_args(model, prompt, settings, device)?;
    if mlx_uses_vlm(model) || device == DeviceKind::Cpu {
        let python = mlx_python(runner)?;
        let snippet = if mlx_uses_vlm(model) {
            MLX_VLM_STREAM_SNIPPET
        } else {
            MLX_CPU_SNIPPET
        };
        let mut wrapped = vec!["-c".into(), snippet.into()];
        if mlx_uses_vlm(model) {
            wrapped.extend(mlx_vlm_args(model, prompt, settings, device)?);
        } else {
            wrapped.extend(args);
        }
        Ok((python.to_string_lossy().into(), wrapped))
    } else {
        Ok((runner.binary.to_string_lossy().into(), args))
    }
}

fn mlx_vlm_args(
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<Vec<String>> {
    let device_name = match device {
        DeviceKind::Cpu => "cpu",
        DeviceKind::Gpu => "gpu",
    };
    Ok(vec![
        device_name.into(),
        model.path.to_string_lossy().into(),
        prompt.to_string(),
        settings.max_tokens.to_string(),
        settings.temperature.to_string(),
        settings.top_p.to_string(),
        settings.top_k.to_string(),
        template_arg(settings),
    ])
}

pub fn launch_env(
    format: ModelFormat,
    settings: &Settings,
    device: DeviceKind,
) -> Vec<(String, String)> {
    let mut env = offline_env(format);
    env.extend(crate::hardware::gpu_launch_env(settings, device));
    env
}

pub fn offline_env(format: ModelFormat) -> Vec<(String, String)> {
    match format {
        ModelFormat::Gguf => Vec::new(),
        ModelFormat::Mlx | ModelFormat::Audio => vec![
            ("HF_HUB_OFFLINE".into(), "1".into()),
            ("TRANSFORMERS_OFFLINE".into(), "1".into()),
            ("HF_DATASETS_OFFLINE".into(), "1".into()),
            ("PYTHONUNBUFFERED".into(), "1".into()),
        ],
        ModelFormat::Image | ModelFormat::Vision | ModelFormat::Embedding => Vec::new(),
    }
}

fn mlx_python(runner: &InstalledRunner) -> Result<std::path::PathBuf> {
    crate::runners::sibling_python(&runner.binary)
}

fn mlx_stream_command(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<(String, Vec<String>)> {
    if prompt.trim().is_empty() {
        return Err(Error::msg("prompt is empty"));
    }
    if !model.path.is_dir() {
        return Err(Error::msg(format!(
            "MLX model directory is missing: {}",
            model.path.display()
        )));
    }
    let python = mlx_python(runner)?;
    let snippet = if mlx_uses_vlm(model) {
        MLX_VLM_STREAM_SNIPPET
    } else {
        MLX_STREAM_SNIPPET
    };
    let mut args = vec!["-c".into(), snippet.into()];
    args.extend(mlx_vlm_args(model, prompt, settings, device)?);
    Ok((python.to_string_lossy().into(), args))
}

fn generation_command(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    stream: bool,
) -> Result<(String, Vec<String>)> {
    match model.format {
        ModelFormat::Mlx => {
            if stream {
                mlx_stream_command(runner, model, prompt, settings, device)
            } else {
                mlx_command(runner, model, prompt, settings, device)
            }
        }
        ModelFormat::Gguf | ModelFormat::Vision => Ok((
            runner.binary.to_string_lossy().into(),
            completion_args(model, prompt, settings, device)?,
        )),
        ModelFormat::Image | ModelFormat::Audio | ModelFormat::Embedding => {
            Err(Error::msg(format!(
                "{} models use their own generate command",
                model.format.as_str()
            )))
        }
    }
}

fn ensure_generation_files(runner: &InstalledRunner, model: &InstalledModel) -> Result<()> {
    if !model.path.exists() {
        return Err(Error::NotFound(model.path.clone()));
    }
    if !runner.binary.exists() {
        return Err(Error::NotFound(runner.binary.clone()));
    }
    if model.format == ModelFormat::Mlx && !model.path.is_dir() {
        return Err(Error::NotFound(model.path.clone()));
    }
    Ok(())
}

pub fn generate(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<GenerateResult> {
    ensure_generation_files(runner, model)?;
    let (program, args) = generation_command(runner, model, prompt, settings, device, false)?;
    let output = processes.run_env(
        &program,
        &args,
        Some(&runner.install_dir),
        &launch_env(model.format, settings, device),
    )?;
    if output.status != 0 {
        return Err(Error::msg(format!(
            "local generation failed: {}",
            first_non_empty(&output.stderr, &output.stdout)
        )));
    }
    let text = clean_output(&output.stdout, prompt);
    if text.is_empty() {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(GenerateResult {
        text,
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
        stopped: false,
    })
}

pub fn generate_stream(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<GenerateResult> {
    ensure_generation_files(runner, model)?;
    let (program, args) = generation_command(runner, model, prompt, settings, device, true)?;
    run_generation(
        runner, model, processes, prompt, settings, device, cancel, on_chunk, &program, &args,
    )
}

/// Generates one reply with the model's chat template applied.
pub(crate) fn generate_turn(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
) -> Result<GenerateResult> {
    ensure_generation_files(runner, model)?;
    let (program, mut args) = generation_command(runner, model, prompt, settings, device, true)?;
    if args.iter().any(|arg| arg == "-no-cnv") {
        args.retain(|arg| arg != "-no-cnv");
        args.extend(["-cnv".into(), "--jinja".into()]);
    }
    run_generation(
        runner,
        model,
        processes,
        prompt,
        settings,
        device,
        cancel,
        &mut |_| Ok(()),
        &program,
        &args,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_generation(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
    program: &str,
    args: &[String],
) -> Result<GenerateResult> {
    let mut collected = String::new();
    let streamed = processes.run_stream_env(
        program,
        args,
        Some(&runner.install_dir),
        &launch_env(model.format, settings, device),
        cancel,
        &mut |chunk| {
            collected.push_str(chunk);
            on_chunk(chunk)
        },
    )?;
    if !streamed.stopped && streamed.output.status != 0 {
        return Err(Error::msg(format!(
            "local generation failed: {}",
            first_non_empty(&streamed.output.stderr, &streamed.output.stdout)
        )));
    }
    let stdout = if collected.is_empty() {
        streamed.output.stdout
    } else {
        collected
    };
    let text = clean_output(&stdout, prompt);
    if text.is_empty() && !streamed.stopped {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(GenerateResult {
        text,
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
        stopped: streamed.stopped,
    })
}

pub fn clean_output(stdout: &str, prompt: &str) -> String {
    let mut text = stdout.replace('\u{0000}', "");
    if let Some(stripped) = text.strip_prefix(prompt) {
        text = stripped.to_string();
    }
    if let Some(index) = text.rfind(&format!("> {prompt}")) {
        text = text[index + prompt.len() + 2..].to_string();
    }
    let markers = [
        "[end of text]",
        "[ Prompt:",
        "llama_perf",
        "common_perf_print",
        "Exiting...",
        "Prompt:",
        "Generation:",
        "Peak memory:",
    ];
    for marker in markers {
        if let Some(index) = text.find(marker) {
            text.truncate(index);
        }
    }
    if let Some(index) = text.rfind("</think>") {
        text = text[index + "</think>".len()..].to_string();
    }
    text.trim().to_string()
}

fn first_non_empty<'a>(a: &'a str, b: &'a str) -> &'a str {
    if !a.trim().is_empty() {
        a.trim()
    } else {
        b.trim()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::ProcessOutput;
    use std::path::PathBuf;
    use tempfile::tempdir;

    #[test]
    fn mlx_passes_thinking_to_the_chat_template() {
        let dir = tempdir().unwrap();
        let model = InstalledModel {
            id: "mlx".into(),
            name: "mlx".into(),
            format: ModelFormat::Mlx,
            path: dir.path().to_path_buf(),
            size_bytes: 1,
        };
        let settings = Settings {
            thinking: crate::thinking::ThinkingChoice::Chosen {
                enabled: false,
                key: Some(crate::thinking::ThinkingKey::EnableThinking),
            },
            ..Settings::default()
        };
        let expected = r#"{"enable_thinking":false}"#;
        let args = completion_args(&model, "Hi", &settings, DeviceKind::Gpu).unwrap();
        assert_eq!(
            &args[args.len() - 2..],
            ["--chat-template-config", expected]
        );
        let args = mlx_vlm_args(&model, "Hi", &settings, DeviceKind::Gpu).unwrap();
        assert_eq!(args.last().unwrap(), expected);
        let mut raw = Settings {
            thinking: crate::thinking::ThinkingChoice::Raw,
            ..settings
        };
        let paths = crate::paths::AppPaths::from_home(dir.path());
        crate::thinking::resolve(&paths, &model, &mut raw);
        assert_eq!(raw.thinking, crate::thinking::ThinkingChoice::Raw);
        let args = mlx_vlm_args(&model, "Hi", &raw, DeviceKind::Gpu).unwrap();
        assert_eq!(args.last().unwrap(), RAW_PROMPT);
    }

    struct FakeProcess {
        status: i32,
        stdout: String,
        stderr: String,
        saw_offline: std::sync::Mutex<bool>,
    }

    impl ProcessRunner for FakeProcess {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            *self.saw_offline.lock().unwrap() = args.iter().any(|arg| arg == "--offline")
                || env
                    .iter()
                    .any(|(key, value)| key == "HF_HUB_OFFLINE" && value == "1");
            Ok(ProcessOutput {
                status: self.status,
                stdout: self.stdout.clone(),
                stderr: self.stderr.clone(),
            })
        }
    }

    fn fixtures() -> (tempfile::TempDir, InstalledRunner, InstalledModel, Settings) {
        let dir = tempdir().unwrap();
        let binary = dir.path().join("llama-completion");
        let model_path = dir.path().join("model.gguf");
        std::fs::write(&binary, b"bin").unwrap();
        std::fs::write(&model_path, b"gguf").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "b13721".into(),
            formats: vec![ModelFormat::Gguf],
            install_dir: dir.path().to_path_buf(),
            binary,
        };
        let model = InstalledModel {
            id: "smollm2-135m-instruct-q4".into(),
            name: "smoke".into(),
            format: ModelFormat::Gguf,
            path: model_path,
            size_bytes: 4,
        };
        (dir, runner, model, Settings::default())
    }

    #[test]
    fn builds_offline_gpu_and_cpu_args() {
        let (_dir, _runner, model, settings) = fixtures();
        let gpu = completion_args(&model, "Hello", &settings, DeviceKind::Gpu).unwrap();
        assert!(gpu.windows(2).any(|pair| pair[0] == "--top-p"));
        assert!(gpu.contains(&"--offline".into()));
        assert!(gpu.contains(&"-no-cnv".into()));
        assert!(gpu
            .windows(2)
            .any(|pair| pair[0] == "-ngl" && pair[1] == "99"));
        let cpu = completion_args(&model, "Hello", &settings, DeviceKind::Cpu).unwrap();
        assert!(cpu
            .windows(2)
            .any(|pair| pair[0] == "-ngl" && pair[1] == "0"));
        assert!(completion_args(&model, "  ", &settings, DeviceKind::Cpu).is_err());
        let mut mlx = model.clone();
        mlx.format = ModelFormat::Mlx;
        mlx.path = _runner.install_dir.clone();
        let mlx_gpu = completion_args(&mlx, "Hello", &settings, DeviceKind::Gpu).unwrap();
        assert!(mlx_gpu.windows(2).any(|pair| pair[0] == "--top-p"));
        assert!(mlx_gpu.contains(&"--model".into()));
        assert!(mlx_gpu
            .windows(2)
            .any(|pair| pair[0] == "--verbose" && pair[1] == "False"));
        let mlx_cpu = completion_args(&mlx, "Hello", &settings, DeviceKind::Cpu).unwrap();
        assert_eq!(mlx_cpu, mlx_gpu);
        mlx.path = PathBuf::from("/tmp/storyloom-missing-mlx-dir");
        assert!(completion_args(&mlx, "Hello", &settings, DeviceKind::Gpu).is_err());
        mlx.path = _runner.install_dir.clone();
        assert!(completion_args(&mlx, "  ", &settings, DeviceKind::Gpu).is_err());
        assert!(offline_env(ModelFormat::Mlx)
            .iter()
            .any(|(key, _)| key == "HF_HUB_OFFLINE"));
        assert!(offline_env(ModelFormat::Gguf).is_empty());
        assert!(offline_env(ModelFormat::Image).is_empty());
        assert!(offline_env(ModelFormat::Audio)
            .iter()
            .any(|(key, _)| key == "HF_HUB_OFFLINE"));
        let mut image = model.clone();
        image.format = ModelFormat::Image;
        assert!(completion_args(&image, "Hello", &settings, DeviceKind::Cpu).is_err());
        let vision_dir = _dir.path().join("vision");
        std::fs::create_dir(&vision_dir).unwrap();
        std::fs::write(vision_dir.join("model.gguf"), b"gguf").unwrap();
        std::fs::write(vision_dir.join("mmproj.gguf"), b"mmproj").unwrap();
        let mut vision = model.clone();
        vision.format = ModelFormat::Vision;
        vision.path = vision_dir;
        let vision_args = completion_args(&vision, "Hello", &settings, DeviceKind::Gpu).unwrap();
        assert!(vision_args.iter().any(|arg| arg.ends_with("model.gguf")));
        assert!(!vision_args.iter().any(|arg| arg.contains("mmproj")));
    }

    #[test]
    fn generates_mlx_text_offline() {
        let (dir, _runner, mut model, settings) = fixtures();
        let binary = dir.path().join("mlx_lm.generate");
        std::fs::write(&binary, b"mlx").unwrap();
        let runner = InstalledRunner {
            id: "mlx".into(),
            name: "MLX".into(),
            version: "mlx-lm".into(),
            formats: vec![ModelFormat::Mlx],
            install_dir: dir.path().to_path_buf(),
            binary,
        };
        model.format = ModelFormat::Mlx;
        model.path = dir.path().to_path_buf();
        model.id = "smollm-135m-instruct-mlx-4bit".into();
        let process = FakeProcess {
            status: 0,
            stdout: "local mlx reply".into(),
            stderr: String::new(),
            saw_offline: std::sync::Mutex::new(false),
        };
        let result = generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
        )
        .unwrap();
        assert_eq!(result.text, "local mlx reply");
        assert_eq!(result.runner_id, "mlx");
        assert!(*process.saw_offline.lock().unwrap());
        model.path = dir.path().join("model.gguf");
        assert!(generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu
        )
        .is_err());
    }

    #[test]
    fn generates_mlx_on_cpu_through_python() {
        let (dir, _runner, mut model, settings) = fixtures();
        let binary = dir.path().join("mlx_lm.generate");
        let python = dir.path().join("python");
        std::fs::write(&binary, b"mlx").unwrap();
        std::fs::write(&python, b"python").unwrap();
        let runner = InstalledRunner {
            id: "mlx".into(),
            name: "MLX".into(),
            version: "mlx-lm".into(),
            formats: vec![ModelFormat::Mlx],
            install_dir: dir.path().to_path_buf(),
            binary,
        };
        model.format = ModelFormat::Mlx;
        model.path = dir.path().to_path_buf();
        let process = FakeProcess {
            status: 0,
            stdout: "cpu reply".into(),
            stderr: String::new(),
            saw_offline: std::sync::Mutex::new(false),
        };
        let result = generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu,
        )
        .unwrap();
        assert_eq!(result.text, "cpu reply");
        assert!(*process.saw_offline.lock().unwrap());
        std::fs::remove_file(&python).unwrap();
        assert!(generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu
        )
        .is_err());
    }

    #[test]
    fn generates_text_offline() {
        let (_dir, runner, model, settings) = fixtures();
        let process = FakeProcess {
            status: 0,
            stdout: "Hello\nlocal reply\n[end of text]\n".into(),
            stderr: String::new(),
            saw_offline: std::sync::Mutex::new(false),
        };
        let result = generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
        )
        .unwrap();
        assert_eq!(result.text, "local reply");
        assert!(result.offline);
        assert!(*process.saw_offline.lock().unwrap());
    }

    #[test]
    fn generate_fails_on_missing_files_or_bad_status() {
        let (_dir, mut runner, mut model, settings) = fixtures();
        let process = FakeProcess {
            status: 1,
            stdout: String::new(),
            stderr: "boom".into(),
            saw_offline: std::sync::Mutex::new(false),
        };
        let stdout_only = FakeProcess {
            status: 1,
            stdout: "stdout-fail".into(),
            stderr: "   ".into(),
            saw_offline: std::sync::Mutex::new(false),
        };
        assert!(generate(
            &runner,
            &model,
            &stdout_only,
            "Hello",
            &settings,
            DeviceKind::Cpu
        )
        .unwrap_err()
        .to_string()
        .contains("stdout-fail"));
        assert!(generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu
        )
        .unwrap_err()
        .to_string()
        .contains("boom"));
        model.path = PathBuf::from("/tmp/storyloom-missing-model.gguf");
        assert!(generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu
        )
        .is_err());
        model.path = runner.install_dir.join("model.gguf");
        runner.binary = PathBuf::from("/tmp/storyloom-missing-bin");
        assert!(generate(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu
        )
        .is_err());
    }

    #[test]
    fn clean_output_strips_prompt_and_perf() {
        assert_eq!(clean_output("Hi there", "Hi"), "there");
        assert_eq!(clean_output("answer\nllama_perf stats", "prompt"), "answer");
        assert_eq!(
            clean_output(
                "banner\n> Hello\nHi there\n[ Prompt: 1 t/s ]\nExiting...",
                "Hello"
            ),
            "Hi there"
        );
        assert_eq!(clean_output("   ", "x"), "");
        assert_eq!(
            clean_output("thinking</think>The boats rocked in the harbor.", "prompt"),
            "The boats rocked in the harbor."
        );
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("config.json"),
            br#"{"model_type":"qwen4_moe"}"#,
        )
        .unwrap();
        let model = InstalledModel {
            id: "qwen4".into(),
            name: "Qwen4".into(),
            format: ModelFormat::Mlx,
            path: dir.path().to_path_buf(),
            size_bytes: 1,
        };
        assert!(mlx_uses_vlm(&model));
        let empty = FakeProcess {
            status: 0,
            stdout: "   ".into(),
            stderr: String::new(),
            saw_offline: std::sync::Mutex::new(false),
        };
        let (_dir, runner, model, settings) = fixtures();
        assert!(generate(&runner, &model, &empty, "Hello", &settings, DeviceKind::Cpu).is_err());
        assert!(completion_args(&model, "Hello", &settings, DeviceKind::Gpu)
            .unwrap()
            .contains(&"--simple-io".into()));
    }

    struct StreamFake {
        chunks: Vec<String>,
        status: i32,
        stderr: String,
        stop_after: Option<usize>,
        program: std::sync::Mutex<String>,
        args: std::sync::Mutex<Vec<String>>,
    }

    impl ProcessRunner for StreamFake {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            *self.program.lock().unwrap() = program.to_string();
            *self.args.lock().unwrap() = args.to_vec();
            Ok(ProcessOutput {
                status: self.status,
                stdout: self.chunks.concat(),
                stderr: self.stderr.clone(),
            })
        }

        fn run_stream_env(
            &self,
            program: &str,
            args: &[String],
            cwd: Option<&PathBuf>,
            env: &[(String, String)],
            cancel: &dyn crate::runners::CancelCheck,
            on_chunk: &mut dyn FnMut(&str) -> Result<()>,
        ) -> Result<crate::runners::StreamOutput> {
            *self.program.lock().unwrap() = program.to_string();
            *self.args.lock().unwrap() = args.to_vec();
            let _ = (cwd, env);
            if cancel.cancelled() {
                return Ok(crate::runners::StreamOutput {
                    output: ProcessOutput {
                        status: 0,
                        stdout: String::new(),
                        stderr: String::new(),
                    },
                    stopped: true,
                });
            }
            let mut stdout = String::new();
            for (index, chunk) in self.chunks.iter().enumerate() {
                if self.stop_after == Some(index) || cancel.cancelled() {
                    return Ok(crate::runners::StreamOutput {
                        output: ProcessOutput {
                            status: 0,
                            stdout,
                            stderr: self.stderr.clone(),
                        },
                        stopped: true,
                    });
                }
                stdout.push_str(chunk);
                on_chunk(chunk)?;
            }
            Ok(crate::runners::StreamOutput {
                output: ProcessOutput {
                    status: self.status,
                    stdout,
                    stderr: self.stderr.clone(),
                },
                stopped: false,
            })
        }
    }

    #[test]
    fn streams_gguf_chunks_and_can_stop() {
        let (_dir, runner, model, settings) = fixtures();
        let process = StreamFake {
            chunks: vec!["Hello".into(), " there".into()],
            status: 0,
            stderr: String::new(),
            stop_after: None,
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        let mut seen = Vec::new();
        let result = generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |chunk| {
                seen.push(chunk.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(seen, vec!["Hello".to_string(), " there".to_string()]);
        assert_eq!(result.text, "there");
        assert!(!result.stopped);
        assert!(process.args.lock().unwrap().contains(&"--simple-io".into()));

        let stopped = StreamFake {
            chunks: vec!["partial".into(), " later".into()],
            status: 0,
            stderr: String::new(),
            stop_after: Some(1),
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        let result = generate_stream(
            &runner,
            &model,
            &stopped,
            "Hello",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(result.stopped);
        assert_eq!(result.text, "partial");
    }

    #[test]
    fn streams_mlx_through_python_and_reports_failures() {
        let (dir, _runner, mut model, settings) = fixtures();
        let binary = dir.path().join("mlx_lm.generate");
        let python = dir.path().join("python");
        std::fs::write(&binary, b"mlx").unwrap();
        std::fs::write(&python, b"python").unwrap();
        let runner = InstalledRunner {
            id: "mlx".into(),
            name: "MLX".into(),
            version: "mlx-lm".into(),
            formats: vec![ModelFormat::Mlx],
            install_dir: dir.path().to_path_buf(),
            binary,
        };
        model.format = ModelFormat::Mlx;
        model.path = dir.path().to_path_buf();
        let process = StreamFake {
            chunks: vec!["mlx ".into(), "stream".into()],
            status: 0,
            stderr: String::new(),
            stop_after: None,
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        let mut seen = String::new();
        let result = generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |chunk| {
                seen.push_str(chunk);
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(result.text, "mlx stream");
        assert_eq!(seen, "mlx stream");
        assert!(process.program.lock().unwrap().ends_with("python"));
        assert!(process
            .args
            .lock()
            .unwrap()
            .iter()
            .any(|arg| arg.contains("stream_generate")));
        let cpu = generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .unwrap();
        assert_eq!(cpu.text, "mlx stream");
        assert!(process.args.lock().unwrap().iter().any(|arg| arg == "cpu"));

        let failed = StreamFake {
            chunks: Vec::new(),
            status: 1,
            stderr: "mlx-fail".into(),
            stop_after: None,
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        assert!(generate_stream(
            &runner,
            &model,
            &failed,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .unwrap_err()
        .to_string()
        .contains("mlx-fail"));

        let empty = StreamFake {
            chunks: vec!["   ".into()],
            status: 0,
            stderr: String::new(),
            stop_after: None,
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        assert!(generate_stream(
            &runner,
            &model,
            &empty,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .is_err());

        let cancelled = StreamFake {
            chunks: vec!["later".into()],
            status: 0,
            stderr: String::new(),
            stop_after: None,
            program: std::sync::Mutex::new(String::new()),
            args: std::sync::Mutex::new(Vec::new()),
        };
        let stop = dir.path().join("generate.stop");
        crate::runners::request_stop(&stop).unwrap();
        let stopped = generate_stream(
            &runner,
            &model,
            &cancelled,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::PathCancel { path: stop },
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(stopped.stopped);
        assert!(stopped.text.is_empty());

        std::fs::remove_file(&python).unwrap();
        assert!(generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .is_err());
        model.path = PathBuf::from("/tmp/storyloom-missing-mlx-stream");
        assert!(generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .is_err());
        model.path = dir.path().join("model.gguf");
        std::fs::write(&python, b"python").unwrap();
        assert!(generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .is_err());
        model.path = dir.path().to_path_buf();
        assert!(generate_stream(
            &runner,
            &model,
            &process,
            "  ",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
        )
        .is_err());
        assert!(generate_stream(
            &runner,
            &model,
            &process,
            "Hello",
            &settings,
            DeviceKind::Gpu,
            &crate::runners::NeverCancel,
            &mut |_| Err(Error::msg("chunk failed")),
        )
        .unwrap_err()
        .to_string()
        .contains("chunk failed"));
    }
}
