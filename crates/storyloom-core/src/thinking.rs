//! Per-model thinking switch for models whose chat template can turn thinking on or off.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::catalog::ModelFormat;
use crate::error::Result;
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::settings::Settings;

/// The chat template variable that turns thinking on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThinkingKey {
    EnableThinking,
    Thinking,
    ThinkingMode,
    Reasoning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelThinking {
    pub model_id: String,
    pub supported: bool,
    pub enabled: bool,
}

/// Thinking chosen for one generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThinkingChoice {
    /// Use the choice saved for the model.
    #[default]
    Saved,
    /// A choice for this generation. `key` is empty when the model cannot switch thinking.
    Chosen {
        enabled: bool,
        key: Option<ThinkingKey>,
    },
    /// The prompt is already formatted, so no chat template is applied.
    Raw,
}

type Cache = HashMap<PathBuf, (Option<SystemTime>, Option<ThinkingKey>)>;
static CACHE: Mutex<Option<Cache>> = Mutex::new(None);
static STORE: Mutex<()> = Mutex::new(());

fn has_word(text: &str, word: &str) -> bool {
    let part = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(|ch| part(ch) || ch == '.' || ch == '\'' || ch == '"')
            && !after.is_some_and(part)
    })
}

pub fn template_key(template: &str) -> Option<ThinkingKey> {
    let mut code = String::new();
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let tail = &rest[start..];
        let end = if tail.starts_with("{{") {
            "}}"
        } else if tail.starts_with("{%") {
            "%}"
        } else {
            rest = &tail[1..];
            continue;
        };
        let Some(stop) = tail.find(end) else { break };
        code.push_str(&tail[2..stop]);
        code.push('\n');
        rest = &tail[stop + 2..];
    }
    if has_word(&code, "enable_thinking") {
        Some(ThinkingKey::EnableThinking)
    } else if has_word(&code, "thinking_mode")
        && code.contains("enabled")
        && code.contains("disabled")
    {
        Some(ThinkingKey::ThinkingMode)
    } else if has_word(&code, "thinking") && switch_like(&code, "thinking") {
        Some(ThinkingKey::Thinking)
    } else if [
        "reasoning | default",
        "reasoning|default",
        "reasoning is defined",
        "reasoning is undefined",
    ]
    .iter()
    .any(|form| has_word(&code, form))
    {
        Some(ThinkingKey::Reasoning)
    } else {
        None
    }
}

fn switch_like(code: &str, word: &str) -> bool {
    [
        format!("if {word}"),
        format!("not {word}"),
        format!("{word} is defined"),
        format!("{word} is true"),
        format!("{word} is false"),
        format!("{word} | default"),
        format!("{word}|default"),
        format!("{word} == "),
        format!("and {word}"),
    ]
    .iter()
    .any(|form| has_word(code, form) || (form.ends_with(' ') && code.contains(form.as_str())))
}

fn folder_template(dir: &Path) -> Option<String> {
    let mut found = std::fs::read_to_string(dir.join("chat_template.jinja")).unwrap_or_default();
    for name in [
        "chat_template.json",
        "tokenizer_config.json",
        "processor_config.json",
        "config.json",
    ] {
        let Some(value) = std::fs::read_to_string(dir.join(name))
            .ok()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            continue;
        };
        match &value["chat_template"] {
            Value::String(text) => found.push_str(text),
            Value::Null => {}
            other => found.push_str(&other.to_string().replace("\\\"", "\"").replace("\\n", "\n")),
        }
        found.push('\n');
    }
    (!found.trim().is_empty()).then_some(found)
}

pub fn model_key(model: &InstalledModel) -> Option<ThinkingKey> {
    if !model.format.is_text() || crate::mock::is_mock_model(&model.id) {
        return None;
    }
    let path = if model.format == ModelFormat::Mlx {
        model.path.clone()
    } else {
        crate::generate::text_weights(model).ok()?
    };
    let stamp = std::fs::metadata(&path).ok()?.modified().ok();
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let cache = cache.get_or_insert_with(HashMap::new);
    if let Some((at, key)) = cache.get(&path) {
        if *at == stamp {
            return *key;
        }
    }
    let template = if model.format == ModelFormat::Mlx {
        folder_template(&path)
    } else {
        crate::context_limit::gguf_string(&path, "tokenizer.chat_template")
    };
    let key = template.as_deref().and_then(template_key);
    cache.insert(path, (stamp, key));
    key
}

fn store_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("model-thinking.json")
}

fn load(paths: &AppPaths) -> Result<BTreeSet<String>> {
    match std::fs::read_to_string(store_path(paths)) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(err) => Err(err.into()),
    }
}

pub fn saved(paths: &AppPaths, model_id: &str) -> bool {
    load(paths).is_ok_and(|models| models.contains(model_id))
}

pub fn save(paths: &AppPaths, model_id: &str, enabled: bool) -> Result<()> {
    let _guard = STORE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut models = load(paths)?;
    if enabled {
        models.insert(model_id.into());
    } else {
        models.remove(model_id);
    }
    crate::paths::write_replacing(&store_path(paths), serde_json::to_vec_pretty(&models)?)?;
    Ok(())
}

/// Settles thinking for one local generation.
pub fn resolve(paths: &AppPaths, model: &InstalledModel, settings: &mut Settings) {
    let enabled = match settings.thinking {
        ThinkingChoice::Saved => saved(paths, &model.id),
        ThinkingChoice::Chosen { enabled, .. } => enabled,
        ThinkingChoice::Raw => return,
    };
    settings.thinking = ThinkingChoice::Chosen {
        enabled,
        key: model_key(model),
    };
}

pub fn enabled(settings: &Settings) -> Option<bool> {
    match settings.thinking {
        ThinkingChoice::Chosen {
            enabled,
            key: Some(_),
        } => Some(enabled),
        _ => None,
    }
}

/// Variables to pass to the chat template.
pub fn template_kwargs(settings: &Settings) -> Option<Value> {
    let ThinkingChoice::Chosen {
        enabled,
        key: Some(key),
    } = settings.thinking
    else {
        return None;
    };
    Some(match key {
        ThinkingKey::EnableThinking => json!({ "enable_thinking": enabled }),
        ThinkingKey::Thinking => json!({ "thinking": enabled }),
        ThinkingKey::ThinkingMode => {
            json!({ "thinking_mode": if enabled { "enabled" } else { "disabled" } })
        }
        ThinkingKey::Reasoning => json!({ "reasoning": enabled }),
    })
}

#[cfg(test)]
pub(crate) fn write_gguf(path: &Path, template: &str) {
    let mut bytes = b"GGUF".to_vec();
    bytes.extend_from_slice(&3_u32.to_le_bytes());
    bytes.extend_from_slice(&0_u64.to_le_bytes());
    bytes.extend_from_slice(&1_u64.to_le_bytes());
    let key = "tokenizer.chat_template";
    bytes.extend_from_slice(&(key.len() as u64).to_le_bytes());
    bytes.extend_from_slice(key.as_bytes());
    bytes.extend_from_slice(&8_u32.to_le_bytes());
    bytes.extend_from_slice(&(template.len() as u64).to_le_bytes());
    bytes.extend_from_slice(template.as_bytes());
    std::fs::write(path, bytes).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_thinking_switches_in_templates() {
        assert_eq!(
            template_key("{% if enable_thinking %}x{% endif %}"),
            Some(ThinkingKey::EnableThinking)
        );
        assert_eq!(
            template_key("{%- set t = thinking | default(false) -%}"),
            Some(ThinkingKey::Thinking)
        );
        assert_eq!(
            template_key("{% if thinking_mode == 'enabled' %}a{% elif thinking_mode == 'disabled' %}b{% endif %}"),
            Some(ThinkingKey::ThinkingMode)
        );
        assert_eq!(
            template_key("{% set reasoning = reasoning | default(false) %}"),
            Some(ThinkingKey::Reasoning)
        );
        for plain in [
            "You are thinking. {x} {% if preserve_thinking %}{% endif %}",
            "{{ message.reasoning }}{% if message.thinking %}{% endif %}",
            "{% if reasoning %}<r>{% endif %}",
            "{% if thinking_mode == 'chat' %}{% endif %}",
            "{{ broken",
        ] {
            assert_eq!(template_key(plain), None, "{plain}");
        }
    }

    #[test]
    fn stores_thinking_per_model_off_by_default() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let gguf = dir.path().join("m.gguf");
        write_gguf(&gguf, "{% if enable_thinking %}a{% endif %}");
        let mut model = InstalledModel {
            id: "m".into(),
            name: "m".into(),
            format: ModelFormat::Gguf,
            path: gguf,
            size_bytes: 1,
        };
        let mut settings = Settings::default();
        assert!(template_kwargs(&settings).is_none());
        resolve(&paths, &model, &mut settings);
        assert_eq!(
            template_kwargs(&settings),
            Some(json!({"enable_thinking": false}))
        );
        save(&paths, "m", true).unwrap();
        assert!(saved(&paths, "m") && !saved(&paths, "other"));
        let mut settings = Settings::default();
        resolve(&paths, &model, &mut settings);
        assert_eq!(enabled(&settings), Some(true));
        assert!(!serde_json::to_string(&settings)
            .unwrap()
            .contains("thinking"));
        save(&paths, "m", false).unwrap();
        assert!(!saved(&paths, "m"));

        for (key, expected) in [
            (ThinkingKey::Thinking, json!({"thinking": true})),
            (
                ThinkingKey::ThinkingMode,
                json!({"thinking_mode": "enabled"}),
            ),
            (ThinkingKey::Reasoning, json!({"reasoning": true})),
        ] {
            settings.thinking = ThinkingChoice::Chosen {
                enabled: true,
                key: Some(key),
            };
            assert_eq!(template_kwargs(&settings), Some(expected));
        }
        settings.thinking = ThinkingChoice::Chosen {
            enabled: false,
            key: Some(ThinkingKey::ThinkingMode),
        };
        assert_eq!(
            template_kwargs(&settings),
            Some(json!({"thinking_mode": "disabled"}))
        );

        let mlx = dir.path().join("mlx");
        std::fs::create_dir(&mlx).unwrap();
        model.format = ModelFormat::Mlx;
        model.path = mlx.clone();
        assert_eq!(model_key(&model), None);
        std::fs::write(mlx.join("config.json"), "{}").unwrap();
        std::fs::write(
            mlx.join("tokenizer_config.json"),
            json!({"chat_template": [{"template": "{%- if thinking -%}\nx{%- endif -%}"}]})
                .to_string(),
        )
        .unwrap();
        assert_eq!(
            folder_template(&mlx).as_deref().and_then(template_key),
            Some(ThinkingKey::Thinking)
        );
        std::fs::write(
            mlx.join("chat_template.json"),
            json!({"chat_template": "{{ enable_thinking }}"}).to_string(),
        )
        .unwrap();
        assert_eq!(
            folder_template(&mlx).as_deref().and_then(template_key),
            Some(ThinkingKey::EnableThinking)
        );
        model.format = ModelFormat::Image;
        assert_eq!(model_key(&model), None);
    }
}
