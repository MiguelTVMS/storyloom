use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::models::model_file;
use crate::paths::AppPaths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelContextLimit {
    pub model_id: String,
    pub context_limit: Option<u32>,
    pub recommended_context: Option<u32>,
}

pub fn recommended_context(limit: u32) -> u32 {
    limit.min(8192).max(1)
}

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;

/// The memory a working context is sized from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContextMemory {
    /// Memory this computer gives to models.
    pub usable: u64,
    /// Weights of the selected model.
    pub model: u64,
    /// Memory of the other loaded models.
    pub others: u64,
}

/// Estimated bytes of context cache for one token, growing with the model's size.
fn token_bytes(model: u64) -> u64 {
    let mib = (model / MIB).max(1);
    // 64 KiB for each square root of a GiB of weights.
    (mib.isqrt() * 2 * KIB).max(32 * KIB)
}

pub(crate) fn text_bytes(weights: u64, context: u32) -> u64 {
    weights
        .saturating_add(weights / 10)
        .saturating_add(512 * MIB)
        .saturating_add(token_bytes(weights).saturating_mul(u64::from(context)))
}

/// Sizes a working context to half of the memory left after the selected model and the
/// other loaded models, and never above the model's context limit.
pub fn working_context(memory: ContextMemory, limit: u32) -> u32 {
    let buffers = (512 * MIB).min(memory.usable / 32) + memory.model / 10;
    let taken = memory
        .model
        .saturating_add(buffers)
        .saturating_add(memory.others);
    let cache = memory.usable.saturating_sub(taken) / 2;
    let tokens = cache / token_bytes(memory.model);
    let step = if tokens >= 4096 { 1024 } else { 256 };
    let rounded = (tokens / step * step).max(1024);
    rounded.min(u64::from(limit)).max(1) as u32
}

pub fn model_context_limit(paths: &AppPaths, model_id: &str) -> Result<ModelContextLimit> {
    let model = model_file(paths, model_id)?;
    let context_limit = read_context_limit(&model.path);
    Ok(ModelContextLimit {
        model_id: model_id.to_string(),
        recommended_context: context_limit.map(recommended_context),
        context_limit,
    })
}

/// A Strata PLE file is an embedding table. It is not a chat model.
pub fn reject_companion_gguf(path: &Path) -> Result<()> {
    if gguf_architecture(path).as_deref() == Some("strata-ple") || ple_table_name(path) {
        return Err(crate::error::Error::msg(
            "this file is a PLE table, not a chat model",
        ));
    }
    Ok(())
}

pub fn gguf_architecture(path: &Path) -> Option<String> {
    gguf_string(path, "general.architecture")
}

pub fn gguf_string(path: &Path, wanted: &str) -> Option<String> {
    let file = File::open(path).ok()?;
    let mut file = BufReader::new(file);
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" {
        return None;
    }
    let version = read_u32(&mut file)?;
    let kv_count = if version >= 2 {
        let _tensors = read_u64(&mut file)?;
        read_u64(&mut file)?
    } else {
        let _tensors = read_u32(&mut file)? as u64;
        read_u32(&mut file)? as u64
    };
    if kv_count > 10_000 {
        return None;
    }
    for _ in 0..kv_count {
        let key = read_string(&mut file)?;
        let kind = read_u32(&mut file)?;
        if key == wanted && kind == 8 {
            return read_string(&mut file);
        }
        skip_value(&mut file, kind)?;
    }
    None
}

fn ple_table_name(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    name.contains("-ple-") || name.contains("_ple_") || name.starts_with("ple-")
}

pub fn read_context_limit(path: &Path) -> Option<u32> {
    if path.is_dir() {
        if let Some(limit) = read_config_limit(&path.join("config.json")) {
            return Some(limit);
        }
        return read_folder_gguf_limit(path);
    }
    if path.extension().and_then(|ext| ext.to_str()) == Some("gguf") {
        return read_gguf_limit(path);
    }
    if let Some(parent) = path.parent() {
        if let Some(limit) = read_config_limit(&parent.join("config.json")) {
            return Some(limit);
        }
    }
    None
}

fn read_folder_gguf_limit(path: &Path) -> Option<u32> {
    let mut best = None;
    let entries = std::fs::read_dir(path).ok()?;
    for entry in entries.flatten() {
        let child = entry.path();
        let name = child
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !name.ends_with(".gguf") || name.contains("mmproj") || name.contains("ple") {
            continue;
        }
        if let Some(limit) = read_gguf_limit(&child) {
            best = Some(best.map_or(limit, |current: u32| current.max(limit)));
        }
    }
    best
}

fn read_config_limit(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    for key in [
        "max_position_embeddings",
        "model_max_length",
        "max_sequence_length",
        "n_positions",
        "seq_length",
    ] {
        if let Some(limit) = value.get(key).and_then(|item| item.as_u64()) {
            if limit > 0 && limit <= u64::from(u32::MAX) {
                return Some(limit as u32);
            }
        }
    }
    None
}

fn read_gguf_limit(path: &Path) -> Option<u32> {
    let file = File::open(path).ok()?;
    let mut file = BufReader::new(file);
    let mut magic = [0_u8; 4];
    file.read_exact(&mut magic).ok()?;
    if &magic != b"GGUF" {
        return None;
    }
    let version = read_u32(&mut file)?;
    let kv_count = if version >= 2 {
        let _tensors = read_u64(&mut file)?;
        read_u64(&mut file)?
    } else {
        let _tensors = read_u32(&mut file)? as u64;
        read_u32(&mut file)? as u64
    };
    if kv_count > 10_000 {
        return None;
    }
    for _ in 0..kv_count {
        let key = read_string(&mut file)?;
        let kind = read_u32(&mut file)?;
        if key.ends_with(".context_length") || key == "context_length" {
            if let Some(limit) = read_number(&mut file, kind) {
                return Some(limit);
            }
        }
        skip_value(&mut file, kind)?;
    }
    None
}

fn read_number<R: Read>(file: &mut R, kind: u32) -> Option<u32> {
    let value = match kind {
        4 => u64::from(read_u32(file)?),
        5 => read_u32(file)? as i32 as u64,
        10 => read_u64(file)?,
        11 => read_u64(file)? as i64 as u64,
        _ => return None,
    };
    if value == 0 || value > u64::from(u32::MAX) {
        None
    } else {
        Some(value as u32)
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::SMOKE_MODEL_ID;
    use crate::mock::{enable, MOCK_CHAT_MODEL_ID};
    use tempfile::tempdir;

    fn write_gguf(path: &Path, key: &str, limit: u32) {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u64.to_le_bytes());
        bytes.extend_from_slice(&2_u64.to_le_bytes());
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, "llama");
        write_string(&mut bytes, key);
        bytes.extend_from_slice(&4_u32.to_le_bytes());
        bytes.extend_from_slice(&limit.to_le_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    fn write_string(bytes: &mut Vec<u8>, value: &str) {
        bytes.extend_from_slice(&(value.len() as u64).to_le_bytes());
        bytes.extend_from_slice(value.as_bytes());
    }

    #[test]
    fn reads_gguf_and_config_context_limits() {
        let dir = tempdir().unwrap();
        let gguf = dir.path().join("model.gguf");
        write_gguf(&gguf, "llama.context_length", 8192);
        assert_eq!(read_context_limit(&gguf), Some(8192));
        assert_eq!(recommended_context(8192), 8192);

        let folder = dir.path().join("mlx");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(
            folder.join("config.json"),
            r#"{"max_position_embeddings":2048}"#,
        )
        .unwrap();
        assert_eq!(read_context_limit(&folder), Some(2048));
        assert_eq!(recommended_context(2048), 2048);
        let vision = dir.path().join("vision-folder");
        std::fs::create_dir(&vision).unwrap();
        write_gguf(&vision.join("model.gguf"), "qwen.context_length", 4096);
        write_gguf(&vision.join("mmproj.gguf"), "clip.context_length", 1024);
        assert_eq!(read_context_limit(&vision), Some(4096));
        assert_eq!(read_context_limit(&dir.path().join("missing.gguf")), None);
        std::fs::write(dir.path().join("bad.gguf"), b"nope").unwrap();
        assert_eq!(read_context_limit(&dir.path().join("bad.gguf")), None);

        let ple = dir.path().join("Qwen4-35B-A3B-PLE-Q4.gguf");
        write_gguf_arch(&ple, "strata-ple");
        assert_eq!(gguf_architecture(&ple).as_deref(), Some("strata-ple"));
        assert!(reject_companion_gguf(&ple).is_err());
        assert!(reject_companion_gguf(&gguf).is_ok());
        assert!(reject_companion_gguf(&dir.path().join("bad.gguf")).is_ok());
        let named = dir.path().join("model_ple_table.gguf");
        std::fs::write(&named, b"nope").unwrap();
        assert!(reject_companion_gguf(&named).is_err());

        let vocab = dir.path().join("vocab.gguf");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u64.to_le_bytes());
        bytes.extend_from_slice(&2_u64.to_le_bytes());
        write_string(&mut bytes, "tokenizer.ggml.tokens");
        bytes.extend_from_slice(&9_u32.to_le_bytes());
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u64.to_le_bytes());
        write_string(&mut bytes, "hello");
        write_string(&mut bytes, "world");
        write_string(&mut bytes, "llama.context_length");
        bytes.extend_from_slice(&4_u32.to_le_bytes());
        bytes.extend_from_slice(&16384_u32.to_le_bytes());
        std::fs::write(&vocab, bytes).unwrap();
        assert_eq!(read_context_limit(&vocab), Some(16384));

        let skipped = dir.path().join("skipped.gguf");
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&1_u32.to_le_bytes());
        bytes.extend_from_slice(&0_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u32.to_le_bytes());
        write_string(&mut bytes, "general.name");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, "table");
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, "llama");
        std::fs::write(&skipped, bytes).unwrap();
        assert_eq!(gguf_architecture(&skipped).as_deref(), Some("llama"));
    }

    fn write_gguf_arch(path: &Path, architecture: &str) {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"GGUF");
        bytes.extend_from_slice(&3_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        bytes.extend_from_slice(&1_u64.to_le_bytes());
        write_string(&mut bytes, "general.architecture");
        bytes.extend_from_slice(&8_u32.to_le_bytes());
        write_string(&mut bytes, architecture);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn working_context_follows_memory_and_models() {
        let gib = 1024 * MIB;
        let base = ContextMemory {
            usable: 96 * gib,
            model: 20 * gib,
            others: 0,
        };
        let limit = 1_048_576;
        let roomy = working_context(base, limit);
        assert!(roomy > 16384 && roomy < limit);
        assert_eq!(roomy % 1024, 0);
        let shared = working_context(
            ContextMemory {
                others: 30 * gib,
                ..base
            },
            limit,
        );
        assert!(shared < roomy);
        let larger = working_context(
            ContextMemory {
                model: 40 * gib,
                ..base
            },
            limit,
        );
        assert!(larger < roomy);
        let smaller = working_context(
            ContextMemory {
                usable: 32 * gib,
                ..base
            },
            limit,
        );
        assert!(smaller < roomy);
        assert_eq!(working_context(base, 4096), 4096);
        let full = ContextMemory {
            others: 200 * gib,
            ..base
        };
        assert_eq!(working_context(full, limit), 1024);
        assert_eq!(working_context(full, 512), 512);
        assert_eq!(token_bytes(0), 32 * KIB);
        assert_eq!(token_bytes(gib), 64 * KIB);
    }

    #[test]
    fn installed_model_reports_its_context_limit() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        enable(&paths).unwrap();
        let missing = model_context_limit(&paths, SMOKE_MODEL_ID);
        assert!(missing.is_err());
        let mock = model_context_limit(&paths, MOCK_CHAT_MODEL_ID).unwrap();
        assert_eq!(mock.context_limit, None);
        assert_eq!(mock.recommended_context, None);
    }
}
