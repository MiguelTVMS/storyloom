use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::profiles::{copy_name, new_id};
use crate::settings::{app_locale, Settings};

fn default_setup_top_k() -> u32 {
    40
}

pub fn default_compression_prompt() -> String {
    "Summarize this stretch of the story. Focus on character status: who is present, where they are, what changed for the character, and what is still open. Keep names and concrete details.".into()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelSetup {
    pub id: String,
    pub name: String,
    pub model_id: String,
    pub temperature: f32,
    pub top_p: f32,
    #[serde(default = "default_setup_top_k")]
    pub top_k: u32,
    pub max_tokens: u32,
    pub context_length: u32,
    #[serde(default)]
    pub summarization: bool,
    #[serde(default)]
    pub memory_extraction: bool,
    #[serde(default)]
    pub embedding_search: bool,
    #[serde(default)]
    pub history_fallback: bool,
    #[serde(default = "default_compression_prompt")]
    pub compression_prompt: String,
    #[serde(default)]
    pub memory_model_id: Option<String>,
    #[serde(default)]
    pub embedding_model_id: Option<String>,
    #[serde(default)]
    pub write_history_finds: bool,
    #[serde(default)]
    pub gpu_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ModelSetupDraft {
    pub id: Option<String>,
    pub name: String,
    pub model_id: String,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub top_k: Option<u32>,
    pub max_tokens: Option<u32>,
    pub context_length: Option<u32>,
    pub summarization: Option<bool>,
    pub memory_extraction: Option<bool>,
    pub embedding_search: Option<bool>,
    pub history_fallback: Option<bool>,
    pub compression_prompt: Option<String>,
    pub memory_model_id: Option<String>,
    pub embedding_model_id: Option<String>,
    pub write_history_finds: Option<bool>,
    pub gpu_id: Option<String>,
}

pub fn list_setups(paths: &AppPaths) -> Result<Vec<ModelSetup>> {
    load(paths)
}

pub fn setup_by_id(paths: &AppPaths, id: &str) -> Result<ModelSetup> {
    load(paths)?
        .into_iter()
        .find(|setup| setup.id == id)
        .ok_or_else(|| Error::msg(format!("model setup {id} is not saved")))
}

pub fn save_setup(paths: &AppPaths, draft: ModelSetupDraft) -> Result<ModelSetup> {
    let name = draft.name.trim();
    let model_id = draft.model_id.trim();
    if name.is_empty() {
        return Err(Error::msg("model setup name is empty"));
    }
    if model_id.is_empty() {
        return Err(Error::msg("model setup needs a model"));
    }
    let defaults = Settings::default();
    let existing = draft
        .id
        .as_deref()
        .and_then(|id| load(paths).ok()?.into_iter().find(|setup| setup.id == id));
    let setup = ModelSetup {
        id: draft
            .id
            .filter(|id| !id.trim().is_empty())
            .unwrap_or_else(|| new_id("setup")),
        name: name.to_string(),
        model_id: model_id.to_string(),
        temperature: draft
            .temperature
            .or(existing.as_ref().map(|setup| setup.temperature))
            .unwrap_or(defaults.temperature),
        top_p: draft
            .top_p
            .or(existing.as_ref().map(|setup| setup.top_p))
            .unwrap_or(defaults.top_p),
        top_k: draft
            .top_k
            .or(existing.as_ref().map(|setup| setup.top_k))
            .unwrap_or(defaults.top_k),
        max_tokens: draft
            .max_tokens
            .or(existing.as_ref().map(|setup| setup.max_tokens))
            .unwrap_or(defaults.max_tokens),
        context_length: draft
            .context_length
            .or(existing.as_ref().map(|setup| setup.context_length))
            .unwrap_or(defaults.context_length),
        summarization: draft
            .summarization
            .or(existing.as_ref().map(|setup| setup.summarization))
            .unwrap_or(false),
        memory_extraction: draft
            .memory_extraction
            .or(existing.as_ref().map(|setup| setup.memory_extraction))
            .unwrap_or(false),
        embedding_search: draft
            .embedding_search
            .or(existing.as_ref().map(|setup| setup.embedding_search))
            .unwrap_or(false),
        history_fallback: draft
            .history_fallback
            .or(existing.as_ref().map(|setup| setup.history_fallback))
            .unwrap_or(false),
        compression_prompt: {
            let prompt = draft
                .compression_prompt
                .map(|value| value.trim().to_string())
                .or_else(|| {
                    existing
                        .as_ref()
                        .map(|setup| setup.compression_prompt.clone())
                })
                .unwrap_or_else(default_compression_prompt);
            if prompt.trim().is_empty() {
                return Err(Error::msg("compression prompt cannot be blank"));
            }
            prompt
        },
        memory_model_id: draft
            .memory_model_id
            .filter(|id| !id.trim().is_empty())
            .or(existing
                .as_ref()
                .and_then(|setup| setup.memory_model_id.clone())),
        embedding_model_id: draft
            .embedding_model_id
            .filter(|id| !id.trim().is_empty())
            .or(existing
                .as_ref()
                .and_then(|setup| setup.embedding_model_id.clone())),
        write_history_finds: draft
            .write_history_finds
            .or(existing.as_ref().map(|setup| setup.write_history_finds))
            .unwrap_or(false),
        gpu_id: draft
            .gpu_id
            .map(|value| value.trim().to_string())
            .or_else(|| existing.as_ref().map(|setup| setup.gpu_id.clone()))
            .unwrap_or_default(),
    };
    let mut setups = load(paths)?;
    if let Some(index) = setups.iter().position(|item| item.id == setup.id) {
        setups[index] = setup.clone();
    } else {
        setups.push(setup.clone());
    }
    store(paths, &setups)?;
    Ok(setup)
}

pub fn copy_setup(paths: &AppPaths, id: &str) -> Result<ModelSetup> {
    let source = setup_by_id(paths, id)?;
    save_setup(
        paths,
        ModelSetupDraft {
            name: copy_name(&source.name, app_locale(paths)),
            model_id: source.model_id,
            temperature: Some(source.temperature),
            top_p: Some(source.top_p),
            top_k: Some(source.top_k),
            max_tokens: Some(source.max_tokens),
            context_length: Some(source.context_length),
            summarization: Some(source.summarization),
            memory_extraction: Some(source.memory_extraction),
            embedding_search: Some(source.embedding_search),
            history_fallback: Some(source.history_fallback),
            compression_prompt: Some(source.compression_prompt),
            memory_model_id: source.memory_model_id,
            embedding_model_id: source.embedding_model_id,
            write_history_finds: Some(source.write_history_finds),
            gpu_id: Some(source.gpu_id),
            ..ModelSetupDraft::default()
        },
    )
}

pub fn delete_setup(paths: &AppPaths, id: &str) -> Result<()> {
    let mut setups = load(paths)?;
    let before = setups.len();
    setups.retain(|setup| setup.id != id);
    if setups.len() == before {
        return Err(Error::msg(format!("model setup {id} is not saved")));
    }
    store(paths, &setups)?;
    let mut profiles = crate::profiles::list_profiles(paths)?;
    let mut changed = false;
    for profile in &mut profiles {
        if profile.model_setup_id.as_deref() == Some(id) {
            profile.model_setup_id = None;
            changed = true;
        }
    }
    if changed {
        crate::profiles::replace_profiles(paths, &profiles)?;
    }
    Ok(())
}

pub fn settings_for_setup(base: &Settings, setup: &ModelSetup) -> Settings {
    let mut settings = base.clone();
    settings.temperature = setup.temperature;
    settings.top_p = setup.top_p;
    settings.top_k = setup.top_k;
    settings.max_tokens = setup.max_tokens;
    settings.context_length = setup.context_length;
    settings.gpu_id = setup.gpu_id.clone();
    settings
}

fn load(paths: &AppPaths) -> Result<Vec<ModelSetup>> {
    let path = paths.setups_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str(&std::fs::read_to_string(path)?)?)
}

fn store(paths: &AppPaths, setups: &[ModelSetup]) -> Result<()> {
    paths.ensure_layout()?;
    std::fs::write(paths.setups_path(), serde_json::to_string_pretty(setups)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{save_profile, ProfileDraft, ProfileKind};
    use tempfile::tempdir;

    #[test]
    fn saves_reusable_model_setups() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let setup = save_setup(
            &paths,
            ModelSetupDraft {
                name: "Local smoke".into(),
                model_id: "smollm2-135m-instruct-q4".into(),
                temperature: Some(0.2),
                top_p: Some(0.8),
                top_k: Some(20),
                max_tokens: Some(32),
                context_length: Some(1024),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        assert!(!setup.summarization);
        assert!(!setup.memory_extraction);
        assert!(!setup.embedding_search);
        assert!(!setup.history_fallback);
        assert!(setup.compression_prompt.contains("character status"));
        assert_eq!(list_setups(&paths).unwrap().len(), 1);
        let again = save_setup(
            &paths,
            ModelSetupDraft {
                id: Some(setup.id.clone()),
                name: "Local smoke".into(),
                model_id: "smollm2-135m-instruct-q4".into(),
                temperature: Some(0.4),
                summarization: Some(true),
                compression_prompt: Some("Keep the harbor details.".into()),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        assert_eq!(again.id, setup.id);
        assert_eq!(setup_by_id(&paths, &setup.id).unwrap().temperature, 0.4);
        assert!(again.summarization);
        let settings = settings_for_setup(&Settings::default(), &again);
        assert_eq!(settings.temperature, 0.4);
        assert_eq!(settings.top_p, 0.8);
        assert_eq!(settings.top_k, 20);
        assert!(settings.gpu_id.is_empty());
        let with_gpu = save_setup(
            &paths,
            ModelSetupDraft {
                id: Some(setup.id.clone()),
                name: "Local smoke".into(),
                model_id: "smollm2-135m-instruct-q4".into(),
                gpu_id: Some("1".into()),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        assert_eq!(with_gpu.gpu_id, "1");
        assert_eq!(
            settings_for_setup(&Settings::default(), &with_gpu).gpu_id,
            "1"
        );
        assert_eq!(settings.device, Settings::default().device);
        assert!(setup_by_id(&paths, "missing").is_err());
        assert!(save_setup(
            &paths,
            ModelSetupDraft {
                name: " ".into(),
                model_id: "m".into(),
                ..ModelSetupDraft::default()
            }
        )
        .is_err());
        assert!(save_setup(
            &paths,
            ModelSetupDraft {
                name: "Named".into(),
                model_id: " ".into(),
                ..ModelSetupDraft::default()
            }
        )
        .is_err());
        let auto = save_setup(
            &paths,
            ModelSetupDraft {
                name: "Auto".into(),
                model_id: "m".into(),
                max_tokens: Some(0),
                context_length: Some(0),
                ..ModelSetupDraft::default()
            },
        )
        .unwrap();
        assert_eq!(auto.max_tokens, 0);
        assert_eq!(auto.context_length, 0);
        let copied = copy_setup(&paths, &setup.id).unwrap();
        assert_ne!(copied.id, setup.id);
        assert_eq!(copied.model_id, setup.model_id);
        assert_eq!(copied.name, copy_name(&setup.name, app_locale(&paths)));
        let ai = save_profile(
            &paths,
            ProfileDraft {
                kind: Some(ProfileKind::Ai),
                name: "Mara".into(),
                model_setup_id: Some(copied.id.clone()),
                ..ProfileDraft::default()
            },
        )
        .unwrap();
        delete_setup(&paths, &copied.id).unwrap();
        assert!(setup_by_id(&paths, &copied.id).is_err());
        assert!(crate::profiles::profile_by_id(&paths, &ai.id)
            .unwrap()
            .model_setup_id
            .is_none());
        assert!(delete_setup(&paths, "missing").is_err());
        assert!(copy_setup(&paths, "missing").is_err());
        std::fs::write(
            paths.setups_path(),
            r#"[{"id":"old","name":"Old","model_id":"m","temperature":0.5,"top_p":0.9,"max_tokens":16,"context_length":512}]"#,
        )
        .unwrap();
        let old = setup_by_id(&paths, "old").unwrap();
        assert!(!old.summarization);
        assert!(old.compression_prompt.contains("character status"));
        assert_eq!(old.top_k, 40);
        assert!(save_setup(
            &paths,
            ModelSetupDraft {
                name: "Blank".into(),
                model_id: "m".into(),
                compression_prompt: Some("   ".into()),
                ..ModelSetupDraft::default()
            }
        )
        .is_err());
    }
}
