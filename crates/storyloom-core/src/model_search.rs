//! Model search scoped to one model type across the providers that can serve it.

use serde::{Deserialize, Serialize};

use crate::app::Runtime;
use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::hub::{self, FitBudget, SearchHit, SearchRequest};
use crate::hub_filters::HubFilters;
use crate::model_options::{self, ModelOption};
use crate::providers::pages::{self, Pages};
use crate::providers::registry::{self, Registered};
use crate::providers::{cli, media, ChoiceModel};

const HOSTED_LIMIT: usize = 30;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Query {
    #[serde(rename = "type")]
    pub kind: String,
    pub query: String,
    /// Limits the search to one registered provider.
    pub provider: String,
    pub format: String,
    pub sort: String,
    pub refresh: bool,
    /// Advanced Hugging Face filters for Local results.
    pub filters: HubFilters,
}

#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub id: String,
    pub provider: &'static str,
    pub provider_name: String,
    pub provider_label: String,
    pub provider_kind: &'static str,
    pub name: String,
    pub description: String,
    /// "download" for a local file, "use" for a hosted model or a file already here.
    pub action: &'static str,
    pub compatible: bool,
    /// Why the result cannot be used: "too_large", "listed_only", or "no_vision".
    pub reason: &'static str,
    /// The model's page on the site it comes from.
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hit: Option<SearchHit>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub option: Option<ModelOption>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hosted: Option<ChoiceModel>,
    /// A model on a computer allowed on the local network.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote: Option<ChoiceModel>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub provider: &'static str,
    pub provider_name: String,
    pub provider_label: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Results {
    #[serde(rename = "type")]
    pub kind: String,
    pub category: &'static str,
    pub providers: Vec<Registered>,
    pub results: Vec<Found>,
    pub problems: Vec<Problem>,
}

/// The Hugging Face category that matches a model type.
pub fn category(kind: &str) -> &'static str {
    match kind {
        "conversation" => "chat",
        "image_recognition" => "vision",
        "image_generation" => "image_generation",
        "embedding" => "embedding",
        "guard" => "guard",
        _ => "all",
    }
}

fn matches(query: &str, fields: &[&str]) -> bool {
    let text = fields.join(" ").to_lowercase();
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

fn found(provider: &Registered, id: String, name: String) -> Found {
    Found {
        id,
        provider: provider.id,
        provider_name: provider.name.clone(),
        provider_label: provider.label.clone(),
        provider_kind: provider.kind,
        name,
        description: String::new(),
        action: "use",
        compatible: true,
        reason: "",
        url: String::new(),
        hit: None,
        option: None,
        hosted: None,
        remote: None,
    }
}

impl Found {
    fn reject(mut self, reason: &'static str) -> Self {
        self.compatible = false;
        self.reason = reason;
        self
    }
}

fn sounds_like_audio(hit: &SearchHit) -> bool {
    let text = format!("{} {}", hit.repo, hit.description).to_lowercase();
    hit.capabilities.iter().any(|name| name == "audio")
        || ["audio", "tts", "speech", "voice", "whisper", "asr", "music"]
            .iter()
            .any(|word| text.contains(word))
}

fn local_results(
    provider: &Registered,
    kind: &str,
    query: &str,
    options: Vec<ModelOption>,
    hits: Vec<SearchHit>,
    budget: FitBudget,
) -> Vec<Found> {
    let listed_only = matches!(kind, "audio" | "guard");
    let mut results: Vec<Found> = options
        .into_iter()
        .filter(|option| matches(query, &[&option.name, &option.repo, &option.model_id]))
        .map(|option| {
            let mut item = found(provider, option.model_id.clone(), option.name.clone());
            item.description = option.reason.clone();
            item.action = if option.installed { "use" } else { "download" };
            item.url = pages::hub(&option.repo);
            item.option = Some(option);
            item
        })
        .collect();
    for hit in hits {
        if kind == "audio" && !sounds_like_audio(&hit) {
            continue;
        }
        if results.iter().any(|item| {
            item.option
                .as_ref()
                .is_some_and(|option| option.repo == hit.repo)
        }) {
            continue;
        }
        let mut item = found(provider, hit.repo.clone(), hit.name.clone());
        item.description = hit.description.clone();
        item.action = "download";
        item.url = pages::hub(&hit.repo);
        if hit.rank.gated {
            item = item.reject("gated");
        } else if listed_only {
            item = item.reject("listed_only");
        } else if !hub::runnable(&hit, budget, category(kind)) {
            item = item.reject("too_large");
        }
        item.hit = Some(hit);
        results.push(item);
    }
    results
}

fn hosted_results(
    provider: &Registered,
    pages: &Pages,
    kind: &str,
    query: &str,
    models: Vec<ChoiceModel>,
) -> Vec<Found> {
    let mut results: Vec<Found> = models
        .into_iter()
        .filter(|model| matches(query, &[&model.name, &model.model]))
        .map(|model| {
            let mut item = found(provider, model.id.clone(), model.name.clone());
            item.description = model.model.clone();
            item.url = pages.page(&model.model, kind);
            if kind == "image_recognition" && !model.vision {
                item = item.reject("no_vision");
            }
            item.hosted = Some(model);
            item
        })
        .collect();
    results.sort_by_key(|item| !item.compatible);
    results.truncate(HOSTED_LIMIT);
    results
}

fn local_format(format: &str) -> Result<Option<ModelFormat>> {
    match format.trim() {
        "" | "all" => Ok(None),
        "gguf" => Ok(Some(ModelFormat::Gguf)),
        "mlx" => Ok(Some(ModelFormat::Mlx)),
        other => Err(Error::msg(format!("unknown format: {other}"))),
    }
}

/// Image and audio options are GGUF files.
fn option_format(option: &ModelOption) -> ModelFormat {
    match option.format {
        ModelFormat::Image | ModelFormat::Audio => ModelFormat::Gguf,
        other => other,
    }
}

fn search_local(
    runtime: &Runtime,
    provider: &Registered,
    request: &Query,
    format: Option<ModelFormat>,
) -> (Vec<Found>, Option<Error>) {
    let kind = request.kind.as_str();
    let query = request.query.trim();
    let options = runtime.model_options(None, Some(kind)).unwrap_or_default();
    let filtered = !request.filters.is_empty();
    // The app's own options carry no Hugging Face metadata, so filtered searches leave them out.
    let options: Vec<ModelOption> = options
        .into_iter()
        .filter(|option| !filtered && format.map_or(true, |format| option_format(option) == format))
        .collect();
    let budget = runtime
        .search_budget()
        .unwrap_or_else(|_| FitBudget::from(0));
    let sorted = crate::hub_filters::order(Some(&request.sort)).is_some();
    let audio = kind == "audio" && (filtered || sorted || !query.is_empty());
    if kind == "audio" && query.is_empty() && !audio {
        return (
            local_results(provider, kind, query, options, Vec::new(), budget),
            None,
        );
    }
    let hub_request = SearchRequest {
        query: query.to_string(),
        format,
        category: Some(if audio { "audio" } else { category(kind) }.to_string()),
        sort: Some(if request.sort.is_empty() {
            "recommended".into()
        } else {
            request.sort.clone()
        }),
        filters: request.filters.clone(),
    };
    let hits = if query.is_empty() {
        runtime.recommend_models_cached(hub_request, request.refresh)
    } else {
        runtime.search_models(hub_request)
    };
    let (hits, problem) = match hits {
        Ok(hits) => (hits, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    (
        local_results(provider, kind, query, options, hits, budget),
        problem,
    )
}

fn search_hosted(
    runtime: &Runtime,
    provider: &Registered,
    request: &Query,
) -> (Vec<Found>, Option<Error>) {
    let listed = if provider.kind == "cli" {
        cli::list_models(&runtime.paths, provider.id)
    } else if provider.connected {
        media::list_models(&runtime.paths, provider.id, &request.kind)
    } else {
        Err(Error::msg(format!("sign in to {} first", provider.name)))
    };
    match listed {
        Ok(models) => (
            hosted_results(
                provider,
                &Pages::of(&runtime.paths, provider.id),
                &request.kind,
                request.query.trim(),
                models,
            ),
            None,
        ),
        Err(error) => (Vec::new(), Some(error)),
    }
}

fn search_network(
    runtime: &Runtime,
    provider: &Registered,
    request: &Query,
) -> (Vec<Found>, Option<Error>) {
    if crate::network::service(&runtime.paths).is_none() {
        return (Vec::new(), Some(Error::msg("turn on model sharing first")));
    }
    let results = crate::network::shared_for(&runtime.paths, &request.kind)
        .into_iter()
        .filter(|model| matches(request.query.trim(), &[&model.name, &model.id]))
        .map(|model| {
            let mut item = found(provider, model.id.clone(), model.name.clone());
            item.description = model.model.clone();
            item.remote = Some(model);
            item
        })
        .collect();
    (results, None)
}

pub fn search(runtime: &Runtime, request: &Query) -> Result<Results> {
    model_options::ensure_search()?;
    let format = local_format(&request.format)?;
    request.filters.check()?;
    let providers = registry::serving(&runtime.paths, &request.kind)?;
    let only = request.provider.trim();
    let chosen: Vec<&Registered> = providers
        .iter()
        .filter(|item| only.is_empty() || item.id == only)
        .collect();
    if !only.is_empty() && chosen.is_empty() {
        return Err(Error::msg(format!(
            "the {only} provider is not available for {}",
            request.kind
        )));
    }
    let mut answers = Vec::new();
    for batch in chosen.chunks(crate::hub::search_workers()) {
        let partial: Vec<(Vec<Found>, Option<Error>)> = std::thread::scope(|scope| {
            let running: Vec<_> = batch
                .iter()
                .map(|provider| {
                    scope.spawn(move || match provider.kind {
                        "local" => search_local(runtime, provider, request, format),
                        "network" => search_network(runtime, provider, request),
                        _ => search_hosted(runtime, provider, request),
                    })
                })
                .collect();
            running
                .into_iter()
                .map(|thread| {
                    thread
                        .join()
                        .unwrap_or_else(|_| (Vec::new(), Some(Error::msg("the search stopped"))))
                })
                .collect()
        });
        answers.extend(partial);
    }
    let mut results = Vec::new();
    let mut problems = Vec::new();
    for (provider, (items, problem)) in chosen.iter().zip(answers) {
        results.extend(items);
        if let Some(error) = problem {
            problems.push(Problem {
                provider: provider.id,
                provider_name: provider.name.clone(),
                provider_label: provider.label.clone(),
                message: error.to_string(),
            });
        }
    }
    results.sort_by_key(|item| !item.compatible);
    Ok(Results {
        kind: request.kind.clone(),
        category: category(&request.kind),
        providers,
        results,
        problems,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Downloader;
    use crate::hardware::SystemProbe;
    use crate::paths::AppPaths;
    use crate::runners::StdProcessRunner;
    use std::path::Path;

    struct Hub(bool);
    impl Downloader for Hub {
        fn download(&self, _url: &str, _dest: &Path) -> Result<u64> {
            Err(Error::msg("offline"))
        }
        fn get_text(&self, _url: &str) -> Result<String> {
            if self.0 {
                Ok("[]".into())
            } else {
                Err(Error::msg("offline"))
            }
        }
    }

    fn runtime(dir: &Path, online: bool) -> Runtime {
        let paths = AppPaths::from_home(dir);
        registry::register(&paths, registry::LOCAL).unwrap();
        Runtime::with_parts(
            paths,
            Box::new(SystemProbe),
            Box::new(Hub(online)),
            Box::new(StdProcessRunner),
        )
    }

    fn hit(repo: &str, format: ModelFormat, size: u64) -> SearchHit {
        SearchHit {
            repo: repo.into(),
            name: repo.into(),
            publisher: "a".into(),
            description: String::new(),
            format,
            downloads: 1,
            likes: 1,
            updated_at: String::new(),
            staff_pick: false,
            capabilities: Vec::new(),
            files: vec![hub::SearchFile {
                filename: "model-Q4_K_M.gguf".into(),
                size_bytes: size,
            }],
            rank: Default::default(),
        }
    }

    #[test]
    fn local_results_mark_what_cannot_run() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = runtime(dir.path(), true);
        let local = registry::providers(&runtime.paths).unwrap().remove(0);
        let options = runtime.model_options(None, Some("conversation")).unwrap();
        let repo = options[0].repo.clone();
        let budget = FitBudget::from(16_000_000_000u64);
        let hits = vec![
            hit(&repo, ModelFormat::Gguf, 10),
            hit("a/small", ModelFormat::Gguf, 1_000_000),
            hit("a/huge", ModelFormat::Gguf, 900_000_000_000),
        ];
        let results = local_results(&local, "conversation", "", options.clone(), hits, budget);
        assert_eq!(results.len(), options.len() + 2);
        assert_eq!(results[0].action, "download");
        assert_eq!(results[0].url, format!("https://huggingface.co/{repo}"));
        assert_eq!(results[options.len()].url, "https://huggingface.co/a/small");
        assert!(results[options.len()].compatible);
        assert_eq!(results[options.len() + 1].reason, "too_large");

        let mut installed = options[0].clone();
        installed.installed = true;
        let audio = local_results(
            &local,
            "audio",
            "",
            vec![installed],
            vec![
                hit("a/tts-one", ModelFormat::Gguf, 10),
                hit("a/chat", ModelFormat::Gguf, 10),
            ],
            budget,
        );
        assert_eq!(audio.len(), 2);
        assert_eq!(audio[0].action, "use");
        assert_eq!(audio[1].reason, "listed_only");
        let mut locked = hit("a/locked", ModelFormat::Gguf, 10);
        locked.rank.gated = true;
        assert_eq!(
            local_results(&local, "conversation", "", Vec::new(), vec![locked], budget)[0].reason,
            "gated"
        );
    }

    #[test]
    fn hosted_results_check_vision() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = runtime(dir.path(), true);
        let provider = registry::providers(&runtime.paths).unwrap().remove(0);
        let blind = ChoiceModel::new("api:", "groq", "blind", "Blind");
        let mut seeing = ChoiceModel::new("api:", "groq", "seer", "Seer");
        seeing.vision = true;
        let pages = Pages::of(&runtime.paths, "groq");
        let results = hosted_results(
            &provider,
            &pages,
            "image_recognition",
            "",
            vec![blind.clone(), seeing],
        );
        assert_eq!(results[0].name, "Seer");
        assert_eq!(results[0].url, "https://console.groq.com/docs/model/seer");
        assert_eq!(results[1].reason, "no_vision");
        assert!(
            hosted_results(&provider, &pages, "conversation", "nothing", vec![blind]).is_empty()
        );
    }

    #[test]
    fn search_covers_each_serving_provider() {
        let dir = tempfile::tempdir().unwrap();
        let runtime = runtime(dir.path(), true);
        registry::register(&runtime.paths, "groq").unwrap();
        registry::register(&runtime.paths, "claude").unwrap();
        let query = |kind: &str, text: &str, provider: &str| Query {
            kind: kind.into(),
            query: text.into(),
            provider: provider.into(),
            ..Query::default()
        };
        let all = search(&runtime, &query("conversation", "", "")).unwrap();
        assert_eq!(all.providers.len(), 3);
        assert_eq!(all.problems.len(), 2);
        assert!(!all.results.is_empty());
        let one = search(&runtime, &query("audio", "", "local")).unwrap();
        assert!(one.results.iter().all(|item| item.option.is_some()));
        let mut gguf = query("conversation", "qwen", "local");
        gguf.format = "gguf".into();
        gguf.sort = "likes".into();
        assert!(search(&runtime, &gguf).is_ok());
        for kind in ["image_generation", "audio", "embedding"] {
            let mut gguf = query(kind, "", "local");
            gguf.format = "gguf".into();
            let found = search(&runtime, &gguf).unwrap();
            assert!(!found.results.is_empty(), "{kind}");
            assert!(found.results.iter().all(|item| item.provider == "local"));
            gguf.format = "mlx".into();
            assert!(
                search(&runtime, &gguf).unwrap().results.is_empty(),
                "{kind}"
            );
            assert!(search(&runtime, &query(kind, "x", "local")).is_ok());
        }
        let mut filtered = query("audio", "", "local");
        filtered.filters.0.insert("license".into(), "mit".into());
        assert!(search(&runtime, &filtered).unwrap().results.is_empty());
        filtered.filters.0.insert("nope".into(), "x".into());
        assert!(search(&runtime, &filtered).is_err());
        assert!(search(&runtime, &query("embedding", "x", "groq")).is_err());
        assert!(search(&runtime, &query("nope", "x", "")).is_err());
        gguf.format = "onnx".into();
        assert!(search(&runtime, &gguf).is_err());
        assert_eq!(local_format("mlx").unwrap(), Some(ModelFormat::Mlx));
        for kind in model_options::TYPES {
            assert!(!category(kind).is_empty());
        }
        let offline = self::runtime(&dir.path().join("off"), false);
        assert_eq!(
            search(&offline, &query("conversation", "x", ""))
                .unwrap()
                .problems
                .len(),
            1
        );
    }
}
