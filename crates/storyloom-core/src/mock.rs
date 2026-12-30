use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::generate::GenerateResult;
use crate::hardware::DeviceKind;
use crate::media::MediaResult;
use crate::models::{load_installed, save_installed, InstalledModel};
use crate::paths::AppPaths;
use crate::runners::{
    load_installed as load_runners, save_installed as save_runners, CancelCheck, InstalledRunner,
};

pub const MOCK_RUNNER_ID: &str = "mock";
pub const MOCK_CHAT_MODEL_ID: &str = "mock-chat";
pub const MOCK_IMAGE_MODEL_ID: &str = "mock-image";
pub const MOCK_AUDIO_MODEL_ID: &str = "mock-audio";
pub const MOCK_REPLY: &str =
    "*The harbor goes quiet.* The harbor stays quiet. I am a mock local model, so this reply appears one piece at a time.";
pub const MOCK_REGEN_REPLY: &str =
    "The tide turns. This is another mock reply, so regenerate can show a new line.";
pub const MOCK_SHORT_REPLY: &str = "Hey.\n\nYou free?";

pub(crate) const MOCK_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x20, 0x00, 0x00, 0x00, 0x20, 0x08, 0x02, 0x00, 0x00, 0x00, 0xfc, 0x18, 0xed,
    0xa3, 0x00, 0x00, 0x00, 0x4f, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x10, 0xd9, 0xb1, 0x0c,
    0x8e, 0x38, 0x64, 0x74, 0xe0, 0x88, 0x5a, 0xe2, 0x0c, 0x34, 0x35, 0x1d, 0xc8, 0x65, 0xa0, 0xa9,
    0xe9, 0x50, 0x0b, 0x68, 0x67, 0x3a, 0xc8, 0x02, 0x9a, 0x9a, 0x8e, 0x62, 0x01, 0x8d, 0x62, 0x9b,
    0x81, 0xa6, 0xa6, 0x43, 0x2d, 0xa0, 0x69, 0x4a, 0x65, 0x18, 0xcd, 0x07, 0xa3, 0xf9, 0x60, 0x34,
    0x1f, 0x8c, 0xe6, 0x83, 0xd1, 0x7c, 0x30, 0x9a, 0x0f, 0x46, 0xf3, 0xc1, 0x68, 0x3e, 0x18, 0xcd,
    0x07, 0x60, 0x04, 0x00, 0x1f, 0xd0, 0x84, 0x2e, 0x04, 0x53, 0x74, 0x8c, 0x00, 0x00, 0x00, 0x00,
    0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

pub fn mock_requested() -> bool {
    matches!(
        std::env::var("STORYLOOM_MOCK").ok().as_deref(),
        Some("1" | "true" | "TRUE" | "yes")
    )
}

pub fn is_mock_model(id: &str) -> bool {
    matches!(
        id,
        MOCK_CHAT_MODEL_ID | MOCK_IMAGE_MODEL_ID | MOCK_AUDIO_MODEL_ID
    )
}

pub fn chunk_delay() -> Duration {
    let millis = std::env::var("STORYLOOM_MOCK_DELAY_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(35);
    Duration::from_millis(millis)
}

pub fn install_runner(paths: &AppPaths) -> Result<InstalledRunner> {
    paths.ensure_layout()?;
    let dir = paths.runner_dir(MOCK_RUNNER_ID, "1");
    std::fs::create_dir_all(&dir)?;
    let binary = dir.join("mock-runner");
    std::fs::write(&binary, b"mock runner\n")?;
    let installed = InstalledRunner {
        id: MOCK_RUNNER_ID.into(),
        name: "Mock".into(),
        version: "1".into(),
        formats: vec![ModelFormat::Gguf, ModelFormat::Image, ModelFormat::Audio],
        install_dir: dir,
        binary,
    };
    let mut all = load_runners(paths)?;
    all.retain(|item| item.id != installed.id);
    all.push(installed.clone());
    save_runners(paths, &all)?;
    Ok(installed)
}

pub fn install_model(paths: &AppPaths, id: &str) -> Result<InstalledModel> {
    paths.ensure_layout()?;
    if load_runners(paths)?
        .iter()
        .all(|runner| runner.id != MOCK_RUNNER_ID)
    {
        install_runner(paths)?;
    }
    let (name, format, filename) = match id {
        MOCK_CHAT_MODEL_ID => ("Mock Chat", ModelFormat::Gguf, "mock-chat.gguf"),
        MOCK_IMAGE_MODEL_ID => ("Mock Image", ModelFormat::Image, "mock-image.png"),
        MOCK_AUDIO_MODEL_ID => ("Mock Audio", ModelFormat::Audio, "mock-audio"),
        other => return Err(Error::msg(format!("unknown mock model: {other}"))),
    };
    let dest = paths.model_path(filename);
    if format == ModelFormat::Audio {
        std::fs::create_dir_all(&dest)?;
        std::fs::write(dest.join("mock.txt"), b"mock audio model\n")?;
    } else if format == ModelFormat::Image {
        std::fs::write(&dest, MOCK_PNG)?;
    } else {
        std::fs::write(&dest, b"mock chat model\n")?;
    }
    let size = if dest.is_dir() {
        16
    } else {
        std::fs::metadata(&dest)?.len()
    };
    let installed = InstalledModel {
        id: id.into(),
        name: name.into(),
        format,
        path: dest,
        size_bytes: size,
    };
    let mut all = load_installed(paths)?;
    all.retain(|item| item.id != installed.id);
    all.push(installed.clone());
    save_installed(paths, &all)?;
    Ok(installed)
}

pub fn enable(paths: &AppPaths) -> Result<()> {
    install_runner(paths)?;
    install_model(paths, MOCK_CHAT_MODEL_ID)?;
    install_model(paths, MOCK_IMAGE_MODEL_ID)?;
    install_model(paths, MOCK_AUDIO_MODEL_ID)?;
    Ok(())
}

pub fn generate_stream<F>(
    prompt: &str,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
) -> Result<GenerateResult>
where
    F: FnMut(&str) -> Result<()>,
{
    if prompt.trim().is_empty() {
        return Err(Error::msg("prompt is empty"));
    }
    let delay = chunk_delay();
    let mut text = String::new();
    let mut stopped = false;
    let reply = mock_reply_for(prompt);
    for chunk in mock_chunks(&reply) {
        if cancel.cancelled() {
            stopped = true;
            break;
        }
        on_chunk(&chunk)?;
        text.push_str(&chunk);
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
    }
    if text.is_empty() && !stopped {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(GenerateResult {
        text,
        device,
        runner_id: MOCK_RUNNER_ID.into(),
        model_id: MOCK_CHAT_MODEL_ID.into(),
        offline: true,
        stopped,
    })
}

pub fn generate_image(paths: &AppPaths, prompt: &str, device: DeviceKind) -> Result<MediaResult> {
    generate_derived_image(
        &crate::safety::SafetyCheckers::builtin(),
        paths,
        prompt,
        device,
        false,
    )
}

pub(crate) fn generate_derived_image(
    safety: &crate::safety::SafetyCheckers,
    paths: &AppPaths,
    prompt: &str,
    device: DeviceKind,
    derived: bool,
) -> Result<MediaResult> {
    require_prompt(prompt)?;
    paths.ensure_layout()?;
    let mut output = paths
        .outputs_dir()
        .join(format!("mock-image-{}.png", stamp()));
    while output.exists() {
        std::thread::sleep(std::time::Duration::from_millis(1));
        output = paths
            .outputs_dir()
            .join(format!("mock-image-{}.png", stamp()));
    }
    safety.publish_image(paths, &output, MOCK_PNG, derived)?;
    Ok(MediaResult {
        path: output,
        prompt: prompt.to_string(),
        kind: "image".into(),
        device,
        runner_id: MOCK_RUNNER_ID.into(),
        model_id: MOCK_IMAGE_MODEL_ID.into(),
        offline: true,
    })
}

pub fn generate_audio(paths: &AppPaths, prompt: &str, device: DeviceKind) -> Result<MediaResult> {
    require_prompt(prompt)?;
    paths.ensure_layout()?;
    let output = paths
        .outputs_dir()
        .join(format!("mock-audio-{}.wav", stamp()));
    write_wav(&output)?;
    Ok(MediaResult {
        path: output,
        prompt: prompt.to_string(),
        kind: "audio".into(),
        device,
        runner_id: MOCK_RUNNER_ID.into(),
        model_id: MOCK_AUDIO_MODEL_ID.into(),
        offline: true,
    })
}

pub(crate) const MOCK_SCENE: &str =
    "Full-body pose at the current place, doing the current action, with the surrounding scenery visible.";

pub fn mock_reply_for(prompt: &str) -> String {
    if prompt.contains("STORYLOOM_IMAGE_PROMPT") {
        let moment = prompt.rsplit("Moment:").next().unwrap_or("").trim();
        format!("{MOCK_SCENE} {moment}")
    } else if prompt.contains(crate::background::MEMORY_SEPARATOR) {
        let memory = prompt
            .split_once(crate::background::MEMORY_SEPARATOR)
            .map(|(_, rest)| rest)
            .unwrap_or("");
        format!(
            "Character status: speakers are at the harbor, and the scene is still open.\n{}\n{}",
            crate::background::MEMORY_SEPARATOR,
            mock_memory_update(memory)
        )
    } else if prompt.contains("STORYLOOM_MEMORY_CLEANUP") {
        "NONE".into()
    } else if prompt.contains("STORYLOOM_MEMORY") {
        mock_memory_update(prompt)
    } else if prompt.contains("STORYLOOM_EXTRACT") {
        let light = prompt.contains("lighter notes");
        if light {
            "FACT: Harbor is quiet.\nSCENE: They talked.".into()
        } else {
            "FACT: The harbor stays quiet.\nSCENE: The mock local model answered at the harbor."
                .into()
        }
    } else if prompt.contains("STORYLOOM_CONDENSE") {
        "Condensed harbor status: the characters are still at the harbor.".into()
    } else if prompt.contains("STORYLOOM_SUMMARIZE") {
        "Character status: speakers are at the harbor, and the scene is still open.".into()
    } else if prompt.contains("STORYLOOM_HELPER_TOOLS") && !prompt.contains("TOOL_RESULT") {
        if prompt.to_lowercase().contains("status") {
            "TOOL status".into()
        } else {
            "I can help you configure the app.".into()
        }
    } else if prompt.contains("STORYLOOM_HELPER_TOOLS") && prompt.contains("TOOL_RESULT") {
        "The app status is ready.".into()
    } else if prompt.contains("STORYLOOM_HISTORY_TOOLS") && !prompt.contains("TOOL_RESULT") {
        "TOOL grep: harbor".into()
    } else if prompt.contains(MOCK_REPLY) {
        MOCK_REGEN_REPLY.into()
    } else if prompt.contains("Conversation style: short messages")
        || prompt.contains(crate::response::SPLIT_INSTRUCTION)
    {
        let mut reply = MOCK_SHORT_REPLY.to_string();
        if prompt.contains("limited to always") {
            reply.push_str("\nIMAGE: lantern on the harbor wall");
        }
        reply
    } else if prompt.contains("limited to always") {
        format!("{MOCK_REPLY}\nIMAGE: lantern on the harbor wall")
    } else {
        MOCK_REPLY.into()
    }
}

fn mock_memory_update(prompt: &str) -> String {
    let turn = prompt
        .split("Turn:\n")
        .nth(1)
        .unwrap_or("")
        .split("\nStored:")
        .next()
        .unwrap_or("")
        .trim();
    let lower = turn.to_lowercase();
    if lower.contains("harbor wall") {
        return "NEW SCENE: We are standing on the harbor wall.".into();
    }
    if lower.contains("lantern room") {
        return "NEW SCENE: We are standing in the lantern room.".into();
    }
    if lower.contains("coat pocket") {
        return "NEW FACT: The spare brass key is in the coat pocket.".into();
    }
    if lower.contains("blue tin") {
        return "NEW FACT: The spare brass key is in the blue tin.".into();
    }
    if lower.contains(" is ") || lower.contains(" are ") || lower.contains("keeps ") {
        let line = turn
            .lines()
            .find(|line| line.starts_with("user:"))
            .unwrap_or(turn)
            .trim_start_matches("user:")
            .trim();
        if line.len() >= 16 && !line.ends_with('?') {
            return format!("NEW FACT: {line}");
        }
    }
    "NONE".into()
}

fn mock_chunks(reply: &str) -> Vec<String> {
    if reply.contains('\n') {
        return reply.split_inclusive('\n').map(str::to_string).collect();
    }
    reply
        .split_whitespace()
        .enumerate()
        .map(|(index, word)| {
            if index == 0 {
                word.to_string()
            } else {
                format!(" {word}")
            }
        })
        .collect()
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

fn write_wav(path: &Path) -> Result<()> {
    let sample_rate = 8000u32;
    let samples: Vec<i16> = (0..sample_rate / 5)
        .map(|index| {
            let t = index as f32 / sample_rate as f32;
            ((t * 440.0 * std::f32::consts::TAU).sin() * 8000.0) as i16
        })
        .collect();
    let data_len = (samples.len() * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + data_len as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&sample.to_le_bytes());
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runners::NeverCancel;
    use tempfile::tempdir;

    struct StopAfter {
        remaining: std::sync::atomic::AtomicUsize,
    }

    impl CancelCheck for StopAfter {
        fn cancelled(&self) -> bool {
            let left = self.remaining.load(std::sync::atomic::Ordering::SeqCst);
            if left == 0 {
                true
            } else {
                self.remaining
                    .store(left - 1, std::sync::atomic::Ordering::SeqCst);
                false
            }
        }
    }

    #[test]
    fn mock_install_stream_stop_and_media() {
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        enable(&paths).unwrap();
        assert!(is_mock_model(MOCK_CHAT_MODEL_ID));
        assert!(!is_mock_model("smollm2-135m-instruct-q4"));
        assert!(install_model(&paths, "nope").is_err());
        let mut chunks = Vec::new();
        let result = generate_stream("Hello", DeviceKind::Cpu, &NeverCancel, &mut |chunk| {
            chunks.push(chunk.to_string());
            Ok(())
        })
        .unwrap();
        assert!(!result.stopped);
        assert_eq!(result.runner_id, MOCK_RUNNER_ID);
        assert_eq!(chunks.concat(), MOCK_REPLY);
        assert!(chunks.len() > 3);
        let regen =
            generate_stream(MOCK_REPLY, DeviceKind::Cpu, &NeverCancel, &mut |_| Ok(())).unwrap();
        assert_eq!(regen.text, MOCK_REGEN_REPLY);
        assert!(mock_reply_for("STORYLOOM_EXTRACT\nlighter notes").contains("Harbor is quiet"));
        assert_eq!(
            mock_reply_for(
                "STORYLOOM_MEMORY\nTurn:\nuser: We are standing in the lantern room.\nStored:\n(none)\n"
            ),
            "NEW SCENE: We are standing in the lantern room."
        );
        assert_eq!(
            mock_reply_for("STORYLOOM_MEMORY\nTurn:\nuser: Hello.\nStored:\n(none)\n"),
            "NONE"
        );
        assert!(mock_reply_for("STORYLOOM_EXTRACT").contains("FACT:"));
        assert!(mock_reply_for("STORYLOOM_SUMMARIZE").contains("Character status"));
        assert!(mock_reply_for("STORYLOOM_CONDENSE").contains("Condensed"));
        assert!(
            mock_reply_for("STORYLOOM_IMAGE_PROMPT\nMoment: ledger on the desk")
                .contains("ledger on the desk")
        );
        assert_eq!(
            mock_reply_for("STORYLOOM_HISTORY_TOOLS"),
            "TOOL grep: harbor"
        );
        assert_eq!(
            mock_reply_for("STORYLOOM_HISTORY_TOOLS\nTOOL_RESULT"),
            MOCK_REPLY
        );
        assert_eq!(
            mock_reply_for("Conversation style: short messages"),
            MOCK_SHORT_REPLY
        );
        assert!(mock_reply_for("limited to always").contains("IMAGE:"));
        let mut short_chunks = Vec::new();
        let short = generate_stream(
            "Conversation style: short messages",
            DeviceKind::Cpu,
            &NeverCancel,
            &mut |chunk| {
                short_chunks.push(chunk.to_string());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(short.text, MOCK_SHORT_REPLY);
        assert_eq!(short_chunks.concat(), MOCK_SHORT_REPLY);
        assert!(generate_stream("  ", DeviceKind::Cpu, &NeverCancel, &mut |_| Ok(())).is_err());
        let stopped = generate_stream(
            "Hello",
            DeviceKind::Cpu,
            &StopAfter {
                remaining: std::sync::atomic::AtomicUsize::new(2),
            },
            &mut |_| Ok(()),
        )
        .unwrap();
        assert!(stopped.stopped);
        assert!(!stopped.text.is_empty());
        assert!(stopped.text.len() < MOCK_REPLY.len());
        let image = generate_image(&paths, "harbor", DeviceKind::Cpu).unwrap();
        assert!(image.path.is_file());
        assert_eq!(std::fs::read(&image.path).unwrap()[..8], MOCK_PNG[..8]);
        let audio = generate_audio(&paths, "hello", DeviceKind::Cpu).unwrap();
        assert!(audio.path.is_file());
        assert!(generate_image(&paths, " ", DeviceKind::Cpu).is_err());
        assert!(generate_audio(&paths, "", DeviceKind::Cpu).is_err());
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
        assert!(mock_requested() || !mock_requested());
        std::env::set_var("STORYLOOM_MOCK", "1");
        assert!(mock_requested());
        std::env::remove_var("STORYLOOM_MOCK");
    }
}
