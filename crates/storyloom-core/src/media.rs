use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::fetch::find_file;
use crate::hardware::DeviceKind;
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::runners::{InstalledRunner, ProcessRunner};
use crate::safety::{SafetyCheckers, SafetyMedia, SafetyRequest};
use crate::settings::Settings;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaRequest {
    pub prompt: String,
    pub model_id: Option<String>,
    #[serde(default)]
    pub image_path: Option<String>,
    /// Img2img strength. Gallery portraits keep the default 0.55. Chat scenes use a higher value.
    #[serde(default)]
    pub strength: Option<f32>,
    /// Optional negative prompt. Chat scenes use this to avoid a close portrait.
    #[serde(default)]
    pub negative: Option<String>,
    /// Use the original persona portrait as a reference, never as an image-to-image starting point.
    #[serde(default)]
    pub persona_reference: bool,
    /// Ordered persona references. The first one is also in `image_path`.
    #[serde(default)]
    pub references: Vec<crate::references::ReferencePhoto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaResult {
    pub path: PathBuf,
    pub prompt: String,
    pub kind: String,
    pub device: DeviceKind,
    pub runner_id: String,
    pub model_id: String,
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachedFile {
    pub path: PathBuf,
    pub name: String,
    pub size_bytes: u64,
}

pub fn attach_file(paths: &AppPaths, source: &Path) -> Result<AttachedFile> {
    if !source.is_file() {
        return Err(Error::NotFound(source.to_path_buf()));
    }
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| Error::msg("attachment name is missing"))?;
    attach_bytes(paths, name, &std::fs::read(source)?)
}

pub fn attach_bytes(paths: &AppPaths, name: &str, data: &[u8]) -> Result<AttachedFile> {
    paths.ensure_layout()?;
    let safe = sanitize_name(name)?;
    if data.is_empty() {
        return Err(Error::msg("attachment is empty"));
    }
    let dest = paths.attachments_dir().join(&safe);
    std::fs::write(&dest, data)?;
    Ok(AttachedFile {
        path: dest,
        name: safe,
        size_bytes: data.len() as u64,
    })
}

fn sanitize_name(name: &str) -> Result<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return Err(Error::msg("attachment name is invalid"));
    }
    Ok(trimmed.to_string())
}

pub fn generate_image(
    paths: &AppPaths,
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    init_image: Option<&Path>,
    strength: Option<f32>,
    negative: Option<&str>,
) -> Result<MediaResult> {
    generate_image_with(
        paths,
        runner,
        model,
        processes,
        prompt,
        settings,
        device,
        init_image,
        strength,
        negative,
        &crate::image_layout::ImageLaunch::single(&model.path),
    )
}

pub const MAX_IMAGES: u32 = 8;

pub fn check_image_count(count: u32) -> Result<u32> {
    if (1..=MAX_IMAGES).contains(&count) {
        Ok(count)
    } else {
        Err(Error::msg(format!(
            "choose between 1 and {MAX_IMAGES} images"
        )))
    }
}

pub fn generate_image_with(
    paths: &AppPaths,
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    init_image: Option<&Path>,
    strength: Option<f32>,
    negative: Option<&str>,
    launch: &crate::image_layout::ImageLaunch,
) -> Result<MediaResult> {
    generate_image_checked(
        &SafetyCheckers::builtin(),
        false,
        paths,
        runner,
        model,
        processes,
        prompt,
        settings,
        device,
        init_image,
        strength,
        negative,
        launch,
    )
}

pub(crate) fn generate_image_checked(
    safety: &SafetyCheckers,
    derived: bool,
    paths: &AppPaths,
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    init_image: Option<&Path>,
    strength: Option<f32>,
    negative: Option<&str>,
    launch: &crate::image_layout::ImageLaunch,
) -> Result<MediaResult> {
    if model.format != ModelFormat::Image {
        return Err(Error::msg("image generation needs an image model"));
    }
    require_prompt(prompt)?;
    let screened = SafetyRequest::screening(
        SafetyMedia::Image,
        prompt,
        negative,
        init_image,
        &launch.extra_references,
        settings,
    )
    .with_paths(paths);
    safety.check(&screened)?;
    let runner_prompt = crate::references::runner_prompt_with(prompt, &settings.image_prompts);
    if settings.image_prompts.art_style != crate::image_prompts::ART_STYLE
        && runner_prompt != prompt
    {
        safety.check(
            &SafetyRequest::screening(
                SafetyMedia::Image,
                &runner_prompt,
                negative,
                init_image,
                &launch.extra_references,
                settings,
            )
            .with_paths(paths),
        )?;
    }
    crate::logging::event(
        paths,
        "model",
        "image",
        crate::logging::LogLevel::Debug,
        "dispatch",
        Some((&model.id, &runner_prompt, negative)),
    );
    let real_photo = derived || screened.uses_real_photo();
    ensure_files(runner, model)?;
    if let Some(path) = init_image {
        if !path.is_file() {
            return Err(Error::msg("reference image is missing"));
        }
    }
    paths.ensure_layout()?;
    let mut output = paths.outputs_dir().join(format!("image-{}.png", stamp()));
    while output.exists() {
        std::thread::sleep(std::time::Duration::from_millis(1));
        output = paths.outputs_dir().join(format!("image-{}.png", stamp()));
    }
    let destination = output;
    let staging = tempfile::tempdir_in(&paths.home)?;
    let output = staging.path().join(destination.file_name().unwrap());
    let mut args = if launch.split {
        let mut split = vec![
            "--diffusion-model".into(),
            launch.diffusion.to_string_lossy().into(),
        ];
        if let Some(path) = crate::image_layout::uncond_transformer(&launch.diffusion) {
            split.push("--uncond-diffusion-model".into());
            split.push(path.to_string_lossy().into());
        }
        if let Some(path) = &launch.text_encoder {
            split.push("--llm".into());
            split.push(path.to_string_lossy().into());
        }
        if let Some(path) = &launch.vae {
            split.push("--vae".into());
            split.push(path.to_string_lossy().into());
        }
        split
    } else {
        vec!["-m".into(), launch.diffusion.to_string_lossy().into()]
    };
    args.extend([
        "-p".into(),
        runner_prompt.clone(),
        "--threads".into(),
        crate::resources::inference_threads(),
        "-o".into(),
        output.to_string_lossy().into(),
        "--steps".into(),
        settings.image_steps.to_string(),
        "--cfg-scale".into(),
        settings.image_cfg.to_string(),
        "-W".into(),
        settings.image_width.to_string(),
        "-H".into(),
        settings.image_height.to_string(),
        "-s".into(),
        settings.image_seed.to_string(),
        "--sampling-method".into(),
        launch.sampling.clone(),
    ]);
    if let Some(path) = init_image {
        if launch.reference {
            args.push("--ref-image".into());
            args.push(path.to_string_lossy().into());
            for extra in &launch.extra_references {
                if !extra.is_file() {
                    return Err(Error::msg("reference image is missing"));
                }
                args.push("--ref-image".into());
                args.push(extra.to_string_lossy().into());
            }
            if let Some(projector) = &launch.vision_projector {
                args.push("--llm_vision".into());
                args.push(projector.to_string_lossy().into());
            }
        } else {
            args.push("-i".into());
            args.push(path.to_string_lossy().into());
            // Keep the selected portrait recognizable while the new prompt can still change the scene.
            args.push("--strength".into());
            let strength = strength.unwrap_or(0.55).clamp(0.35, 0.9);
            args.push(format!("{strength:.2}"));
        }
    }
    if launch.qwen_edit {
        if crate::references::is_qwen_edit_turbo(model) {
            args.extend(["--scheduler".into(), "simple".into()]);
        }
        if let Some(index) = args.iter().position(|arg| arg == "--sampling-method") {
            args[index + 1] = "euler".into();
        }
        args.extend(["--flow-shift".into(), "3".into()]);
        if launch
            .diffusion
            .to_string_lossy()
            .to_lowercase()
            .contains("2511")
            || model.id.contains("2511")
        {
            args.extend(["--model-args".into(), "qwen_image_zero_cond_t=true".into()]);
        }
    }
    if let Some(negative) = negative.map(str::trim).filter(|text| !text.is_empty()) {
        args.push("-n".into());
        args.push(negative.to_string());
    } else if launch.blank_negative {
        args.push("-n".into());
        args.push(" ".into());
    }
    if device == DeviceKind::Cpu {
        args.push("--backend".into());
        args.push("cpu".into());
    }
    let cancel = crate::runners::PathCancel {
        path: crate::image_job::stop_path(paths),
    };
    // Editing with several reference images takes longer than generating from text.
    let timeout = std::time::Duration::from_secs(
        if device == DeviceKind::Cpu || launch.qwen_edit || launch.reference {
            30 * 60
        } else {
            10 * 60
        },
    );
    let mut program = runner.binary.to_string_lossy().into_owned();
    let mut env = crate::generate::launch_env(ModelFormat::Image, settings, device);
    let prompt_file = output.with_extension("prompt");
    let mflux = crate::model_runtime::mflux_model(model);
    if let Some(kind) = mflux {
        std::fs::write(&prompt_file, &runner_prompt)?;
        (program, args) = mflux_command(
            runner,
            model,
            kind,
            settings,
            device,
            init_image,
            strength,
            launch,
            &prompt_file,
            &output,
        )
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&prompt_file);
        })?;
        env.extend(crate::generate::offline_env(ModelFormat::Mlx));
    }
    crate::image_job::started();
    let ran = processes.run_image(
        &program,
        &args,
        Some(&runner.install_dir),
        &cancel,
        timeout,
        &env,
    );
    let _ = std::fs::remove_file(&prompt_file);
    let ran = match ran {
        Ok(ran) => ran,
        Err(err) => {
            let _ = std::fs::remove_file(&output);
            return Err(err);
        }
    };
    if let Err(err) = crate::image_job::check_stopped(paths) {
        let _ = std::fs::remove_file(&output);
        return Err(err);
    }
    if ran.status != 0 {
        let _ = std::fs::remove_file(&output);
        return Err(Error::msg(crate::image_job::short_error(
            ran.status,
            &ran.stderr,
            &ran.stdout,
        )));
    }
    if !output.is_file() {
        return Err(Error::msg("local image generation wrote no file"));
    }
    safety.publish_image(paths, &destination, &std::fs::read(&output)?, real_photo)?;
    let output = destination;
    let mut generation = crate::image_generation::ImageGeneration::for_model(model, runner, device);
    generation.launched(&args, &runner_prompt, mflux.is_some());
    if let Some((_, gpu)) = env.iter().find(|(name, _)| name == "CUDA_VISIBLE_DEVICES") {
        generation.set("gpu", gpu.as_str());
    }
    if let Some((embedded, _)) = crate::image_generation::embedded(&output) {
        generation.merge_embedded(&embedded);
    }
    crate::image_generation::save(paths, &output, &generation)?;
    Ok(MediaResult {
        path: output,
        prompt: prompt.to_string(),
        kind: "image".into(),
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
    })
}

#[allow(clippy::too_many_arguments)]
fn mflux_command(
    runner: &InstalledRunner,
    model: &InstalledModel,
    kind: crate::model_runtime::MfluxModel,
    settings: &Settings,
    device: DeviceKind,
    init_image: Option<&Path>,
    strength: Option<f32>,
    launch: &crate::image_layout::ImageLaunch,
    prompt_file: &Path,
    output: &Path,
) -> Result<(String, Vec<String>)> {
    let edit = kind
        .edit
        .filter(|_| launch.reference && init_image.is_some());
    let command = edit.unwrap_or(kind.command);
    let python = crate::runners::sibling_python(&runner.binary)?;
    let script = python.with_file_name(command);
    let mut args: Vec<String> = vec![
        "-c".into(),
        MFLUX_SNIPPET.into(),
        if device == DeviceKind::Cpu {
            "cpu"
        } else {
            "gpu"
        }
        .into(),
        script.to_string_lossy().into(),
        "--model".into(),
        model.path.to_string_lossy().into(),
        "--base-model".into(),
        kind.base.into(),
        "--prompt-file".into(),
        prompt_file.to_string_lossy().into(),
        "--steps".into(),
        settings.image_steps.max(1).to_string(),
        "--width".into(),
        ((settings.image_width / 16).max(1) * 16).to_string(),
        "--height".into(),
        ((settings.image_height / 16).max(1) * 16).to_string(),
        "--output".into(),
        output
            .to_string_lossy()
            .replace('{', "{{")
            .replace('}', "}}"),
    ];
    if settings.image_seed >= 0 {
        args.extend([
            "--seed".into(),
            (settings.image_seed % 1_000_000_000).to_string(),
        ]);
    }
    if let Some(path) = init_image {
        if edit.is_some() {
            args.push("--image-paths".into());
            args.push(path.to_string_lossy().into());
            for extra in &launch.extra_references {
                args.push(extra.to_string_lossy().into());
            }
        } else if !launch.reference {
            // mflux strength keeps the source image, the reverse of stable-diffusion.cpp.
            let keep = 1.0 - strength.unwrap_or(0.55).clamp(0.35, 0.9);
            args.extend([
                "--image".into(),
                path.to_string_lossy().into(),
                format!("{keep:.2}"),
            ]);
        }
    }
    Ok((python.to_string_lossy().into(), args))
}

const MFLUX_SNIPPET: &str = "import runpy, sys\nif sys.argv[1] == 'cpu':\n    import mlx.core as mx\n    mx.set_default_device(mx.cpu)\nsys.argv = sys.argv[2:]\nrunpy.run_path(sys.argv[0], run_name='__main__')\n";

pub const QWEN_VOICES: [&str; 9] = [
    "vivian", "serena", "ryan", "aiden", "eric", "dylan", "uncle_fu", "ono_anna", "sohee",
];

/// Picks a voice that fits the audio model and language.
pub fn kokoro_voice(voice: &str, language: &str) -> (String, &'static str) {
    let voice = voice.trim();
    let code = match voice.chars().next() {
        Some('b') if voice.len() > 2 => "b",
        _ => "a",
    };
    if language == "pt-BR" {
        let chosen = if voice.starts_with("pf_") || voice.starts_with("pm_") {
            voice
        } else if voice.starts_with("am_") || voice.starts_with("bm_") {
            "pm_alex"
        } else {
            "pf_dora"
        };
        return (chosen.into(), "p");
    }
    let chosen = if voice.starts_with("pf_") || QWEN_VOICES.contains(&voice) || voice.is_empty() {
        "af_heart"
    } else if voice.starts_with("pm_") {
        "am_michael"
    } else {
        voice
    };
    (chosen.into(), code)
}

pub fn audio_voice(model: &InstalledModel, settings: &Settings) -> (String, &'static str) {
    let language = crate::settings::speech_language(settings);
    let config = crate::model_runtime::config(&model.path);
    let qwen = model.id == crate::catalog::QWEN_TTS_MODEL_ID
        || config.as_ref().is_some_and(|config| {
            crate::model_runtime::model_type(config).starts_with("qwen3_tts")
        });
    if qwen {
        let voice = settings.audio_voice.trim().to_ascii_lowercase();
        let voice = if QWEN_VOICES.contains(&voice.as_str()) {
            voice
        } else {
            QWEN_VOICES[0].into()
        };
        return (
            voice,
            if language == "pt-BR" {
                "portuguese"
            } else {
                "english"
            },
        );
    }
    kokoro_voice(&settings.audio_voice, language)
}

pub fn generate_audio(
    paths: &AppPaths,
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
) -> Result<MediaResult> {
    if model.format != ModelFormat::Audio {
        return Err(Error::msg("audio generation needs an audio model"));
    }
    require_prompt(prompt)?;
    ensure_files(runner, model)?;
    if !model.path.is_dir() {
        return Err(Error::msg(format!(
            "audio model directory is missing: {}",
            model.path.display()
        )));
    }
    paths.ensure_layout()?;
    let prefix = format!("audio-{}", stamp());
    let ran = if crate::model_runtime::gguf_audio_dir(&model.path) {
        let (weights, projector) = vision_files(model)?;
        let tts = find_file(&runner.install_dir, &["llama-tts"])?;
        let output = paths.outputs_dir().join(format!("{prefix}.wav"));
        let language = if crate::settings::speech_language(settings) == "pt-BR" {
            "pt"
        } else {
            "en"
        };
        let args = vec![
            "-m".into(),
            weights.to_string_lossy().into(),
            "-mm".into(),
            projector.to_string_lossy().into(),
            "-p".into(),
            prompt.to_string(),
            "--tts-lang".into(),
            language.into(),
            "-ngl".into(),
            if device == DeviceKind::Gpu { "99" } else { "0" }.into(),
            "-o".into(),
            output.to_string_lossy().into(),
            "--offline".into(),
        ];
        let ran = processes.run_env(
            &tts.to_string_lossy(),
            &args,
            Some(&runner.install_dir),
            &crate::generate::launch_env(ModelFormat::Gguf, settings, device),
        );
        if !ran.as_ref().is_ok_and(|ran| ran.status == 0) {
            let _ = std::fs::remove_file(&output);
        }
        ran?
    } else {
        let python = crate::runners::sibling_python(&runner.binary)?;
        let (voice, language) = audio_voice(model, settings);
        let qwen = language.len() > 1;
        // Non-English Kokoro text is split into shorter pieces.
        let text = if language == "p" {
            crate::model_runtime::split_speech(prompt)
        } else {
            prompt.to_string()
        };
        let speed = if qwen { 1.0 } else { settings.audio_speed };
        let mut args: Vec<String> = vec![
            "-m".into(),
            "mlx_audio.tts.generate".into(),
            "--model".into(),
            model.path.to_string_lossy().into(),
            "--text".into(),
            text,
            "--voice".into(),
            voice,
            "--speed".into(),
            speed.to_string(),
            "--lang_code".into(),
            language.into(),
            "--output_path".into(),
            paths.outputs_dir().to_string_lossy().into(),
            "--file_prefix".into(),
            prefix.clone(),
            "--audio_format".into(),
            "wav".into(),
        ];
        args.push("--join_audio".into());
        if device == DeviceKind::Cpu {
            args[0] = "-c".into();
            args[1] = CPU_AUDIO_SNIPPET.into();
        }
        processes.run_env(
            &python.to_string_lossy(),
            &args,
            Some(&runner.install_dir),
            &crate::generate::offline_env(ModelFormat::Audio),
        )?
    };
    if ran.status != 0 {
        return Err(Error::msg(format!(
            "local audio generation failed: {}",
            first_non_empty(&ran.stderr, &ran.stdout)
        )));
    }
    let output = find_audio_output(&paths.outputs_dir(), &prefix)?;
    Ok(MediaResult {
        path: output,
        prompt: prompt.to_string(),
        kind: "audio".into(),
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
    })
}

const CPU_AUDIO_SNIPPET: &str = "import sys\nimport mlx.core as mx\nmx.set_default_device(mx.cpu)\nsys.argv = ['mlx_audio.tts.generate', *sys.argv[1:]]\nfrom mlx_audio.tts.generate import main\nmain()\n";

pub fn generate_vision(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    image_path: &Path,
    settings: &Settings,
    device: DeviceKind,
) -> Result<crate::generate::GenerateResult> {
    if !crate::model_runtime::sees_images(model) {
        return Err(Error::msg("this model cannot see images"));
    }
    require_prompt(prompt)?;
    if !image_path.is_file() {
        return Err(Error::NotFound(image_path.to_path_buf()));
    }
    ensure_files(runner, model)?;
    let ran = if model.format == ModelFormat::Mlx {
        let (program, args) = crate::generate::mlx_image_command(
            runner, model, prompt, image_path, settings, device,
        )?;
        processes.run_env(
            &program,
            &args,
            Some(&runner.install_dir),
            &crate::generate::launch_env(ModelFormat::Mlx, settings, device),
        )?
    } else {
        llama_vision(
            runner, model, processes, prompt, image_path, settings, device,
        )?
    };
    if ran.status != 0 {
        return Err(Error::msg(format!(
            "local vision generation failed: {}",
            first_non_empty(&ran.stderr, &ran.stdout)
        )));
    }
    let text = crate::generate::clean_output(&ran.stdout, prompt);
    if text.is_empty() {
        return Err(Error::msg("local vision generation returned empty text"));
    }
    Ok(crate::generate::GenerateResult {
        text,
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
        stopped: false,
    })
}

fn llama_vision(
    runner: &InstalledRunner,
    model: &InstalledModel,
    processes: &dyn ProcessRunner,
    prompt: &str,
    image_path: &Path,
    settings: &Settings,
    device: DeviceKind,
) -> Result<crate::runners::ProcessOutput> {
    let (weights, projector) = match crate::model_runtime::gguf_projector(model) {
        Some(projector) if model.format == ModelFormat::Gguf => (model.path.clone(), projector),
        _ => vision_files(model)?,
    };
    let mtmd = find_file(&runner.install_dir, &["llama-mtmd-cli"])?;
    let ngl = match device {
        DeviceKind::Gpu => "99",
        DeviceKind::Cpu => "0",
    };
    let args = vec![
        "-m".into(),
        weights.to_string_lossy().into(),
        "--threads".into(),
        crate::resources::inference_threads(),
        "--mmproj".into(),
        projector.to_string_lossy().into(),
        "--image".into(),
        image_path.to_string_lossy().into(),
        "-p".into(),
        prompt.to_string(),
        "-n".into(),
        settings.max_tokens.to_string(),
        "--temp".into(),
        settings.temperature.to_string(),
        "-ngl".into(),
        ngl.into(),
        "--offline".into(),
    ];
    processes.run_env(
        &mtmd.to_string_lossy(),
        &args,
        Some(&runner.install_dir),
        &crate::generate::launch_env(ModelFormat::Vision, settings, device),
    )
}

fn vision_files(model: &InstalledModel) -> Result<(PathBuf, PathBuf)> {
    let dir = if model.path.is_dir() {
        model.path.clone()
    } else {
        model
            .path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| Error::msg("vision model directory is missing"))?
    };
    let weights = find_named_gguf(&dir, false)?;
    let projector = find_named_gguf(&dir, true)?;
    Ok((weights, projector))
}

fn find_named_gguf(dir: &Path, projector: bool) -> Result<PathBuf> {
    let mut matches = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if !name.ends_with(".gguf") {
            continue;
        }
        let is_proj = name.to_ascii_lowercase().contains("mmproj");
        if is_proj == projector {
            matches.push(path);
        }
    }
    matches.sort();
    matches.into_iter().next().ok_or_else(|| {
        Error::msg(if projector {
            "vision projector is missing"
        } else {
            "vision model weights are missing"
        })
    })
}

fn find_audio_output(dir: &Path, prefix: &str) -> Result<PathBuf> {
    let mut matches = Vec::new();
    if dir.is_dir() {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                continue;
            };
            if name.starts_with(prefix) && name.ends_with(".wav") {
                matches.push(path);
            }
        }
    }
    matches.sort();
    matches
        .into_iter()
        .next()
        .ok_or_else(|| Error::msg("local audio generation wrote no file"))
}

fn ensure_files(runner: &InstalledRunner, model: &InstalledModel) -> Result<()> {
    if !model.path.exists() {
        return Err(Error::NotFound(model.path.clone()));
    }
    if !runner.binary.exists() {
        return Err(Error::NotFound(runner.binary.clone()));
    }
    Ok(())
}

fn require_prompt(prompt: &str) -> Result<()> {
    if prompt.trim().is_empty() {
        Err(Error::msg("prompt is empty"))
    } else {
        Ok(())
    }
}

fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis())
        .unwrap_or(0)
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
    use tempfile::tempdir;

    struct MediaFake {
        status: i32,
        stdout: String,
        stderr: String,
        write_output: bool,
    }

    impl ProcessRunner for MediaFake {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            if self.write_output {
                if let Some(index) = args.iter().position(|arg| arg == "-o") {
                    if let Some(path) = args.get(index + 1) {
                        std::fs::write(path, crate::mock::MOCK_PNG)?;
                    }
                }
                if let Some(index) = args.iter().position(|arg| arg == "--output_path") {
                    let dir = PathBuf::from(args.get(index + 1).unwrap());
                    let prefix = args
                        .windows(2)
                        .find(|pair| pair[0] == "--file_prefix")
                        .map(|pair| pair[1].clone())
                        .unwrap_or_else(|| "audio".into());
                    std::fs::create_dir_all(&dir)?;
                    std::fs::write(dir.join(format!("{prefix}_000.wav")), b"wav")?;
                    assert!(env
                        .iter()
                        .any(|(key, value)| key == "HF_HUB_OFFLINE" && value == "1"));
                }
            }
            Ok(ProcessOutput {
                status: self.status,
                stdout: self.stdout.clone(),
                stderr: self.stderr.clone(),
            })
        }
    }

    fn runner(dir: &Path, name: &str, format: ModelFormat) -> InstalledRunner {
        let binary = dir.join(name);
        std::fs::write(&binary, b"bin").unwrap();
        InstalledRunner {
            id: name.into(),
            name: name.into(),
            version: "test".into(),
            formats: vec![format],
            install_dir: dir.to_path_buf(),
            binary,
        }
    }

    #[test]
    fn attaches_files_and_rejects_bad_names() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let source = dir.path().join("photo.png");
        std::fs::write(&source, b"png-bytes").unwrap();
        let attached = attach_file(&paths, &source).unwrap();
        assert_eq!(attached.size_bytes, 9);
        assert!(attached.path.ends_with("photo.png"));
        assert!(attach_file(&paths, &dir.path().join("missing.png")).is_err());
        assert!(attach_bytes(&paths, "../x.png", b"x").is_err());
        assert!(attach_bytes(&paths, "ok.png", b"").is_err());
        assert!(attach_bytes(&paths, "  ", b"x").is_err());
    }

    #[test]
    fn generates_image_and_audio_files() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let image_runner = runner(dir.path(), "sd-cli", ModelFormat::Image);
        let image_path = dir.path().join("sd.gguf");
        std::fs::write(&image_path, b"gguf").unwrap();
        let image_model = InstalledModel {
            id: "sd-turbo-q4".into(),
            name: "sd".into(),
            format: ModelFormat::Image,
            path: image_path,
            size_bytes: 4,
        };
        let process = MediaFake {
            status: 0,
            stdout: String::new(),
            stderr: String::new(),
            write_output: true,
        };
        let image = generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "a red apple",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .unwrap();
        assert!(image.path.is_file());
        assert_eq!(image.prompt, "a red apple");
        let refused = generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "sexual assault scene",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .unwrap_err();
        assert!(crate::safety::is_refusal(&refused));
        assert!(image.offline);
        let cpu = generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "a red apple",
            &Settings::default(),
            DeviceKind::Cpu,
            None,
            None,
            None,
        )
        .unwrap();
        assert_eq!(cpu.device, DeviceKind::Cpu);

        let audio_dir = dir.path().join("kokoro");
        std::fs::create_dir_all(audio_dir.join("bin")).unwrap();
        std::fs::write(audio_dir.join("bin/python"), b"py").unwrap();
        std::fs::write(audio_dir.join("bin/mlx_audio.tts.generate"), b"tts").unwrap();
        let audio_runner = InstalledRunner {
            id: "kokoro".into(),
            name: "Kokoro".into(),
            version: "mlx-audio".into(),
            formats: vec![ModelFormat::Audio],
            install_dir: audio_dir.clone(),
            binary: audio_dir.join("bin/mlx_audio.tts.generate"),
        };
        let model_dir = dir.path().join("Kokoro-82M-4bit");
        std::fs::create_dir_all(&model_dir).unwrap();
        let audio_model = InstalledModel {
            id: "kokoro-82m-4bit".into(),
            name: "kokoro".into(),
            format: ModelFormat::Audio,
            path: model_dir,
            size_bytes: 4,
        };
        let audio = generate_audio(
            &paths,
            &audio_runner,
            &audio_model,
            &process,
            "Hello from local audio generation.",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .unwrap();
        assert!(audio.path.extension().unwrap() == "wav");
        assert!(generate_image(
            &paths,
            &image_runner,
            &audio_model,
            &process,
            "x",
            &Settings::default(),
            DeviceKind::Cpu,
            None,
            None,
            None,
        )
        .is_err());
        assert!(generate_audio(
            &paths,
            &audio_runner,
            &image_model,
            &process,
            "x",
            &Settings::default(),
            DeviceKind::Cpu,
        )
        .is_err());
        assert!(generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "  ",
            &Settings::default(),
            DeviceKind::Cpu,
            None,
            None,
            None,
        )
        .is_err());
    }

    #[test]
    fn generate_image_passes_a_reference_image() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let image_runner = runner(dir.path(), "sd-cli", ModelFormat::Image);
        let image_path = dir.path().join("sd.gguf");
        std::fs::write(&image_path, b"gguf").unwrap();
        let image_model = InstalledModel {
            id: "sd-turbo-q4".into(),
            name: "sd".into(),
            format: ModelFormat::Image,
            path: image_path,
            size_bytes: 4,
        };
        let reference = dir.path().join("portrait.png");
        std::fs::write(&reference, b"png").unwrap();
        struct RecordArgs(std::sync::Mutex<Vec<String>>);
        impl ProcessRunner for RecordArgs {
            fn run_env(
                &self,
                _program: &str,
                args: &[String],
                _cwd: Option<&std::path::PathBuf>,
                _env: &[(String, String)],
            ) -> Result<ProcessOutput> {
                *self.0.lock().unwrap() = args.to_vec();
                if let Some(index) = args.iter().position(|arg| arg == "-o") {
                    std::fs::write(&args[index + 1], crate::mock::MOCK_PNG)?;
                }
                Ok(ProcessOutput {
                    status: 0,
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }
        let process = RecordArgs(std::sync::Mutex::new(Vec::new()));
        generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "same person on the pier",
            &Settings::default(),
            DeviceKind::Gpu,
            Some(reference.as_path()),
            None,
            None,
        )
        .unwrap();
        let args = process.0.lock().unwrap().clone();
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "-i" && pair[1] == reference.to_string_lossy()));
        assert!(args
            .windows(2)
            .any(|pair| pair[0] == "--strength" && pair[1] == "0.55"));
        assert!(args.windows(2).any(|pair| pair[0] == "-m"));
        generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "same person on the pier",
            &Settings::default(),
            DeviceKind::Gpu,
            Some(reference.as_path()),
            Some(0.78),
            None,
        )
        .unwrap();
        let scene_args = process.0.lock().unwrap().clone();
        assert!(scene_args
            .windows(2)
            .any(|pair| pair[0] == "--strength" && pair[1] == "0.78"));
        generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "same person on the pier",
            &Settings::default(),
            DeviceKind::Gpu,
            Some(reference.as_path()),
            Some(0.78),
            Some("close-up, headshot"),
        )
        .unwrap();
        let negative_args = process.0.lock().unwrap().clone();
        assert!(negative_args
            .windows(2)
            .any(|pair| pair[0] == "-n" && pair[1] == "close-up, headshot"));
        assert!(generate_image(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "same person",
            &Settings::default(),
            DeviceKind::Gpu,
            Some(dir.path().join("missing.png").as_path()),
            None,
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("reference image is missing"));
        let encoder = dir.path().join("Qwen3VL-8B-Instruct-Q4_K_M.gguf");
        let vae = dir.path().join("qwen_image_2.1_vae_bf16.safetensors");
        std::fs::write(&encoder, b"llm").unwrap();
        std::fs::write(&vae, b"vae").unwrap();
        let launch = crate::image_layout::ImageLaunch {
            split: true,
            diffusion: image_model.path.clone(),
            text_encoder: Some(encoder.clone()),
            vae: Some(vae.clone()),
            sampling: "euler".into(),
            blank_negative: true,
            reference: false,
            extra_references: Vec::new(),
            vision_projector: None,
            qwen_edit: false,
        };
        generate_image_with(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "a quiet harbor",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
            &launch,
        )
        .unwrap();
        let split_args = process.0.lock().unwrap().clone();
        assert!(split_args
            .windows(2)
            .any(|pair| pair[0] == "--diffusion-model"));
        assert!(split_args
            .windows(2)
            .any(|pair| pair[0] == "--llm" && pair[1] == encoder.to_string_lossy()));
        assert!(split_args
            .windows(2)
            .any(|pair| pair[0] == "--vae" && pair[1] == vae.to_string_lossy()));
        assert!(split_args
            .windows(2)
            .any(|pair| pair[0] == "--sampling-method" && pair[1] == "euler"));
        assert!(split_args
            .windows(2)
            .any(|pair| pair[0] == "-n" && pair[1] == " "));
        assert!(!split_args.iter().any(|arg| arg == "-m"));
        let pair = dir.path().join("pair");
        std::fs::create_dir(&pair).unwrap();
        let header =
            br#"{"embed_image_indicator.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&[0; 4]);
        for name in ["ideogram4.safetensors", "ideogram4_uncond.safetensors"] {
            std::fs::write(pair.join(name), &bytes).unwrap();
        }
        let launch = crate::image_layout::ImageLaunch {
            diffusion: pair.join("ideogram4.safetensors"),
            ..launch
        };
        generate_image_with(
            &paths,
            &image_runner,
            &image_model,
            &process,
            "a quiet harbor",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
            &launch,
        )
        .unwrap();
        assert!(process
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|arg| arg == "--uncond-diffusion-model"));
    }

    #[test]
    fn media_generation_reports_failures() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let image_runner = runner(dir.path(), "sd-cli", ModelFormat::Image);
        let image_model = InstalledModel {
            id: "sd-turbo-q4".into(),
            name: "sd".into(),
            format: ModelFormat::Image,
            path: dir.path().join("missing.gguf"),
            size_bytes: 1,
        };
        let failed = MediaFake {
            status: 1,
            stdout: String::new(),
            stderr: "sd-fail".into(),
            write_output: false,
        };
        assert!(generate_image(
            &paths,
            &image_runner,
            &image_model,
            &failed,
            "apple",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .is_err());
        let present = dir.path().join("sd.gguf");
        std::fs::write(&present, b"gguf").unwrap();
        let mut model = image_model;
        model.path = present;
        assert!(generate_image(
            &paths,
            &image_runner,
            &model,
            &failed,
            "apple",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .unwrap_err()
        .to_string()
        .contains("sd-fail"));
        let silent = MediaFake {
            status: 0,
            stdout: "stdout-fail".into(),
            stderr: "  ".into(),
            write_output: false,
        };
        assert!(generate_image(
            &paths,
            &image_runner,
            &model,
            &silent,
            "apple",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .is_err());
        let mut missing_runner = image_runner;
        missing_runner.binary = dir.path().join("no-sd");
        assert!(generate_image(
            &paths,
            &missing_runner,
            &model,
            &silent,
            "apple",
            &Settings::default(),
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .is_err());
    }

    #[test]
    fn vision_reads_an_attached_image() {
        let dir = tempdir().unwrap();
        let install = dir.path().join("llama");
        std::fs::create_dir_all(&install).unwrap();
        std::fs::write(install.join("llama-completion"), b"bin").unwrap();
        std::fs::write(install.join("llama-mtmd-cli"), b"mtmd").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "b13721".into(),
            formats: vec![ModelFormat::Gguf, ModelFormat::Vision],
            install_dir: install,
            binary: dir.path().join("llama/llama-completion"),
        };
        let model_dir = dir.path().join("vision");
        std::fs::create_dir_all(&model_dir).unwrap();
        std::fs::write(model_dir.join("model.gguf"), b"gguf").unwrap();
        std::fs::write(model_dir.join("mmproj-model.gguf"), b"proj").unwrap();
        let model = InstalledModel {
            id: "smolvlm-256m-instruct-q8".into(),
            name: "vision".into(),
            format: ModelFormat::Vision,
            path: model_dir,
            size_bytes: 8,
        };
        let image = dir.path().join("red.png");
        std::fs::write(&image, b"png").unwrap();
        let process = MediaFake {
            status: 0,
            stdout: "Red.".into(),
            stderr: String::new(),
            write_output: false,
        };
        let result = generate_vision(
            &runner,
            &model,
            &process,
            "What color is this image?",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .unwrap();
        assert_eq!(result.text, "Red.");
        assert!(generate_vision(
            &runner,
            &model,
            &process,
            "What color?",
            &dir.path().join("missing.png"),
            &Settings::default(),
            DeviceKind::Cpu,
        )
        .is_err());
        let mut text_model = model.clone();
        text_model.format = ModelFormat::Gguf;
        assert!(generate_vision(
            &runner,
            &text_model,
            &process,
            "What color?",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        let empty = MediaFake {
            status: 0,
            stdout: "  ".into(),
            stderr: String::new(),
            write_output: false,
        };
        assert!(generate_vision(
            &runner,
            &model,
            &empty,
            "What color?",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        let failed = MediaFake {
            status: 1,
            stdout: String::new(),
            stderr: "mtmd-fail".into(),
            write_output: false,
        };
        assert!(generate_vision(
            &runner,
            &model,
            &failed,
            "What color?",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .unwrap_err()
        .to_string()
        .contains("mtmd-fail"));
        assert!(generate_vision(
            &runner,
            &model,
            &process,
            "  ",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        std::fs::remove_file(model.path.join("mmproj-model.gguf")).unwrap();
        assert!(generate_vision(
            &runner,
            &model,
            &process,
            "What color?",
            &image,
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
    }

    struct Recorder(std::sync::Mutex<Vec<Vec<String>>>);

    impl ProcessRunner for Recorder {
        fn run_env(
            &self,
            _program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            self.0.lock().unwrap().push(args.to_vec());
            let value = |flag: &str| {
                args.windows(2)
                    .find(|pair| pair[0] == flag)
                    .map(|pair| pair[1].clone())
            };
            if let Some(file) = value("--prompt-file") {
                assert_eq!(std::fs::read_to_string(file).unwrap(), "a red apple");
            }
            for flag in ["--output", "-o"] {
                if let Some(path) = value(flag) {
                    std::fs::write(path, crate::mock::MOCK_PNG)?;
                }
            }
            if let (Some(dir), Some(prefix)) = (value("--output_path"), value("--file_prefix")) {
                std::fs::write(Path::new(&dir).join(format!("{prefix}.wav")), b"wav")?;
            }
            Ok(ProcessOutput {
                status: 0,
                stdout: "Red.".into(),
                stderr: String::new(),
            })
        }
    }

    impl Recorder {
        fn last(&self, flag: &str) -> Option<String> {
            let calls = self.0.lock().unwrap();
            let args = calls.last().unwrap();
            args.windows(2)
                .find(|pair| pair[0] == flag)
                .map(|pair| pair[1].clone())
        }
    }

    #[test]
    fn runs_mflux_bilingual_audio_and_shared_vision() {
        use crate::model_runtime::tests::{installed, mflux_folder, weights};
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path().join("home"));
        let recorder = Recorder(std::sync::Mutex::new(Vec::new()));
        let python_runner = runner(dir.path(), "tool", ModelFormat::Image);
        std::fs::write(dir.path().join("python"), b"py").unwrap();
        std::fs::write(dir.path().join("llama-tts"), b"tts").unwrap();
        std::fs::write(dir.path().join("llama-mtmd-cli"), b"mtmd").unwrap();
        let mut settings = Settings {
            speech_language: "pt-BR".into(),
            ..Settings::default()
        };

        let kokoro = dir.path().join("kokoro-model");
        std::fs::create_dir_all(&kokoro).unwrap();
        std::fs::write(kokoro.join("config.json"), br#"{"model_type":"kokoro"}"#).unwrap();
        let kokoro = installed(ModelFormat::Audio, &kokoro);
        generate_audio(
            &paths,
            &python_runner,
            &kokoro,
            &recorder,
            "Olá. Sim.",
            &settings,
            DeviceKind::Cpu,
        )
        .unwrap();
        assert_eq!(recorder.last("--voice").unwrap(), "pf_dora");
        assert_eq!(recorder.last("--lang_code").unwrap(), "p");
        assert_eq!(recorder.last("--text").unwrap(), "Olá.\nSim.");
        assert_eq!(kokoro_voice("am_michael", "pt-BR").0, "pm_alex");
        assert_eq!(kokoro_voice("pm_santa", "pt-BR").0, "pm_santa");
        assert_eq!(kokoro_voice("pm_alex", "en-US").0, "am_michael");
        assert_eq!(kokoro_voice("ryan", "en-US").0, "af_heart");
        assert_eq!(
            kokoro_voice("bf_emma", "en-US"),
            ("bf_emma".to_string(), "b")
        );

        std::fs::write(
            kokoro.path.join("config.json"),
            br#"{"model_type":"qwen3_tts"}"#,
        )
        .unwrap();
        settings.audio_speed = 1.5;
        generate_audio(
            &paths,
            &python_runner,
            &kokoro,
            &recorder,
            "Olá",
            &settings,
            DeviceKind::Gpu,
        )
        .unwrap();
        assert_eq!(recorder.last("--voice").unwrap(), "vivian");
        assert_eq!(recorder.last("--lang_code").unwrap(), "portuguese");
        assert_eq!(recorder.last("--speed").unwrap(), "1");
        let english = Settings {
            speech_language: "en-US".into(),
            audio_voice: "Ryan".into(),
            ..Settings::default()
        };
        assert_eq!(
            audio_voice(&kokoro, &english),
            ("ryan".to_string(), "english")
        );

        let gguf = dir.path().join("chatterbox");
        std::fs::create_dir_all(&gguf).unwrap();
        std::fs::write(gguf.join("chatterbox.gguf"), b"g").unwrap();
        std::fs::write(gguf.join("mmproj-chatterbox.gguf"), b"p").unwrap();
        let gguf = installed(ModelFormat::Audio, &gguf);
        let spoken = generate_audio(
            &paths,
            &python_runner,
            &gguf,
            &recorder,
            "Olá",
            &settings,
            DeviceKind::Gpu,
        )
        .unwrap();
        assert!(spoken.path.extension().unwrap() == "wav");
        assert_eq!(recorder.last("--tts-lang").unwrap(), "pt");
        let failed = MediaFake {
            status: 1,
            stdout: String::new(),
            stderr: "no".into(),
            write_output: true,
        };
        assert!(generate_audio(
            &paths,
            &python_runner,
            &gguf,
            &failed,
            "Hi",
            &english,
            DeviceKind::Cpu
        )
        .is_err());

        let flux = dir.path().join("flux");
        mflux_folder(&flux);
        let mut flux = installed(ModelFormat::Image, &flux);
        let layout = crate::image_layout::inspect_image_model(&paths, &flux).unwrap();
        assert_eq!(layout.family, "flux2_klein4");
        assert_eq!(crate::references::limit(&flux, false), 4);
        let photo = dir.path().join("photo.png");
        std::fs::write(&photo, b"png").unwrap();
        let image = generate_image(
            &paths,
            &python_runner,
            &flux,
            &recorder,
            "a red apple",
            &settings,
            DeviceKind::Gpu,
            None,
            None,
            Some("blurry"),
        )
        .unwrap();
        assert!(image.path.is_file());
        assert!(!image.path.with_extension("prompt").exists());
        assert_eq!(recorder.last("--base-model").unwrap(), "flux2-klein-4b");
        assert_eq!(recorder.last("--seed").unwrap(), "42");
        settings.image_seed = -1;
        generate_image(
            &paths,
            &python_runner,
            &flux,
            &recorder,
            "a red apple",
            &settings,
            DeviceKind::Gpu,
            None,
            None,
            None,
        )
        .unwrap();
        assert!(recorder.last("--seed").is_none());
        settings.image_seed = 7;
        generate_image(
            &paths,
            &python_runner,
            &flux,
            &recorder,
            "a red apple",
            &settings,
            DeviceKind::Cpu,
            Some(&photo),
            None,
            None,
        )
        .unwrap();
        assert_eq!(recorder.last("--seed").unwrap(), "7");
        assert!(recorder.last("--image").is_some());
        let mut launch = crate::image_layout::launch_for(&paths, &flux).unwrap();
        launch.reference = true;
        launch.extra_references = vec![photo.clone()];
        generate_image_with(
            &paths,
            &python_runner,
            &flux,
            &recorder,
            "a red apple",
            &settings,
            DeviceKind::Gpu,
            Some(&photo),
            None,
            None,
            &launch,
        )
        .unwrap();
        assert!(recorder.last("--image-paths").is_some());
        flux.name = "z-image".into();
        generate_image_with(
            &paths,
            &python_runner,
            &flux,
            &recorder,
            "a red apple",
            &settings,
            DeviceKind::Gpu,
            Some(&photo),
            None,
            None,
            &launch,
        )
        .unwrap();
        assert!(recorder.last("--image-paths").is_none());
        std::fs::remove_dir_all(flux.path.join("vae")).unwrap();
        flux.id = crate::catalog::MFLUX_MODEL_ID.into();
        assert!(
            !crate::image_layout::inspect_image_model(&paths, &flux)
                .unwrap()
                .ready
        );

        let mlx = dir.path().join("vlm");
        std::fs::create_dir_all(&mlx).unwrap();
        std::fs::write(
            mlx.join("config.json"),
            br#"{"model_type":"qwen4_moe","vision_config":{}}"#,
        )
        .unwrap();
        weights(&mlx.join("model.safetensors"), &["vision_tower.blocks"]);
        let mlx = installed(ModelFormat::Mlx, &mlx);
        assert!(crate::generate::mlx_uses_vlm(&mlx));
        assert_eq!(
            generate_vision(
                &python_runner,
                &mlx,
                &recorder,
                "Color?",
                &photo,
                &settings,
                DeviceKind::Gpu
            )
            .unwrap()
            .text,
            "Red."
        );
        assert!(recorder
            .0
            .lock()
            .unwrap()
            .last()
            .unwrap()
            .last()
            .unwrap()
            .ends_with("photo.png"));

        let chat = dir.path().join("chat.gguf");
        std::fs::write(&chat, b"g").unwrap();
        let stored = crate::model_runtime::projector_dir(&chat);
        std::fs::create_dir_all(&stored).unwrap();
        std::fs::write(stored.join("mmproj-F16.gguf"), b"p").unwrap();
        generate_vision(
            &python_runner,
            &installed(ModelFormat::Gguf, &chat),
            &recorder,
            "Color?",
            &photo,
            &settings,
            DeviceKind::Gpu,
        )
        .unwrap();
        assert_eq!(recorder.last("-m").unwrap(), chat.to_string_lossy());
    }

    #[test]
    fn audio_requires_python_and_output() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let runner = InstalledRunner {
            id: "kokoro".into(),
            name: "Kokoro".into(),
            version: "mlx-audio".into(),
            formats: vec![ModelFormat::Audio],
            install_dir: dir.path().to_path_buf(),
            binary: dir.path().join("mlx_audio.tts.generate"),
        };
        std::fs::write(&runner.binary, b"tts").unwrap();
        let model = InstalledModel {
            id: "kokoro".into(),
            name: "kokoro".into(),
            format: ModelFormat::Audio,
            path: dir.path().to_path_buf(),
            size_bytes: 1,
        };
        let process = MediaFake {
            status: 0,
            stdout: String::new(),
            stderr: String::new(),
            write_output: false,
        };
        assert!(generate_audio(
            &paths,
            &runner,
            &model,
            &process,
            "Hello",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        std::fs::write(dir.path().join("python"), b"py").unwrap();
        assert!(generate_audio(
            &paths,
            &runner,
            &model,
            &process,
            "Hello",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        let failed = MediaFake {
            status: 1,
            stdout: String::new(),
            stderr: "tts-fail".into(),
            write_output: false,
        };
        assert!(generate_audio(
            &paths,
            &runner,
            &model,
            &failed,
            "Hello",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .unwrap_err()
        .to_string()
        .contains("tts-fail"));
        let mut file_model = model;
        file_model.path = dir.path().join("not-a-dir");
        std::fs::write(&file_model.path, b"x").unwrap();
        assert!(generate_audio(
            &paths,
            &runner,
            &file_model,
            &process,
            "Hello",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
        assert!(generate_audio(
            &paths,
            &runner,
            &file_model,
            &process,
            " ",
            &Settings::default(),
            DeviceKind::Gpu,
        )
        .is_err());
    }
}
