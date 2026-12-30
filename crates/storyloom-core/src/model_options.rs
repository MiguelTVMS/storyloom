//! The models the app offers for each model type and language.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::catalog::{model_catalog, ModelFormat, ModelSpec};
use crate::conversation_picks::{self, ConversationPicks, Machine};
use crate::error::{Error, Result};
use crate::models::{load_installed, model_present};
use crate::paths::AppPaths;
use crate::safety::SafetyCheckers;
use crate::settings::Settings;

const CATALOG: &str = include_str!("model_options.json");

/// Whether users may search Hugging Face and add models from outside the app's lists.
pub const MODEL_SEARCH: bool = true;

pub const SEARCH_CLOSED: &str = "Model Search is turned off. Choose one of the app's model options";

pub const TYPES: [&str; 6] = [
    "conversation",
    "image_recognition",
    "image_generation",
    "audio",
    "embedding",
    "guard",
];

pub const TIERS: [&str; 3] = ["recommended", "small", "extra_small"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionModel {
    pub id: String,
    pub name: String,
    pub format: ModelFormat,
    pub repo: String,
    pub revision: String,
    pub files: Vec<String>,
    pub size_bytes: u64,
    pub license: String,
    pub license_url: Option<String>,
    pub terms_required: bool,
    pub reason: String,
    #[serde(default)]
    pub catalog: bool,
    #[serde(default)]
    pub filename: Option<String>,
    #[serde(default)]
    pub settings: Map<String, Value>,
    /// Bytes that llama.cpp leaves on disk instead of holding in memory.
    #[serde(default)]
    pub disk_bytes: u64,
}

#[derive(Debug, Deserialize)]
struct Catalog {
    models: Vec<OptionModel>,
    languages: BTreeMap<String, BTreeMap<String, Vec<String>>>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModelOption {
    #[serde(rename = "type")]
    pub kind: String,
    pub tier: String,
    pub language: String,
    pub model_id: String,
    pub name: String,
    pub format: ModelFormat,
    pub repo: String,
    pub size_bytes: u64,
    pub license: String,
    pub license_url: Option<String>,
    pub terms_required: bool,
    pub reason: String,
    pub settings: Map<String, Value>,
    pub installed: bool,
    /// The memory a conversation pick needs while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_bytes: Option<u64>,
    /// The computer a conversation pick was sized for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine: Option<Machine>,
}

fn catalog() -> &'static Catalog {
    static PARSED: OnceLock<Catalog> = OnceLock::new();
    PARSED
        .get_or_init(|| serde_json::from_str(CATALOG).expect("the model options catalog is valid"))
}

#[cfg(test)]
thread_local! {
    static SEARCH_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(MODEL_SEARCH) };
}

/// Lets a test exercise the Model Search code.
#[cfg(test)]
pub(crate) fn open_search_for_test() {
    SEARCH_IN_TEST.with(|open| open.set(true));
}

/// Lets a test exercise the checks that apply while Model Search is off.
#[cfg(test)]
pub(crate) fn close_search_for_test() {
    SEARCH_IN_TEST.with(|open| open.set(false));
}

pub fn search_enabled() -> bool {
    #[cfg(test)]
    {
        SEARCH_IN_TEST.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        MODEL_SEARCH
    }
}

pub fn ensure_search() -> Result<()> {
    if search_enabled() {
        Ok(())
    } else {
        Err(Error::msg(SEARCH_CLOSED))
    }
}

pub fn models() -> &'static [OptionModel] {
    &catalog().models
}

pub fn find(id: &str) -> Option<&'static OptionModel> {
    models().iter().find(|model| model.id == id)
}

impl OptionModel {
    pub fn spec(&self) -> ModelSpec {
        if self.catalog {
            if let Some(spec) = model_catalog().into_iter().find(|spec| spec.id == self.id) {
                return spec;
            }
        }
        let base = format!(
            "https://huggingface.co/{}/resolve/{}",
            self.repo, self.revision
        );
        let single = self.files.len() == 1;
        let (url, files, filename) = if single {
            (
                format!("{base}/{}", self.files[0]),
                Vec::new(),
                self.files[0].clone(),
            )
        } else {
            (base, self.files.clone(), self.id.clone())
        };
        ModelSpec {
            id: self.id.clone(),
            name: self.name.clone(),
            format: self.format,
            url,
            filename: self.filename.clone().unwrap_or(filename),
            files,
            size_bytes: self.size_bytes,
            smoke: false,
        }
    }
}

/// The option models that the base catalog does not already list.
pub fn extra_specs() -> Vec<ModelSpec> {
    models()
        .iter()
        .filter(|model| !model.catalog)
        .map(OptionModel::spec)
        .collect()
}

/// An option model that downloads like a catalog model. `hf:` ids keep the Hugging Face download.
pub fn catalog_spec(id: &str) -> Option<ModelSpec> {
    find(id)
        .filter(|model| !model.catalog && !model.id.starts_with("hf:"))
        .map(OptionModel::spec)
}

/// The language whose lists apply. An unknown language uses the first shipped one.
pub fn language(wanted: &str) -> &'static str {
    let known = crate::i18n::recognize(wanted.trim()).map(|locale| locale.id());
    let languages = &catalog().languages;
    known
        .and_then(|id| languages.get_key_value(id))
        .or_else(|| languages.get_key_value("en-US"))
        .map(|(id, _)| id.as_str())
        .unwrap_or("en-US")
}

fn ids(safety: &SafetyCheckers, language: &str, kind: &str) -> Vec<String> {
    if kind == "guard" {
        return safety
            .guard_models(language)
            .into_iter()
            .map(str::to_string)
            .collect();
    }
    catalog()
        .languages
        .get(language)
        .and_then(|types| types.get(kind))
        .cloned()
        .unwrap_or_default()
}

/// The three conversation models that fit this machine in one language.
pub fn conversation_picks(machine: &Machine, wanted: &str) -> ConversationPicks {
    let candidates: Vec<(String, u64)> = catalog()
        .languages
        .get(language(wanted))
        .and_then(|types| types.get("conversation"))
        .into_iter()
        .flatten()
        .filter_map(|id| find(id))
        .map(|model| {
            (
                model.id.clone(),
                model.size_bytes.saturating_sub(model.disk_bytes),
            )
        })
        .collect();
    machine.picks(&candidates)
}

/// The models of each type for one language. Conversation picks fit the machine;
/// the other types offer recommended, small, and extra-small models.
pub fn options(
    paths: &AppPaths,
    safety: &SafetyCheckers,
    machine: &Machine,
    wanted: &str,
    only: Option<&str>,
) -> Result<Vec<ModelOption>> {
    let language = language(wanted);
    if let Some(kind) = only.filter(|kind| !TYPES.contains(kind)) {
        return Err(Error::msg(format!("unknown model type: {kind}")));
    }
    let installed = load_installed(paths)?;
    let mut found = Vec::new();
    for kind in TYPES
        .into_iter()
        .filter(|kind| only.map_or(true, |only| only == *kind))
    {
        let tiered: Vec<(String, String, Option<u64>)> = if kind == "conversation" {
            conversation_picks(machine, language)
                .picks
                .into_iter()
                .map(|pick| (pick.tier, pick.model_id, Some(pick.memory_bytes)))
                .collect()
        } else {
            TIERS
                .into_iter()
                .zip(ids(safety, language, kind))
                .map(|(tier, id)| (tier.to_string(), id, None))
                .collect()
        };
        for (tier, id, memory_bytes) in tiered {
            let Some(model) = find(&id) else { continue };
            found.push(ModelOption {
                kind: kind.into(),
                tier,
                language: language.into(),
                model_id: model.id.clone(),
                name: model.name.clone(),
                format: model.format,
                repo: model.repo.clone(),
                size_bytes: model.size_bytes,
                license: model.license.clone(),
                license_url: model.license_url.clone(),
                terms_required: model.terms_required,
                reason: model.reason.clone(),
                settings: model.settings.clone(),
                installed: installed
                    .iter()
                    .any(|item| item.id == model.id && model_present(item)),
                memory_bytes,
                machine: memory_bytes.map(|_| machine.clone()),
            });
        }
    }
    Ok(found)
}

pub fn option(
    paths: &AppPaths,
    safety: &SafetyCheckers,
    machine: &Machine,
    wanted: &str,
    kind: &str,
    tier: &str,
) -> Result<ModelOption> {
    let tier = tier.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    let kind = kind.trim();
    let listed = options(paths, safety, machine, wanted, Some(kind))?;
    if let Some(item) = listed.iter().find(|item| item.tier == tier) {
        return Ok(item.clone());
    }
    if TIERS.contains(&tier.as_str()) || conversation_picks::TIERS.contains(&tier.as_str()) {
        let offered = listed
            .iter()
            .map(|item| item.tier.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        return Err(Error::msg(format!(
            "{kind} has no {tier} model option. Use one of: {offered}"
        )));
    }
    Err(Error::msg(format!("unknown model option: {tier}. Use comfortable, balanced, or most for conversation, and recommended, small, or extra_small for the other types")))
}

/// The settings an option model runs best with when it is chosen for its own type.
pub fn settings_for(kind: &str, id: &str) -> Map<String, Value> {
    let listed = catalog().languages.values().any(|types| {
        types
            .get(kind)
            .is_some_and(|ids| ids.iter().any(|known| known == id))
    });
    match find(id) {
        Some(model) if listed => model.settings.clone(),
        _ => Map::new(),
    }
}

/// Whether a download may start. Models already on this computer can be downloaded again.
pub fn ensure_downloadable(paths: &AppPaths, id: &str) -> Result<()> {
    if search_enabled() || find(id).is_some() || crate::mock::is_mock_model(id) {
        return Ok(());
    }
    let known = load_installed(paths)?.iter().any(|model| model.id == id)
        || crate::setups::list_setups(paths)?
            .iter()
            .any(|setup| setup.model_id == id)
        || crate::download::list_downloads(paths)
            .iter()
            .any(|record| record.id == id);
    if known {
        Ok(())
    } else {
        Err(Error::msg(format!(
            "{id} is not one of the app's model options"
        )))
    }
}

/// Whether a Hugging Face download names one of the app's option models.
pub fn hub_option(repo: &str, file: Option<&str>) -> Option<&'static OptionModel> {
    models().iter().find(|model| {
        model.id.starts_with("hf:")
            && model.repo == repo
            && (model.files.len() > 1 || file == Some(model.files[0].as_str()))
    })
}

pub fn app_language(settings: &Settings) -> &'static str {
    language(&crate::safety::ui_language(settings))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> Machine {
        let gib = crate::resources::GIB;
        Machine {
            ram_bytes: 32 * gib,
            gpu: Some("GPU".into()),
            gpu_bytes: Some(24 * gib),
            budget_bytes: 24 * gib,
        }
    }

    #[test]
    fn conversation_picks_fit_each_machine_in_both_languages() {
        let gib = crate::resources::GIB;
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let safety = SafetyCheckers::builtin();
        assert_eq!(
            catalog().languages["en-US"]["conversation"],
            catalog().languages["pt-BR"]["conversation"]
        );
        for id in &catalog().languages["en-US"]["conversation"] {
            let model = find(id).unwrap();
            assert_eq!(model.format, ModelFormat::Gguf);
            assert!(!model.repo.to_ascii_lowercase().contains("shieldstral"));
            let spec = model.spec();
            assert!(
                spec.files.is_empty() || crate::models::split_gguf(&spec),
                "{id}"
            );
        }
        for ram in [8, 16, 32, 64, 128, 512] {
            let sized = Machine {
                ram_bytes: ram * gib,
                gpu: None,
                gpu_bytes: None,
                budget_bytes: ram * gib / 4 * 3,
            };
            let english = conversation_picks(&sized, "en-US");
            assert_eq!(english, conversation_picks(&sized, "pt-BR"));
            assert_eq!(english.picks.len(), 3);
            assert!(
                english
                    .picks
                    .iter()
                    .all(|pick| pick.memory_bytes <= sized.budget_bytes),
                "{ram}"
            );
        }
        let listed = options(&paths, &safety, &machine(), "pt-BR", Some("conversation")).unwrap();
        assert_eq!(listed[0].machine, Some(machine()));
        assert!(listed[0].memory_bytes.is_some());
        let wrong = option(
            &paths,
            &safety,
            &machine(),
            "en-US",
            "conversation",
            "recommended",
        )
        .unwrap_err();
        assert_eq!(
            wrong.to_string(),
            "conversation has no recommended model option. Use one of: comfortable, balanced, most"
        );
        assert!(option(&paths, &safety, &machine(), "en-US", "audio", "most").is_err());
        assert!(
            options(&paths, &safety, &machine(), "en-US", Some("audio")).unwrap()[0]
                .machine
                .is_none()
        );
    }

    #[test]
    fn every_language_offers_three_shrinking_models_per_type() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let safety = SafetyCheckers::builtin();
        for locale in crate::i18n::ids() {
            let listed = options(&paths, &safety, &machine(), locale, None).unwrap();
            assert_eq!(listed.len(), TYPES.len() * TIERS.len() - 1, "{locale}");
            for kind in TYPES {
                let group: Vec<_> = listed.iter().filter(|item| item.kind == kind).collect();
                let tiers = match kind {
                    "guard" => &TIERS[..2],
                    "conversation" => &conversation_picks::TIERS[..],
                    _ => &TIERS[..],
                };
                assert_eq!(
                    group
                        .iter()
                        .map(|item| item.tier.as_str())
                        .collect::<Vec<_>>(),
                    tiers
                );
                if kind == "conversation" {
                    assert!(
                        group
                            .windows(2)
                            .all(|pair| pair[0].memory_bytes < pair[1].memory_bytes),
                        "{locale} {kind}"
                    );
                } else {
                    assert!(
                        group
                            .windows(2)
                            .all(|pair| pair[0].size_bytes > pair[1].size_bytes),
                        "{locale} {kind}"
                    );
                }
                for item in group {
                    assert!(!item.reason.is_empty() && !item.installed);
                    let spec = find(&item.model_id).unwrap().spec();
                    assert_eq!(spec.size_bytes, item.size_bytes, "{}", item.model_id);
                    assert_eq!(spec.format, item.format, "{}", item.model_id);
                    assert_eq!(spec.name, item.name, "{}", item.model_id);
                    assert!(spec.url.contains(&item.repo), "{}", item.model_id);
                    let mut settings = serde_json::to_value(Settings::default()).unwrap();
                    for (key, value) in &item.settings {
                        assert!(settings.get(key).is_some(), "{key}");
                        settings[key] = value.clone();
                    }
                    serde_json::from_value::<Settings>(settings)
                        .unwrap()
                        .validate()
                        .unwrap();
                }
            }
            let guards: Vec<&str> = catalog().languages[locale]["guard"]
                .iter()
                .map(String::as_str)
                .collect();
            assert_eq!(safety.guard_models(locale), guards);
            for id in guards {
                let spec = find(id).unwrap().spec();
                let model = crate::models::InstalledModel {
                    id: spec.id,
                    name: spec.name,
                    format: spec.format,
                    path: spec.filename.into(),
                    size_bytes: spec.size_bytes,
                };
                assert!(
                    matches!(
                        crate::guard::family(&model),
                        crate::guard::Family::Llama { .. }
                    ),
                    "{id}"
                );
            }
            let missing =
                option(&paths, &safety, &machine(), locale, "guard", "extra_small").unwrap_err();
            assert_eq!(
                missing.to_string(),
                "guard has no extra_small model option. Use one of: recommended, small"
            );
        }
        for item in crate::recommended::recommendations() {
            let first = option(
                &paths,
                &safety,
                &machine(),
                "en-US",
                &item.kind,
                "recommended",
            )
            .unwrap();
            assert_eq!(first.model_id, item.model_id);
            assert_eq!(first.settings, item.settings);
        }
    }

    #[test]
    fn finds_options_and_their_settings() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let safety = SafetyCheckers::builtin();
        assert_eq!(language("pt"), "pt-BR");
        assert_eq!(language("xx"), "en-US");
        let mut settings = Settings::default();
        settings.language = "pt-BR".into();
        assert_eq!(app_language(&settings), "pt-BR");
        let small = option(
            &paths,
            &safety,
            &machine(),
            "pt-BR",
            " audio ",
            "Extra-Small",
        )
        .unwrap();
        assert_eq!(small.model_id, "phonon-40m-pt-q8");
        assert!(option(&paths, &safety, &machine(), "en-US", "audio", "huge").is_err());
        assert!(options(&paths, &safety, &machine(), "en-US", Some("video")).is_err());
        assert!(
            settings_for("embedding", "bge-small-en-v1.5-f16").contains_key("embedding_pooling")
        );
        assert!(settings_for("conversation", "bge-small-en-v1.5-f16").is_empty());
        assert!(catalog_spec("qwen2.5-7b-instruct-q4").is_none());
        assert!(catalog_spec("hf:embed:intfloat/multilingual-e5-small").is_none());
        let audio = crate::catalog::model_by_id("phonon-40m-pt-q8").unwrap();
        assert!(audio
            .file_url(&audio.files[0])
            .ends_with("/phonon-40m-pt/phonon-40m-pt.Q8_0.gguf"));
        let listed = crate::models::list_models(&paths).unwrap();
        for spec in extra_specs() {
            assert!(listed.iter().any(|item| item.spec.id == spec.id));
        }
        assert!(hub_option("intfloat/multilingual-e5-small", None).is_some());
        assert!(hub_option(
            "QuantFactory/Llama-Guard-3-1B-GGUF",
            Some("Llama-Guard-3-1B.Q8_0.gguf")
        )
        .is_some());
        assert!(hub_option("QuantFactory/Llama-Guard-3-1B-GGUF", None).is_none());
    }

    #[test]
    fn only_option_models_and_known_models_download() {
        let _guard = crate::download::download_test_lock();
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        assert!(ensure_search().is_ok());
        close_search_for_test();
        assert!(ensure_search().is_err());
        assert!(ensure_downloadable(&paths, "z-image-turbo-q4").is_ok());
        assert!(ensure_downloadable(&paths, "mock-chat").is_ok());
        assert!(ensure_downloadable(&paths, "hf:gguf:a/b:c.gguf").is_err());
        let path = paths.model_path("old.gguf");
        std::fs::write(&path, b"model").unwrap();
        crate::models::register_installed_model(
            &paths,
            crate::models::InstalledModel {
                id: "hf:gguf:a/b:c.gguf".into(),
                name: "old".into(),
                format: ModelFormat::Gguf,
                path,
                size_bytes: 5,
            },
        )
        .unwrap();
        assert!(ensure_downloadable(&paths, "hf:gguf:a/b:c.gguf").is_ok());
        open_search_for_test();
        assert!(ensure_search().is_ok());
        assert!(ensure_downloadable(&paths, "anything").is_ok());
    }
}
