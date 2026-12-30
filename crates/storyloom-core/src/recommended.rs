//! The one recommended embedding model and content guard model, and the settings they use.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::ModelFormat;
use crate::embed_runtime::activate_embedding_model;
use crate::error::{Error, Result};
use crate::models::{load_installed, model_present, InstalledModel};
use crate::paths::AppPaths;
use crate::settings::Settings;

const CATALOG: &str = include_str!("recommended.json");

/// Names searched when Model Search opens the Content guard category without a query.
pub const GUARD_FAMILIES: [&str; 5] = [
    "llama-guard",
    "qwen3guard",
    "granite-guardian",
    "safeguard",
    "shieldgemma",
];

const GUARD_NAMES: [&str; 12] = [
    "llamaguard",
    "qwen3guard",
    "qwenguard",
    "shieldgemma",
    "graniteguardian",
    "safeguard",
    "safetyguard",
    "guardreasoner",
    "wildguard",
    "polyguard",
    "contentsafety",
    "contentmoderation",
];

const OTHER_GUARDS: [&str; 7] = [
    "prompt",
    "scam",
    "fraud",
    "code",
    "injection",
    "tool",
    "jailbreak",
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Recommendation {
    pub kind: String,
    pub name: String,
    pub repo: String,
    pub file: Option<String>,
    pub format: ModelFormat,
    pub model_id: String,
    pub size_bytes: u64,
    pub license: String,
    pub license_url: Option<String>,
    pub terms_required: bool,
    pub settings: Map<String, Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Installed {
    pub model: InstalledModel,
    pub settings: Settings,
    pub applied: Map<String, Value>,
}

pub fn recommendations() -> Vec<Recommendation> {
    serde_json::from_str(CATALOG).expect("the recommended model catalog is valid")
}

pub fn recommendation(kind: &str) -> Result<Recommendation> {
    recommendations()
        .into_iter()
        .find(|item| item.kind == kind.trim())
        .ok_or_else(|| Error::msg(format!("no recommended model for {}", kind.trim())))
}

/// Whether a model name belongs to a content safety classifier.
pub fn looks_like_guard(text: &str) -> bool {
    // The publisher of a Hugging Face repository says nothing about the model.
    let lower = text
        .to_lowercase()
        .split_whitespace()
        .map(|part| part.rsplit('/').next().unwrap_or(part))
        .collect::<Vec<_>>()
        .join(" ");
    let words: Vec<&str> = lower
        .split(|ch: char| !ch.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    let compact = words.concat();
    if GUARD_NAMES.iter().any(|name| compact.contains(name)) {
        return true;
    }
    words.iter().enumerate().any(|(index, word)| {
        *word == "guard" && !(index > 0 && OTHER_GUARDS.contains(&words[index - 1]))
    })
}

pub fn is_guard_model(model: &InstalledModel) -> bool {
    matches!(model.format, ModelFormat::Gguf | ModelFormat::Mlx)
        && looks_like_guard(&format!("{} {}", model.id, model.name))
}

/// Chooses the recommended model and stores the settings it runs best with.
pub fn apply(settings: &Settings, item: &Recommendation) -> Result<(Settings, Map<String, Value>)> {
    let mut applied = item.settings.clone();
    applied.insert(
        format!("{}_model_id", item.kind),
        Value::from(item.model_id.clone()),
    );
    let mut merged = serde_json::to_value(settings)?;
    for (key, value) in &applied {
        merged[key] = value.clone();
    }
    let next: Settings = serde_json::from_value(merged)?;
    next.validate()?;
    Ok((next, applied))
}

/// Downloads the recommended model when it is missing, then applies its settings.
pub fn install(
    paths: &AppPaths,
    kind: &str,
    download: impl FnOnce(&str, Option<&str>) -> Result<InstalledModel>,
) -> Result<Installed> {
    let item = recommendation(kind)?;
    let present = load_installed(paths)?
        .into_iter()
        .find(|model| model.id == item.model_id && model_present(model));
    let model = match present {
        Some(model) => model,
        None => download(&item.repo, item.file.as_deref())?,
    };
    if item.kind == "embedding" {
        activate_embedding_model(paths, &model)?;
    }
    let (mut settings, applied) = apply(&Settings::load(paths)?, &item)?;
    if item.kind == "embedding"
        && crate::setups::setup_by_id(paths, &settings.embedding_setup_id)
            .is_ok_and(|setup| setup.model_id != model.id)
    {
        settings.embedding_setup_id.clear();
    }
    settings.save(paths)?;
    Ok(Installed {
        model,
        settings,
        applied,
    })
}

pub fn validate(settings: &Settings) -> Result<()> {
    if settings.embedding_query_prefix.chars().count() > 200
        || settings.embedding_passage_prefix.chars().count() > 200
    {
        return Err(Error::msg(
            "an embedding prefix is longer than 200 characters",
        ));
    }
    if !(16..=8192).contains(&settings.embedding_max_length) {
        return Err(Error::msg("embedding max length must be from 16 to 8192"));
    }
    if !matches!(settings.embedding_pooling.as_str(), "mean" | "cls" | "last") {
        return Err(Error::msg(format!(
            "unknown embedding pooling: {}",
            settings.embedding_pooling
        )));
    }
    if !(0.0..=2.0).contains(&settings.guard_temperature) {
        return Err(Error::msg("guard temperature must be from 0 to 2"));
    }
    if !(1..=1024).contains(&settings.guard_max_tokens) {
        return Err(Error::msg("guard max tokens must be from 1 to 1024"));
    }
    if !(1024..=32768).contains(&settings.guard_context_length) {
        return Err(Error::msg(
            "guard context length must be from 1024 to 32768",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_catalog_matches_the_default_settings() {
        let items = recommendations();
        assert_eq!(items.len(), 2);
        let defaults = serde_json::to_value(Settings::default()).unwrap();
        for item in &items {
            for (key, value) in &item.settings {
                let same = match value.as_f64() {
                    Some(number) => defaults[key].as_f64() == Some(number),
                    None => &defaults[key] == value,
                };
                assert!(same, "{key}");
            }
        }
        let embedding = recommendation("embedding").unwrap();
        assert_eq!(embedding.repo, crate::embed_runtime::DEFAULT_EMBED_REPO);
        assert_eq!(embedding.model_id, format!("hf:embed:{}", embedding.repo));
        assert!(!embedding.terms_required);
        let guard = recommendation(" guard ").unwrap();
        let file = guard.file.clone().unwrap();
        assert_eq!(guard.model_id, format!("hf:gguf:{}:{file}", guard.repo));
        assert!(guard.terms_required && guard.license_url.is_some());
        assert!(looks_like_guard(&guard.repo));
        assert!(recommendation("audio").is_err());
    }

    #[test]
    fn applies_the_recommended_values() {
        let mut settings = Settings::default();
        settings.embedding_max_length = 128;
        settings.guard_temperature = 1.0;
        let embedding = recommendation("embedding").unwrap();
        let (next, applied) = apply(&settings, &embedding).unwrap();
        assert_eq!(next.embedding_model_id, embedding.model_id);
        assert_eq!(next.embedding_max_length, 512);
        assert_eq!(next.guard_temperature, 1.0);
        assert!(applied.contains_key("embedding_model_id"));
        let (next, _) = apply(&next, &recommendation("guard").unwrap()).unwrap();
        assert_eq!(next.guard_temperature, 0.0);
        assert_eq!(
            next.guard_model_id,
            recommendation("guard").unwrap().model_id
        );
    }

    #[test]
    fn installs_once_and_then_reapplies_settings() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let failed = install(&paths, "guard", |_, _| Err(Error::msg("offline")));
        assert!(failed.is_err());
        assert!(Settings::load(&paths).unwrap().guard_model_id.is_empty());
        for kind in ["embedding", "guard"] {
            let item = recommendation(kind).unwrap();
            let path = paths.model_path(kind);
            std::fs::write(&path, b"model").unwrap();
            let model = InstalledModel {
                id: item.model_id.clone(),
                name: item.name.clone(),
                format: item.format,
                path,
                size_bytes: 5,
            };
            let mut custom = Settings::load(&paths).unwrap();
            custom.embedding_pooling = "cls".into();
            custom.guard_max_tokens = 64;
            custom.save(&paths).unwrap();
            let done = install(&paths, kind, |repo, file| {
                assert_eq!(repo, item.repo);
                assert_eq!(file, item.file.as_deref());
                crate::models::save_installed(&paths, std::slice::from_ref(&model))?;
                Ok(model.clone())
            })
            .unwrap();
            assert_eq!(done.model.id, item.model_id);
            let saved = serde_json::to_value(Settings::load(&paths).unwrap()).unwrap();
            for (key, value) in &done.applied {
                assert_eq!(&saved[key], value, "{key}");
            }
            let again = install(&paths, kind, |_, _| panic!("already installed")).unwrap();
            assert_eq!(again.applied, done.applied);
        }
        let wanted = recommendation("embedding").unwrap().model_id;
        assert_eq!(
            crate::store::embedding_model(&paths).unwrap().as_deref(),
            Some(wanted.as_str())
        );
    }

    #[test]
    fn recognizes_guard_models() {
        for name in [
            "mradermacher/Qwen3Guard-Gen-4B-GGUF",
            "legraphista/shieldgemma-2b-IMat-GGUF",
            "ibm-granite/granite-guardian-4.1-8b-GGUF",
            "unsloth/gpt-oss-safeguard-20b-GGUF",
            "Rumiii/Qwen3.5-9B-Guard-GGUF",
            "local:LlamaGuard-3.gguf",
            "guard-model",
        ] {
            assert!(looks_like_guard(name), "{name}");
        }
        for name in [
            "bartowski/Qwen2.5-7B-Instruct-GGUF",
            "mradermacher/gpt-oss-20b-Guardpoint-i1-GGUF",
            "flowxai/scam-guard-qwen06b",
            "meta-llama/Prompt-Guard-86M",
            "Null-Guard/LFM2.5-350M-Uncensored-GGUF",
        ] {
            assert!(!looks_like_guard(name), "{name}");
        }
        let mut model = InstalledModel {
            id: "hf:gguf:x/Llama-Guard-3-8B-GGUF:a.gguf".into(),
            name: "x".into(),
            format: ModelFormat::Gguf,
            path: "a.gguf".into(),
            size_bytes: 1,
        };
        assert!(is_guard_model(&model));
        model.format = ModelFormat::Image;
        assert!(!is_guard_model(&model));
    }

    #[test]
    fn rejects_settings_out_of_range() {
        let changes: [fn(&mut Settings); 7] = [
            |s| s.embedding_query_prefix = "x".repeat(201),
            |s| s.embedding_passage_prefix = "x".repeat(201),
            |s| s.embedding_max_length = 8,
            |s| s.embedding_pooling = "max".into(),
            |s| s.guard_temperature = 3.0,
            |s| s.guard_max_tokens = 0,
            |s| s.guard_context_length = 100,
        ];
        for change in changes {
            let mut settings = Settings::default();
            change(&mut settings);
            assert!(settings.validate().is_err());
        }
    }
}
