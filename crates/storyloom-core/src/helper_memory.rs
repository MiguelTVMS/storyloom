use serde_json::Value;

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::helper::{HELPER_BANK_ID, HELPER_PERSONA_ID};
use crate::memory::Memory;
use crate::models::{list_installed_models, model_present};
use crate::paths::AppPaths;
use crate::profiles::new_id;
use crate::store::{self, now_ms};

const MAX_MEMORIES: usize = 60;
const PROMPT_MEMORIES: usize = 20;
const MAX_CHARS: usize = 240;

pub fn list(paths: &AppPaths) -> Result<Vec<Memory>> {
    Ok(store::list_memories(paths, None, Some(HELPER_PERSONA_ID))?
        .into_iter()
        .filter(|memory| memory.bank_id.as_deref() == Some(HELPER_BANK_ID))
        .collect())
}

fn clean(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let flat = flat.replace('|', "/");
    if flat.chars().count() <= MAX_CHARS {
        return flat;
    }
    let mut cut: String = flat.chars().take(MAX_CHARS - 1).collect();
    cut.push('…');
    cut
}

fn new_memory(text: String, user_edited: bool) -> Memory {
    Memory {
        id: new_id("memory"),
        chat_id: None,
        persona_id: Some(HELPER_PERSONA_ID.into()),
        scope: "persona".into(),
        kind: "fact".into(),
        text,
        pinned: false,
        user_edited,
        origin: if user_edited { "user" } else { "model" }.into(),
        superseded_by: None,
        stale: false,
        created_at: now_ms(),
        source_message_ids: Vec::new(),
        bank_id: Some(HELPER_BANK_ID.into()),
        tense: "current".into(),
        edited_by: None,
    }
}

/// Keeps one line for each subject, so a later outcome replaces the earlier one.
pub fn remember(paths: &AppPaths, subject: &str, outcome: &str) -> Result<()> {
    let prefix = format!("{}: ", clean(subject));
    let text = clean(&format!("{prefix}{outcome}"));
    let mut memories = list(paths)?;
    if let Some(index) = memories
        .iter()
        .position(|memory| memory.text.starts_with(&prefix) && !memory.user_edited)
    {
        let memory = memories.remove(index);
        if memory.text == text {
            return Ok(());
        }
        store::delete_memory(paths, &memory.id)?;
    }
    store::insert_memory(paths, &new_memory(text, false))?;
    let mut extra = (memories.len() + 1).saturating_sub(MAX_MEMORIES);
    for memory in memories {
        if extra == 0 {
            break;
        }
        if !memory.user_edited && !memory.pinned {
            store::delete_memory(paths, &memory.id)?;
            extra -= 1;
        }
    }
    Ok(())
}

pub fn save(paths: &AppPaths, id: Option<&str>, text: &str) -> Result<Memory> {
    let text = clean(text);
    if text.is_empty() {
        return Err(Error::msg("memory text is empty"));
    }
    if let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) {
        let mut memory = owned(paths, id)?;
        memory.text = text;
        memory.user_edited = true;
        memory.origin = "user".into();
        store::update_memory(paths, &memory)?;
        return Ok(memory);
    }
    let memory = new_memory(text, true);
    store::insert_memory(paths, &memory)?;
    Ok(memory)
}

pub fn delete(paths: &AppPaths, id: &str) -> Result<()> {
    owned(paths, id)?;
    store::delete_memory(paths, id)
}

pub fn clear(paths: &AppPaths) -> Result<()> {
    for memory in list(paths)? {
        store::delete_memory(paths, &memory.id)?;
    }
    Ok(())
}

fn owned(paths: &AppPaths, id: &str) -> Result<Memory> {
    list(paths)?
        .into_iter()
        .find(|memory| memory.id == id)
        .ok_or_else(|| Error::msg(format!("helper memory {id} was not found")))
}

pub fn prompt_block(paths: &AppPaths) -> Result<String> {
    let memories = list(paths)?;
    if memories.is_empty() {
        return Ok(String::new());
    }
    let mut block = String::from("What you remember from earlier outcomes:\n");
    let start = memories.len().saturating_sub(PROMPT_MEMORIES);
    for memory in &memories[start..] {
        block.push_str(&format!("- {}\n", memory.text));
    }
    Ok(block)
}

pub fn model_failed(paths: &AppPaths, model_id: &str, error: &Error) {
    let text = error.to_string();
    if text == crate::scheduler::PREEMPTED
        || text == crate::scheduler::STOPPED
        || text == crate::image_job::IMAGE_STOPPED
        || crate::safety::is_refusal(error)
    {
        return;
    }
    let _ = remember(
        paths,
        &format!("Model {model_id}"),
        &format!("failed ({text})"),
    );
}

pub fn model_worked(paths: &AppPaths, model_id: &str) {
    let _ = remember(paths, &format!("Model {model_id}"), "worked");
}

/// Records missing model files and image parts, and clears them once they are present.
pub fn observe_models(paths: &AppPaths) -> Result<()> {
    let known = list(paths)?;
    let was_missing = |subject: &str| {
        let prefix = format!("{}: missing", clean(subject));
        known.iter().any(|memory| memory.text.starts_with(&prefix))
    };
    for model in list_installed_models(paths)? {
        let subject = format!("Model parts {}", model.id);
        let missing = if !model_present(&model) {
            vec!["model file".to_string()]
        } else if model.format == ModelFormat::Image && !crate::mock::is_mock_model(&model.id) {
            crate::image_layout::inspect_image_model(paths, &model)
                .map(|layout| layout.missing)
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if !missing.is_empty() {
            remember(paths, &subject, &format!("missing {}", missing.join(", ")))?;
        } else if was_missing(&subject) {
            remember(paths, &subject, "complete")?;
        }
    }
    Ok(())
}

fn field<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

fn target(arguments: &Value) -> String {
    let mut parts = Vec::new();
    for key in [
        "name",
        "kind",
        "type",
        "model_id",
        "setup_id",
        "profile_id",
        "role",
        "repo",
        "file",
        "id",
        "path",
        "url",
    ] {
        if let Some(value) = field(arguments, key) {
            let value = if key == "url" {
                value.split(['?', '#']).next().unwrap_or(value)
            } else {
                value
            };
            if !parts.contains(&value) {
                parts.push(value);
            }
        }
    }
    if parts.is_empty() {
        if let Some(object) = arguments.as_object() {
            return object.keys().cloned().collect::<Vec<_>>().join(", ");
        }
    }
    parts.join(" ")
}

fn worth_keeping(tool: &str) -> bool {
    !(tool.starts_with("list_")
        || tool.starts_with("get_")
        || tool.starts_with("search_")
        || tool.starts_with("recommend_")
        || matches!(
            tool,
            "status"
                | "read_help"
                | "web_search"
                | "fetch_page"
                | "hub_model"
                | "model_parts"
                | "model_context_limit"
                | "download_status"
                | "memory_embedding_plan"
                | "embedding_change_warning"
                | "resolved_conversation"
                | "speech_plan"
                | "remember"
                | "stop_generation"
        ))
}

/// Stores the outcome of one helper tool call. Argument values of settings are not stored.
pub fn record_tool(paths: &AppPaths, tool: &str, arguments: &Value, result: &Result<String>) {
    let subject = if tool == "save_settings" {
        let keys = arguments
            .as_object()
            .map(|object| object.keys().cloned().collect::<Vec<_>>().join(", "))
            .unwrap_or_default();
        format!("{tool} {keys}")
    } else {
        format!("{tool} {}", target(arguments))
    };
    let outcome = match result {
        Ok(_) if worth_keeping(tool) => "worked".to_string(),
        Ok(_) => return,
        Err(error) => format!("failed ({error})"),
    };
    let _ = remember(paths, subject.trim(), &outcome);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{save_installed, InstalledModel};
    use serde_json::json;
    use tempfile::tempdir;

    #[test]
    fn keeps_one_outcome_per_subject_and_caps_the_list() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        assert_eq!(prompt_block(&paths).unwrap(), "");
        model_failed(&paths, "m1", &Error::msg("out of memory"));
        model_failed(&paths, "m2", &Error::msg(crate::scheduler::PREEMPTED));
        assert_eq!(list(&paths).unwrap().len(), 1);
        model_worked(&paths, "m1");
        model_worked(&paths, "m1");
        let memories = list(&paths).unwrap();
        assert_eq!(memories.len(), 1);
        assert_eq!(memories[0].text, "Model m1: worked");
        assert!(prompt_block(&paths).unwrap().contains("Model m1: worked"));
        for index in 0..MAX_MEMORIES + 2 {
            remember(&paths, &format!("s{index}"), "worked").unwrap();
        }
        assert_eq!(list(&paths).unwrap().len(), MAX_MEMORIES);
        clear(&paths).unwrap();
        assert!(list(&paths).unwrap().is_empty());
    }

    #[test]
    fn edits_and_deletes_only_helper_memories() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let saved = save(&paths, None, "Likes Qwen").unwrap();
        let edited = save(&paths, Some(&saved.id), &"x".repeat(400)).unwrap();
        assert_eq!(edited.text.chars().count(), MAX_CHARS);
        assert!(save(&paths, None, "  ").is_err());
        assert!(delete(&paths, "missing").is_err());
        delete(&paths, &saved.id).unwrap();
        assert!(list(&paths).unwrap().is_empty());
    }

    #[test]
    fn records_tool_outcomes_without_secret_values() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        record_tool(&paths, "status", &json!({}), &Ok("ok".into()));
        assert!(list(&paths).unwrap().is_empty());
        record_tool(
            &paths,
            "save_settings",
            &json!({"brave_api_key": "secret"}),
            &Ok("ok".into()),
        );
        record_tool(
            &paths,
            "download_model",
            &json!({"id": "abc"}),
            &Err(Error::msg("offline")),
        );
        record_tool(
            &paths,
            "save_response_settings",
            &json!({"selected_length": "long"}),
            &Ok("ok".into()),
        );
        record_tool(&paths, "enable_mocks", &json!("x"), &Ok("ok".into()));
        let text = prompt_block(&paths).unwrap();
        assert!(text.contains("save_settings brave_api_key: worked"));
        assert!(!text.contains("secret"));
        assert!(text.contains("download_model abc: failed (offline)"));
        assert!(text.contains("selected_length"));
        assert!(text.contains("enable_mocks: worked"));
    }

    #[test]
    fn tracks_missing_model_parts() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let file = paths.model_path("gone.gguf");
        save_installed(
            &paths,
            &[InstalledModel {
                id: "gone".into(),
                name: "Gone".into(),
                format: ModelFormat::Gguf,
                path: file.clone(),
                size_bytes: 4,
            }],
        )
        .unwrap();
        observe_models(&paths).unwrap();
        assert!(prompt_block(&paths).unwrap().contains("missing model file"));
        std::fs::write(&file, b"GGUF").unwrap();
        observe_models(&paths).unwrap();
        assert!(prompt_block(&paths)
            .unwrap()
            .contains("Model parts gone: complete"));
        save_installed(
            &paths,
            &[InstalledModel {
                id: "img".into(),
                name: "Img".into(),
                format: ModelFormat::Image,
                path: file,
                size_bytes: 4,
            }],
        )
        .unwrap();
        observe_models(&paths).unwrap();
    }
}
