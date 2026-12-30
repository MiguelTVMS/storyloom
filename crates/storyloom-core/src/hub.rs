use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::catalog::{ModelFormat, ModelSpec};
use crate::download_options::{self as choice, candidates, quant_name, shard_of, Candidate, Task};
use crate::error::{Error, Result};
use crate::fetch::DownloadControl;
use crate::fetch::Downloader;
use crate::hub_filters::{self, HubFilters};
use crate::image_layout;
use crate::model_fit::{has_lazy_table, remote_lazy_bytes};
use crate::model_summary::model_summary;
use crate::models::{download_spec_with, InstalledModel};
use crate::paths::AppPaths;
use crate::recommended::{looks_like_guard, GUARD_FAMILIES};

pub use crate::model_fit::FitBudget;

const HF_API: &str = "https://huggingface.co/api/models";
const HF_RESOLVE: &str = "https://huggingface.co";
const SEARCH_LIMIT: usize = 12;
const STAFF_AUTHOR: &str = "lmstudio-community";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchFile {
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchHit {
    pub repo: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub format: ModelFormat,
    pub downloads: u64,
    pub likes: u64,
    pub updated_at: String,
    pub staff_pick: bool,
    #[serde(default)]
    pub capabilities: Vec<String>,
    pub files: Vec<SearchFile>,
    /// Metadata used by the trending, created, and parameter sorts.
    #[serde(default, skip_serializing_if = "Rank::is_empty")]
    pub rank: Rank,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Rank {
    pub trending: i64,
    pub likes30d: u64,
    pub created: String,
    pub parameters: u64,
    pub gated: bool,
}

impl Rank {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadOption {
    pub file: Option<String>,
    pub label: String,
    pub quant: String,
    pub format: ModelFormat,
    pub size_bytes: u64,
    pub recommended: bool,
    pub fit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelDetail {
    pub repo: String,
    pub name: String,
    pub publisher: String,
    pub description: String,
    pub downloads: u64,
    pub likes: u64,
    pub updated_at: String,
    pub staff_pick: bool,
    pub formats: Vec<String>,
    pub parameters: String,
    pub architecture: String,
    pub capabilities: Vec<String>,
    pub options: Vec<DownloadOption>,
    /// Vision projectors in the repository, offered as image model parts.
    #[serde(default)]
    pub projectors: Vec<SearchFile>,
    pub readme: String,
    /// Set when the README could not be fetched for a reason other than being absent.
    #[serde(default)]
    pub readme_failed: bool,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub license: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub task: String,
}

/// The `hub_model_for` category that reads a repository's card without download options.
pub const CARD: &str = "card";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchRequest {
    pub query: String,
    pub format: Option<ModelFormat>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub filters: HubFilters,
}

#[derive(Debug, Default, Deserialize)]
struct HubGguf {
    #[serde(default)]
    total: u64,
    #[serde(default)]
    architecture: Option<String>,
    #[serde(default)]
    chat_template: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct HubModel {
    id: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    likes: u64,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    gated: serde_json::Value,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    library_name: Option<String>,
    #[serde(default, rename = "lastModified")]
    last_modified: Option<String>,
    #[serde(default)]
    pipeline_tag: Option<String>,
    #[serde(default)]
    gguf: Option<HubGguf>,
    #[serde(default, rename = "createdAt")]
    created_at: Option<String>,
    #[serde(default, rename = "trendingScore")]
    trending: Option<f64>,
    #[serde(default)]
    likes30d: Option<u64>,
    #[serde(default)]
    num_parameters: Option<u64>,
    #[serde(default)]
    safetensors: Option<HubTensors>,
}

#[derive(Debug, Default, Deserialize)]
struct HubTensors {
    #[serde(default)]
    total: Option<u64>,
}

impl HubModel {
    fn rank(&self) -> Rank {
        let gguf = self.gguf.as_ref().map_or(0, |gguf| gguf.total);
        let tensors = self
            .safetensors
            .as_ref()
            .and_then(|tensors| tensors.total)
            .unwrap_or(0);
        Rank {
            trending: self.trending.unwrap_or(0.0).round() as i64,
            likes30d: self.likes30d.unwrap_or(0),
            created: self.created_at.clone().unwrap_or_default(),
            parameters: self
                .num_parameters
                .filter(|count| *count > 0)
                .unwrap_or(if tensors > 0 { tensors } else { gguf }),
            gated: is_gated(self),
        }
    }
}

/// Copies what only the listing knows onto a hit.
fn ranked(mut hit: SearchHit, listed: &HubModel, request: &SearchRequest) -> SearchHit {
    let rank = listed.rank();
    if hub_filters::needs_rank(request.sort.as_deref()) {
        hit.rank.trending = rank.trending;
        hit.rank.likes30d = rank.likes30d;
        if hit.rank.created.is_empty() {
            hit.rank.created = rank.created;
        }
        if rank.parameters > 0 {
            hit.rank.parameters = rank.parameters;
        }
    } else {
        hit.rank = Rank::default();
    }
    hit.rank.gated = rank.gated;
    hit
}

/// How many repositories one listing asks for when filters or a chosen sort apply.
const WIDE_LIMIT: usize = 100;
const WIDEST_LIMIT: usize = 1000;
/// How many repositories of one listing are inspected.
const INSPECT_LIMIT: usize = 36;

fn wide(request: &SearchRequest) -> bool {
    !request.filters.is_empty() || hub_filters::order(request.sort.as_deref()).is_some()
}

/// Adds the chosen sort and filters to a listing URL, so Hugging Face applies them.
fn listing_url(url: String, request: &SearchRequest, widen: bool) -> Result<String> {
    if !wide(request) {
        return Ok(url);
    }
    let (base, query) = url.split_once('?').unwrap_or((&url, ""));
    let (tags, params) = request.filters.params()?;
    let mut pairs: Vec<(String, String)> = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    let sort = request.sort.as_deref();
    if let Some((name, direction)) = hub_filters::order(sort) {
        pairs.retain(|(key, _)| key != "sort" && key != "direction");
        pairs.push(("sort".into(), name.into()));
        pairs.push(("direction".into(), direction.into()));
    }
    if !tags.is_empty() {
        let mut all: Vec<String> = pairs
            .iter()
            .filter(|(key, _)| key == "filter")
            .map(|(_, value)| value.clone())
            .collect();
        all.extend(tags.iter().map(|tag| encode(tag)));
        pairs.retain(|(key, _)| key != "filter");
        pairs.push(("filter".into(), all.join("%2C")));
    }
    let least = sort == Some("least_params") && request.filters.get("min_parameters").is_empty();
    let mut ranged = false;
    for (key, value) in params {
        let value = if key == "num_parameters" && least {
            format!("min:1,{value}")
        } else {
            value
        };
        ranged |= key == "num_parameters";
        pairs.push((key.into(), encode(&value)));
    }
    if least && !ranged {
        pairs.push(("num_parameters".into(), encode("min:1")));
    }
    if widen {
        let limit = if request.filters.reads_more() {
            WIDEST_LIMIT
        } else {
            WIDE_LIMIT
        };
        let expanded = pairs.iter().any(|(key, _)| key == "expand[]");
        pairs.retain(|(key, _)| key != "limit" && key != "full");
        pairs.push(("limit".into(), limit.to_string()));
        if !expanded {
            for field in [
                "author",
                "downloads",
                "gated",
                "lastModified",
                "likes",
                "pipeline_tag",
                "private",
                "tags",
            ] {
                pairs.push(("expand[]".into(), field.into()));
            }
        }
    }
    if hub_filters::needs_rank(sort) && pairs.iter().any(|(key, _)| key == "expand[]") {
        for field in ["createdAt", "trendingScore"] {
            pairs.push(("expand[]".into(), field.into()));
        }
    }
    let query: Vec<String> = pairs
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    Ok(format!("{base}?{}", query.join("&")))
}

fn listed(
    client: &dyn Downloader,
    url: String,
    request: &SearchRequest,
    widen: bool,
) -> Result<Vec<HubModel>> {
    let mut models: Vec<HubModel> =
        serde_json::from_str(&client.get_text(&listing_url(url, request, widen)?)?)?;
    if request.filters.reads_more() {
        models.retain(|model| {
            request.filters.keeps(
                model.downloads,
                model.likes,
                model.last_modified.as_deref().unwrap_or(""),
            )
        });
    }
    Ok(models)
}

fn inspect_listed(
    client: &dyn Downloader,
    repo: &str,
    expected: Option<ModelFormat>,
    model: &HubModel,
    request: &SearchRequest,
    staff: &std::collections::HashSet<String>,
) -> Result<SearchHit> {
    let gated = request.filters.gated() && is_gated(model);
    let hit = match inspect_with(
        client,
        repo,
        expected,
        model.downloads,
        model.likes,
        staff,
        gated,
    ) {
        Err(_) if gated => {
            validate_repo(repo)?;
            let format = expected.unwrap_or(ModelFormat::Embedding);
            hit_from(
                repo,
                model,
                format,
                Vec::new(),
                "",
                staff,
                model.downloads,
                model.likes,
            )
        }
        other => other?,
    };
    Ok(ranked(hit, model, request))
}

fn matches_category(hit: &SearchHit, category: Option<&str>) -> bool {
    if hit.rank.gated {
        return category_matches(hit, category);
    }
    category_matches_files(hit, category)
}

fn allowed(model: &HubModel, repo: &str, request: &SearchRequest) -> bool {
    reject_with(model, repo, request.filters.gated()).is_ok()
}

#[derive(Debug, Deserialize)]
struct HubTreeEntry {
    path: Option<String>,
    #[serde(default)]
    size: u64,
    #[serde(rename = "type")]
    kind: Option<String>,
}

pub fn search_models(
    client: &dyn Downloader,
    request: &SearchRequest,
    ram_bytes: impl Into<FitBudget>,
) -> Result<Vec<SearchHit>> {
    let query = request.query.trim();
    if query.is_empty() {
        return Err(Error::msg("search query is empty"));
    }
    collect_hits(client, request, ram_bytes, false)
}

pub fn recommend_models(
    client: &dyn Downloader,
    request: &SearchRequest,
    ram_bytes: impl Into<FitBudget>,
) -> Result<Vec<SearchHit>> {
    collect_hits(client, request, ram_bytes, true)
}

const SEARCH_CACHE_SECS: u64 = 60 * 60;
const RECOMMEND_CACHE_SECS: u64 = 6 * 60 * 60;
static SEARCH_CACHE_WRITE: Mutex<()> = Mutex::new(());

fn search_cache_key(request: &SearchRequest) -> String {
    let category = match request.category.as_deref() {
        None | Some("") => "all",
        Some(category) => category,
    };
    let key = (
        request.query.trim(),
        request.format.map(|format| format.as_str()).unwrap_or(""),
        category,
        request.sort.as_deref().unwrap_or("recommended"),
    );
    if request.filters.is_empty() {
        return format!("{key:?}");
    }
    format!("{key:?}{:?}", request.filters)
}

fn search_entry_fresh(entry: &RecommendCacheEntry, now: u64) -> bool {
    entry.saved_at <= now && now - entry.saved_at < SEARCH_CACHE_SECS
}

/// Searches once per query and filter set within an hour. The cache lives on disk
/// because every UI command and helper tool call opens its own runtime.
pub fn search_models_cached(
    paths: &AppPaths,
    client: &dyn Downloader,
    request: &SearchRequest,
    ram_bytes: impl Into<FitBudget>,
) -> Result<Vec<SearchHit>> {
    let path = paths.search_cache_path();
    let key = search_cache_key(request);
    let ram_bytes = ram_bytes.into();
    if let Some(mut entry) = read_cache(&path).entries.remove(&key) {
        if search_entry_fresh(&entry, now_secs()) {
            sort_hits(&mut entry.hits, request, ram_bytes);
            return Ok(entry.hits);
        }
    }
    let hits = search_models(client, request, ram_bytes)?;
    let _guard = SEARCH_CACHE_WRITE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = now_secs();
    let mut cache = read_cache(&path);
    cache
        .entries
        .retain(|_, entry| search_entry_fresh(entry, now));
    cache.entries.insert(
        key,
        RecommendCacheEntry {
            saved_at: now,
            hits: hits.clone(),
        },
    );
    let _ = write_cache(paths, &path, &mut cache);
    Ok(hits)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RecommendCacheEntry {
    saved_at: u64,
    hits: Vec<SearchHit>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RecommendCache {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    entries: HashMap<String, RecommendCacheEntry>,
}

/// Raised when saved hits no longer match what a fresh search returns.
const CACHE_VERSION: u32 = 3;

fn recommend_cache_key(request: &SearchRequest) -> String {
    let key = format!(
        "{}|{}|{}",
        request.category.as_deref().unwrap_or("all"),
        request.sort.as_deref().unwrap_or("recommended"),
        request.format.map(|format| format.as_str()).unwrap_or("")
    );
    if request.filters.is_empty() {
        return key;
    }
    format!("{key}|{:?}", request.filters)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

fn read_cache(path: &Path) -> RecommendCache {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str::<RecommendCache>(&text).ok())
        .filter(|cache| cache.version == CACHE_VERSION)
        .unwrap_or_default()
}

fn write_cache(paths: &AppPaths, path: &Path, cache: &mut RecommendCache) -> Result<()> {
    paths.ensure_layout()?;
    cache.version = CACHE_VERSION;
    std::fs::write(path, serde_json::to_string_pretty(cache)?)?;
    Ok(())
}

pub fn recommend_models_cached(
    paths: &AppPaths,
    client: &dyn Downloader,
    request: &SearchRequest,
    ram_bytes: impl Into<FitBudget>,
    refresh: bool,
) -> Result<Vec<SearchHit>> {
    let key = recommend_cache_key(request);
    let path = paths.recommendations_cache_path();
    let mut cache = read_cache(&path);
    let now = now_secs();
    let ram_bytes = ram_bytes.into();
    let reused = |entry: &RecommendCacheEntry| {
        let mut hits = entry.hits.clone();
        sort_hits(&mut hits, request, ram_bytes.into());
        hits
    };
    if !refresh {
        if let Some(entry) = cache.entries.get(&key) {
            if now.saturating_sub(entry.saved_at) < RECOMMEND_CACHE_SECS {
                return Ok(reused(entry));
            }
        }
    }
    match recommend_models(client, request, ram_bytes) {
        Ok(hits) => {
            cache.entries.insert(
                key,
                RecommendCacheEntry {
                    saved_at: now,
                    hits: hits.clone(),
                },
            );
            let _ = write_cache(paths, &path, &mut cache);
            Ok(hits)
        }
        Err(err) => cache.entries.get(&key).map(reused).ok_or(err),
    }
}

fn collect_hits(
    client: &dyn Downloader,
    request: &SearchRequest,
    ram_bytes: impl Into<FitBudget>,
    recommend: bool,
) -> Result<Vec<SearchHit>> {
    request.filters.check()?;
    let query = request.query.trim();
    let formats = match request.format {
        Some(format) => vec![format],
        None => vec![ModelFormat::Gguf, ModelFormat::Mlx],
    };
    let staff = staff_repos(client, if query.is_empty() { "instruct" } else { query });
    let mut hits = Vec::new();
    let category = request.category.as_deref().unwrap_or("all");
    if category == "guard" {
        hits = guard_hits(client, request, recommend, &formats, &staff)?;
    }
    if category == "audio" && (wide(request) || !recommend) {
        hits = audio_hits(client, request, recommend, &staff)?;
    }
    if category == "image_generation" {
        hits = image_hits(client, request, recommend, &staff, IMAGE_RESULTS, &[])?;
    }
    let chat_search = matches!(
        category,
        "all"
            | ""
            | "chat"
            | "text"
            | "vision"
            | "image"
            | "tools"
            | "reasoning"
            | "lora"
            | "projector"
            | "mmproj"
    );
    if chat_search {
        for format in formats {
            let url = if recommend {
                recommend_url(format.as_str(), request.sort.as_deref())
            } else {
                search_url(query, format)
            };
            let models = listed(client, url, request, true)?;
            let mut added = 0;
            let mut tried = 0;
            for model in models {
                let Some(repo) = model.id.clone() else {
                    continue;
                };
                if hits.iter().any(|hit: &SearchHit| hit.repo == repo) {
                    continue;
                }
                if wide(request) {
                    if !allowed(&model, &repo, request) || !may_match(&model, &repo, category) {
                        continue;
                    }
                    tried += 1;
                    if tried > INSPECT_LIMIT {
                        break;
                    }
                }
                if let Ok(hit) =
                    inspect_listed(client, &repo, Some(format), &model, request, &staff)
                {
                    if matches_category(&hit, request.category.as_deref()) {
                        hits.push(hit);
                        added += 1;
                    }
                }
                if added >= SEARCH_LIMIT {
                    break;
                }
            }
        }
    }
    if matches!(category, "all" | "") {
        let images =
            image_hits(client, request, recommend, &staff, SEARCH_LIMIT, &hits).unwrap_or_default();
        hits.extend(images);
    }
    if matches!(category, "all" | "" | "embedding") {
        append_task_hits(
            client,
            &mut hits,
            query,
            recommend,
            request,
            &staff,
            "feature-extraction",
        );
        append_task_hits(
            client,
            &mut hits,
            query,
            recommend,
            request,
            &staff,
            "sentence-similarity",
        );
    }
    sort_hits(&mut hits, request, ram_bytes.into());
    Ok(hits)
}

/// Skips listed repositories that the category would drop after inspecting them.
fn may_match(model: &HubModel, repo: &str, category: &str) -> bool {
    match category {
        "chat" | "text" => !is_image_model(model, repo) && !is_embedding_model(model, repo),
        "vision" | "image" => capabilities(model, repo)
            .iter()
            .any(|name| name == "vision"),
        _ => true,
    }
}

fn hub_sort(sort: Option<&str>) -> &'static str {
    match sort.unwrap_or("downloads") {
        "likes" | "popularity" => "likes",
        "updated" => "lastModified",
        _ => "downloads",
    }
}

fn guard_search_url(query: &str, format: ModelFormat, sort: Option<&str>, limit: usize) -> String {
    format!(
        "{HF_API}?search={}&limit={limit}&filter={}&sort={}&direction=-1&full=true",
        encode(query),
        format.as_str().to_ascii_lowercase(),
        hub_sort(sort)
    )
}

/// Content guard repositories for a query, or the best known guard families without one.
fn guard_hits(
    client: &dyn Downloader,
    request: &SearchRequest,
    recommend: bool,
    formats: &[ModelFormat],
    staff: &std::collections::HashSet<String>,
) -> Result<Vec<SearchHit>> {
    let sort = request.sort.as_deref();
    let (queries, limit, most): (Vec<&str>, usize, usize) = if recommend {
        (GUARD_FAMILIES.to_vec(), 8, 4)
    } else {
        (vec![request.query.trim()], 48, SEARCH_LIMIT)
    };
    let mut hits = Vec::new();
    for format in formats {
        if !matches!(format, ModelFormat::Gguf | ModelFormat::Mlx) {
            continue;
        }
        for query in &queries {
            let models = listed(
                client,
                guard_search_url(query, *format, sort, limit),
                request,
                !recommend,
            )?;
            let mut added = 0;
            for model in models {
                let Some(repo) = model.id.clone() else {
                    continue;
                };
                if !looks_like_guard(&repo)
                    || hits.iter().any(|hit: &SearchHit| hit.repo == repo)
                    || !allowed(&model, &repo, request)
                {
                    continue;
                }
                let Ok(hit) = inspect_listed(client, &repo, Some(*format), &model, request, staff)
                else {
                    continue;
                };
                if matches_category(&hit, Some("guard")) {
                    hits.push(hit);
                    added += 1;
                }
                if added >= most {
                    break;
                }
            }
        }
    }
    Ok(hits)
}

const AUDIO_TASKS: &str = "or:(text-to-speech,text-to-audio,automatic-speech-recognition,audio-to-audio,audio-text-to-text)";

fn audio_search_url(query: &str, format: Option<ModelFormat>, sort: Option<&str>) -> String {
    let search = if query.is_empty() {
        String::new()
    } else {
        format!("search={}&", encode(query))
    };
    let engine = format
        .map(|format| format!("&filter={}", format.as_str().to_ascii_lowercase()))
        .unwrap_or_default();
    format!(
        "{HF_API}?{search}filter={}{engine}&sort={}&direction=-1&limit={SEARCH_LIMIT}",
        encode(AUDIO_TASKS),
        hub_sort(sort)
    )
}

/// Audio repositories on Hugging Face, which the app lists without running them.
fn audio_hits(
    client: &dyn Downloader,
    request: &SearchRequest,
    recommend: bool,
    staff: &std::collections::HashSet<String>,
) -> Result<Vec<SearchHit>> {
    let query = if recommend { "" } else { request.query.trim() };
    let format = request
        .format
        .filter(|format| matches!(format, ModelFormat::Gguf | ModelFormat::Mlx));
    let models = listed(
        client,
        audio_search_url(query, format, request.sort.as_deref()),
        request,
        true,
    )?;
    Ok(models
        .iter()
        .filter_map(|model| {
            let repo = model.id.as_deref()?;
            if validate_repo(repo).is_err() || !allowed(model, repo, request) {
                return None;
            }
            let tagged = |name: &str| model.tags.iter().any(|tag| tag.eq_ignore_ascii_case(name));
            let engine = format.unwrap_or(if tagged("mlx") {
                ModelFormat::Mlx
            } else {
                ModelFormat::Gguf
            });
            let mut hit = hit_from(
                repo,
                model,
                engine,
                Vec::new(),
                "",
                staff,
                model.downloads,
                model.likes,
            );
            hit.capabilities.push("audio".into());
            Some(ranked(hit, model, request))
        })
        .take(SEARCH_LIMIT)
        .collect())
}

fn append_task_hits(
    client: &dyn Downloader,
    hits: &mut Vec<SearchHit>,
    query: &str,
    recommend: bool,
    request: &SearchRequest,
    staff: &std::collections::HashSet<String>,
    filter: &str,
) {
    let url = if recommend {
        recommend_url(filter, request.sort.as_deref())
    } else {
        task_search_url(query, filter)
    };
    let Ok(models) = listed(client, url, request, true) else {
        return;
    };
    let mut added = 0;
    let mut tried = 0;
    for model in models {
        let Some(repo) = model.id.clone() else {
            continue;
        };
        if let Some(existing) = hits.iter_mut().find(|hit| hit.repo == repo) {
            stamp_task(existing);
            continue;
        }
        if wide(request) {
            if !allowed(&model, &repo, request) {
                continue;
            }
            tried += 1;
            if tried > INSPECT_LIMIT {
                break;
            }
        }
        let Ok(mut hit) = inspect_listed(client, &repo, None, &model, request, staff) else {
            continue;
        };
        if !engine_matches(&hit, request.format) {
            continue;
        }
        stamp_task(&mut hit);
        if matches_category(&hit, request.category.as_deref()) {
            hits.push(hit);
            added += 1;
        }
        if added >= SEARCH_LIMIT {
            break;
        }
    }
}

/// Image repositories listed by an Image generation search.
const IMAGE_RESULTS: usize = 24;
/// Hugging Face tags of image repositories, and how many of each to consider.
const IMAGE_TAGS: [(&str, usize); 4] = [
    ("text-to-image", 200),
    ("image-to-image", 60),
    ("image-generation", 60),
    ("stable-diffusion.cpp", 60),
];
pub(crate) fn search_workers() -> usize {
    std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4))
}

fn image_search_url(query: &str, tag: &str, sort: Option<&str>, limit: usize) -> String {
    let search = if query.is_empty() {
        String::new()
    } else {
        format!("search={}&", encode(query))
    };
    let fields: String = [
        "author",
        "downloads",
        "gated",
        "lastModified",
        "likes",
        "pipeline_tag",
        "private",
        "tags",
    ]
    .iter()
    .map(|field| format!("&expand[]={field}"))
    .collect();
    format!(
        "{HF_API}?{search}filter=gguf&filter={tag}&sort={}&direction=-1&limit={limit}{fields}",
        hub_sort(sort)
    )
}

/// GGUF image repositories this app can generate with.
fn image_hits(
    client: &dyn Downloader,
    request: &SearchRequest,
    recommend: bool,
    staff: &std::collections::HashSet<String>,
    most: usize,
    known: &[SearchHit],
) -> Result<Vec<SearchHit>> {
    // MLX bundles found here lack the layout mflux runs, so only GGUF image models are listed.
    if !matches!(
        request.format,
        None | Some(ModelFormat::Gguf | ModelFormat::Image)
    ) {
        return Ok(Vec::new());
    }
    let query = if recommend { "" } else { request.query.trim() };
    let sort = request.sort.as_deref();
    let scale = if most < IMAGE_RESULTS { 2 } else { 1 };
    let lists: Vec<Result<Vec<HubModel>>> = std::thread::scope(|scope| {
        IMAGE_TAGS
            .map(|(tag, limit)| {
                let url = image_search_url(query, tag, sort, limit / scale);
                scope.spawn(move || {
                    let widen = request.filters.reads_more();
                    let mut models = listed(client, url, request, widen)?;
                    models.truncate(limit / scale);
                    Ok(models)
                })
            })
            .into_iter()
            .map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    let mut seen: std::collections::HashSet<String> = known
        .iter()
        .map(|hit| hit.repo.to_ascii_lowercase())
        .collect();
    let mut models = Vec::new();
    let mut failed = Vec::new();
    for list in lists {
        match list {
            Ok(list) => {
                for model in list {
                    if let Some(repo) = model.id.clone() {
                        if seen.insert(repo.to_ascii_lowercase())
                            && image_candidate(&model, &repo, request)
                        {
                            models.push((repo, model));
                        }
                    }
                }
            }
            Err(err) => failed.push(err),
        }
    }
    if failed.len() == IMAGE_TAGS.len() {
        return Err(failed.remove(0));
    }
    if hub_filters::needs_rank(sort) {
        models.sort_by(|(_, left), (_, right)| {
            compare_rank(
                sort,
                (&left.rank(), left.id.as_deref().unwrap_or("")),
                (&right.rank(), right.id.as_deref().unwrap_or("")),
            )
        });
    } else {
        match hub_sort(sort) {
            "likes" => models.sort_by_key(|(_, model)| std::cmp::Reverse(model.likes)),
            "lastModified" => {
                models.sort_by(|(_, left), (_, right)| right.last_modified.cmp(&left.last_modified))
            }
            _ => models.sort_by_key(|(_, model)| std::cmp::Reverse(model.downloads)),
        }
    }
    let mut hits = Vec::new();
    for batch in models.chunks(search_workers()) {
        let found: Vec<Option<SearchHit>> = std::thread::scope(|scope| {
            batch
                .iter()
                .map(|(repo, model)| {
                    scope.spawn(move || {
                        image_hit(client, repo, model, staff).map(|hit| ranked(hit, model, request))
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|worker| worker.join().unwrap_or_default())
                .collect()
        });
        hits.extend(found.into_iter().flatten());
        if hits.len() >= most {
            hits.truncate(most);
            break;
        }
    }
    Ok(hits)
}

/// Whether a listed repository is worth inspecting as an image model.
fn image_candidate(model: &HubModel, repo: &str, request: &SearchRequest) -> bool {
    let draws = matches!(
        model.pipeline_tag.as_deref(),
        None | Some("" | "text-to-image" | "image-to-image")
    );
    validate_repo(repo).is_ok()
        && draws
        && is_image_model(model, repo)
        && allowed(model, repo, request)
        && !choice::unusable_image_repo(repo)
}

fn image_hit(
    client: &dyn Downloader,
    repo: &str,
    model: &HubModel,
    staff: &std::collections::HashSet<String>,
) -> Option<SearchHit> {
    let files = image_files(client, repo)?;
    let usable = choice::usable_image_files(&files, repo);
    let smallest = usable.iter().min_by_key(|item| item.size_bytes)?;
    let largest = usable.iter().max_by_key(|item| item.size_bytes)?;
    // The image runner reads one whole file, so split downloads are left out.
    if usable.iter().any(|item| !item.shards.is_empty()) {
        return None;
    }
    let base = model.tags.iter().find_map(|tag| {
        let base = tag.strip_prefix("base_model:")?;
        image_layout::runnable_family(&base.replace(['/', ':'], "-"))
    });
    let runs = |item: &Candidate| {
        let name = safe_filename(&format!("{}-{}", repo.replace('/', "--"), item.file));
        let family = image_layout::runnable_family(&name);
        if let Some(base) = base.as_deref() {
            let known = family.as_deref().unwrap_or_default();
            if !image_layout::same_parts(known, base) {
                return false;
            }
        }
        runnable_remote(
            client,
            &resolve_url(repo, &item.file),
            &name,
            family.is_some(),
        )
    };
    if !runs(smallest) && (largest == smallest || !runs(largest)) {
        return None;
    }
    let readme = client.get_text(&readme_url(repo)).unwrap_or_default();
    Some(hit_from(
        repo,
        model,
        ModelFormat::Image,
        files,
        &readme,
        staff,
        model.downloads,
        model.likes,
    ))
}

fn runnable_remote(client: &dyn Downloader, url: &str, name: &str, named: bool) -> bool {
    for length in [512 * 1024, 4 * 1024 * 1024] {
        let Ok(bytes) = client.get_prefix(url, length) else {
            return named;
        };
        if let Some(runs) = image_layout::remote_runnable(&bytes, name) {
            return runs;
        }
        if (bytes.len() as u64) < length {
            return named;
        }
    }
    false
}

fn image_files(client: &dyn Downloader, repo: &str) -> Option<Vec<SearchFile>> {
    let entries: Vec<HubTreeEntry> =
        serde_json::from_str(&client.get_text(&tree_url(repo)).ok()?).ok()?;
    let nested = entries
        .iter()
        .any(|entry| entry.kind.as_deref() == Some("directory"));
    let mut files = tree_files(entries, false);
    if nested {
        files.extend(
            all_files(client, repo)
                .unwrap_or_default()
                .into_iter()
                .filter(|file| file.filename.contains('/') && file.filename.ends_with(".gguf")),
        );
    }
    Some(files)
}

fn engine_matches(hit: &SearchHit, format: Option<ModelFormat>) -> bool {
    let engine = if has_gguf(&hit.files) {
        ModelFormat::Gguf
    } else if hit.format == ModelFormat::Embedding {
        ModelFormat::Embedding
    } else {
        ModelFormat::Mlx
    };
    match format {
        Some(ModelFormat::Gguf) => engine == ModelFormat::Gguf,
        Some(ModelFormat::Mlx) => engine == ModelFormat::Mlx,
        Some(ModelFormat::Embedding) => {
            engine == ModelFormat::Embedding
                || hit.capabilities.iter().any(|name| name == "embedding")
        }
        _ => matches!(
            engine,
            ModelFormat::Gguf | ModelFormat::Mlx | ModelFormat::Embedding
        ),
    }
}

pub fn hub_model(
    client: &dyn Downloader,
    repo: &str,
    ram_bytes: impl Into<FitBudget>,
) -> Result<ModelDetail> {
    hub_model_for(client, repo, ram_bytes, None)
}

/// A repository's detail with the download options that suit the selected task.
pub fn hub_model_for(
    client: &dyn Downloader,
    repo: &str,
    ram_bytes: impl Into<FitBudget>,
    category: Option<&str>,
) -> Result<ModelDetail> {
    validate_repo(repo)?;
    let info = model_info(client, repo)?;
    let card = category == Some(CARD);
    reject_with(&info, repo, card)?;
    let (format, files) = if card {
        (ModelFormat::Gguf, Vec::new())
    } else {
        inspect_files(client, repo, &info)?
    };
    let gated = is_gated(&info);
    let fetched = if gated {
        Ok(String::new())
    } else {
        client.get_text(&readme_url(repo))
    };
    let readme_failed = fetched
        .as_ref()
        .is_err_and(|err| !err.to_string().contains("HTTP 404"));
    let readme = fetched.unwrap_or_default();
    let staff = staff_repos(client, repo.rsplit('/').next().unwrap_or(repo));
    let hit = hit_from(
        repo,
        &info,
        format,
        files,
        &readme,
        &staff,
        info.downloads,
        info.likes,
    );
    let budget = ram_bytes.into();
    let architecture = info
        .gguf
        .as_ref()
        .and_then(|gguf| gguf.architecture.clone())
        .unwrap_or_default();
    let on_disk = if !card && hit.format == ModelFormat::Gguf && has_lazy_table(&architecture) {
        disk_backed(client, &hit, budget, category)
    } else {
        HashMap::new()
    };
    let options = if card {
        Vec::new()
    } else {
        download_options(&hit, budget, category, &on_disk)
    };
    let engine = if hit.format == ModelFormat::Embedding {
        "Embedding"
    } else if has_gguf(&hit.files) {
        "GGUF"
    } else {
        "MLX"
    };
    let formats = if card {
        info.library_name.clone().into_iter().collect()
    } else {
        vec![engine.into()]
    };
    let mut parameters = parameter_label(&info, &hit.name);
    if parameters.is_empty() && hit.rank.parameters > 0 {
        parameters = count_label(hit.rank.parameters);
    }
    let license = info
        .tags
        .iter()
        .find_map(|tag| tag.strip_prefix("license:"))
        .unwrap_or_default()
        .to_string();
    Ok(ModelDetail {
        repo: hit.repo.clone(),
        name: hit.name.clone(),
        publisher: hit.publisher.clone(),
        description: hit.description.clone(),
        downloads: hit.downloads,
        likes: hit.likes,
        updated_at: hit.updated_at.clone(),
        staff_pick: hit.staff_pick,
        formats,
        parameters,
        architecture,
        capabilities: hit.capabilities.clone(),
        options,
        projectors: hit
            .files
            .iter()
            .filter(|file| {
                let name = file.filename.to_ascii_lowercase();
                name.ends_with(".gguf") && name.contains("mmproj")
            })
            .cloned()
            .collect(),
        readme,
        readme_failed,
        created_at: hit.rank.created.clone(),
        license,
        task: info.pipeline_tag.clone().unwrap_or_default(),
    })
}

pub fn download_hub_model(
    paths: &AppPaths,
    client: &dyn Downloader,
    repo: &str,
    file: Option<&str>,
) -> Result<InstalledModel> {
    download_hub_model_with(paths, client, repo, file, None)
}

pub fn download_hub_model_with(
    paths: &AppPaths,
    client: &dyn Downloader,
    repo: &str,
    file: Option<&str>,
    control: Option<&DownloadControl>,
) -> Result<InstalledModel> {
    let spec = hub_spec(client, repo, file)?;
    let installed = download_spec_with(paths, client, &spec, control)?;
    if installed.format == ModelFormat::Gguf {
        match add_vision_files(client, &installed, control) {
            Err(err) if crate::fetch::download_interrupted(&err) => return Err(err),
            // The chat model still works without its projector.
            _ => {}
        }
    }
    Ok(installed)
}

const PROCESSOR_FILES: [&str; 5] = [
    "preprocessor_config.json",
    "processor_config.json",
    "processor.json",
    "video_preprocessor_config.json",
    "chat_template.json",
];

/// Adds the files a downloaded chat model needs to read images.
pub fn add_vision_files(
    client: &dyn Downloader,
    model: &InstalledModel,
    control: Option<&DownloadControl>,
) -> Result<()> {
    let Some(rest) = model
        .id
        .strip_prefix("hf:gguf:")
        .or_else(|| model.id.strip_prefix("hf:mlx:"))
        .or_else(|| model.id.strip_prefix("local:gguf:"))
        .or_else(|| model.id.strip_prefix("local:mlx:"))
    else {
        return Ok(());
    };
    let (repo, file) = rest.split_once(':').unwrap_or((rest, ""));
    validate_repo(repo)?;
    if model.format == ModelFormat::Mlx {
        let missing: Vec<&str> = PROCESSOR_FILES
            .into_iter()
            .filter(|name| !model.path.join(name).exists())
            .collect();
        if missing.len() < PROCESSOR_FILES.len() - 1 {
            return Ok(());
        }
        let listed = if file.is_empty() {
            repo_files(client, repo)?
        } else {
            all_files(client, repo)?
        };
        for name in missing {
            let remote = if file.is_empty() {
                name.to_string()
            } else {
                format!("{file}/{name}")
            };
            if listed
                .iter()
                .any(|item| item.filename == remote && item.size_bytes > 0)
            {
                client.download_with(
                    &resolve_url(repo, &remote),
                    &model.path.join(name),
                    control,
                )?;
            }
        }
        return Ok(());
    }
    if crate::model_runtime::gguf_projector(model).is_some() {
        return Ok(());
    }
    let projectors: Vec<SearchFile> = repo_files(client, repo)?
        .into_iter()
        .filter(|item| is_projector(&item.filename))
        .collect();
    let Some(chosen) = preferred_projector(&projectors) else {
        return Ok(());
    };
    let info = model_info(client, repo)?;
    if !capabilities(&info, repo)
        .iter()
        .any(|name| name == "vision")
    {
        return Ok(());
    }
    let name = chosen
        .filename
        .rsplit('/')
        .next()
        .unwrap_or(&chosen.filename);
    let dest = crate::model_runtime::projector_dir(&model.path).join(name);
    std::fs::create_dir_all(dest.parent().unwrap_or(&model.path))?;
    crate::fetch::adopt_legacy_part(&dest);
    if let Some(control) = control {
        control.check()?;
        control.set_total(model.size_bytes.saturating_add(chosen.size_bytes));
        if crate::fetch::saved_bytes(&dest) > 0 && control.resume_info().is_none() {
            control.note_kept(model.size_bytes);
        }
        control.expect_resume(&dest);
    }
    client.download_with(&resolve_url(repo, &chosen.filename), &dest, control)?;
    Ok(())
}

fn is_projector(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.ends_with(".gguf") && name.contains("mmproj")
}

fn preferred_projector(projectors: &[SearchFile]) -> Option<&SearchFile> {
    ["f16", "q8_0", "bf16"]
        .iter()
        .find_map(|quant| {
            projectors.iter().find(|item| {
                let name = item.filename.to_ascii_lowercase();
                name.contains(quant) && (*quant != "f16" || !name.contains("bf16"))
            })
        })
        .or(projectors.first())
}

/// Every file in a public repository, including files inside subfolders.
pub fn hub_files(client: &dyn Downloader, repo: &str) -> Result<Vec<SearchFile>> {
    validate_repo(repo)?;
    let info = model_info(client, repo)?;
    reject_restricted(&info, repo)?;
    all_files(client, repo)
}

fn all_files(client: &dyn Downloader, repo: &str) -> Result<Vec<SearchFile>> {
    let entries: Vec<HubTreeEntry> =
        serde_json::from_str(&client.get_text(&tree_url_recursive(repo))?)?;
    Ok(entries
        .into_iter()
        .filter(|entry| entry.kind.as_deref() != Some("directory"))
        .filter_map(|entry| {
            let filename = entry.path?;
            if filename.contains("..") || filename.starts_with('/') {
                return None;
            }
            Some(SearchFile {
                filename,
                size_bytes: entry.size,
            })
        })
        .collect())
}

fn nested_spec(client: &dyn Downloader, repo: &str, file: &str) -> Result<ModelSpec> {
    let info = model_info(client, repo)?;
    reject_restricted(&info, repo)?;
    let files = all_files(client, repo)?;
    let file = file.trim_matches('/');
    let chosen = files
        .iter()
        .find(|item| item.filename == file)
        .ok_or_else(|| Error::msg(format!("{file} is not in {repo}")))?;
    let image = is_image_model(&info, repo);
    if file.ends_with(".gguf") {
        let hit = hit_from(
            repo,
            &info,
            ModelFormat::Gguf,
            if shard_of(file).is_some() {
                files.clone()
            } else {
                vec![chosen.clone()]
            },
            "",
            &std::collections::HashSet::new(),
            0,
            0,
        );
        return if image {
            image_spec(&hit, Some(file))
        } else {
            gguf_spec(&hit, Some(file))
        };
    }
    let folder = file
        .rsplit_once('/')
        .map(|(folder, _)| folder)
        .unwrap_or("");
    let prefix = format!("{folder}/");
    let inside: Vec<SearchFile> = files
        .iter()
        .filter_map(|item| {
            let name = item.filename.strip_prefix(&prefix)?;
            (!name.contains('/')).then(|| SearchFile {
                filename: name.to_string(),
                size_bytes: item.size_bytes,
            })
        })
        .collect();
    let format = if image {
        ModelFormat::Image
    } else {
        ModelFormat::Mlx
    };
    let hit = hit_from(
        repo,
        &info,
        format,
        inside,
        "",
        &std::collections::HashSet::new(),
        0,
        0,
    );
    let mut spec = mlx_spec(&hit, format)?;
    spec.id = format!(
        "hf:{}:{repo}:{folder}",
        format.as_str().to_ascii_lowercase()
    );
    spec.name = format!("{repo} {folder}");
    spec.url = resolve_url(repo, folder);
    spec.filename = safe_filename(&format!("{}-{folder}", repo.replace('/', "--")));
    Ok(spec)
}

pub fn hub_spec(client: &dyn Downloader, repo: &str, file: Option<&str>) -> Result<ModelSpec> {
    validate_repo(repo)?;
    if let Some(nested) = file.filter(|name| name.contains('/')) {
        return nested_spec(client, repo, nested);
    }
    let hit = inspect_repo(client, repo, None, 0, 0, &std::collections::HashSet::new())?;
    match hit.format {
        ModelFormat::Gguf => gguf_spec(&hit, file),
        ModelFormat::Mlx => mlx_spec(&hit, ModelFormat::Mlx),
        ModelFormat::Image => image_spec(&hit, file),
        ModelFormat::Embedding => embedding_spec(&hit),
        ModelFormat::Audio | ModelFormat::Vision => Err(Error::Unsupported(format!(
            "{repo} search currently covers GGUF, MLX, and embedding models"
        ))),
    }
}

fn inspect_repo(
    client: &dyn Downloader,
    repo: &str,
    expected: Option<ModelFormat>,
    downloads: u64,
    likes: u64,
    staff: &std::collections::HashSet<String>,
) -> Result<SearchHit> {
    inspect_with(client, repo, expected, downloads, likes, staff, false)
}

fn inspect_with(
    client: &dyn Downloader,
    repo: &str,
    expected: Option<ModelFormat>,
    downloads: u64,
    likes: u64,
    staff: &std::collections::HashSet<String>,
    gated: bool,
) -> Result<SearchHit> {
    validate_repo(repo)?;
    let info = model_info(client, repo)?;
    reject_with(&info, repo, gated)?;
    let (format, files) = inspect_files(client, repo, &info)?;
    if let Some(expected) = expected {
        let engine = if has_gguf(&files) {
            ModelFormat::Gguf
        } else if format == ModelFormat::Embedding {
            ModelFormat::Embedding
        } else {
            ModelFormat::Mlx
        };
        if format != expected && engine != expected {
            return Err(Error::Unsupported(format!(
                "{repo} is not a {} model",
                expected.as_str()
            )));
        }
    }
    let readme = client.get_text(&readme_url(repo)).unwrap_or_default();
    Ok(hit_from(
        repo, &info, format, files, &readme, staff, downloads, likes,
    ))
}

fn model_info(client: &dyn Downloader, repo: &str) -> Result<HubModel> {
    Ok(serde_json::from_str(&client.get_text(&model_url(repo))?)?)
}

fn hit_from(
    repo: &str,
    info: &HubModel,
    format: ModelFormat,
    files: Vec<SearchFile>,
    readme: &str,
    staff: &std::collections::HashSet<String>,
    downloads: u64,
    likes: u64,
) -> SearchHit {
    let name = repo.rsplit('/').next().unwrap_or(repo).to_string();
    let publisher = info
        .author
        .clone()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| repo.split('/').next().unwrap_or(repo).to_string());
    SearchHit {
        repo: repo.to_string(),
        name,
        publisher,
        description: short_description(readme, info),
        format,
        downloads: if downloads == 0 {
            info.downloads
        } else {
            downloads
        },
        likes: if likes == 0 { info.likes } else { likes },
        updated_at: info.last_modified.clone().unwrap_or_default(),
        staff_pick: is_staff_pick(repo, info, staff),
        capabilities: capabilities(info, repo),
        files,
        rank: info.rank(),
    }
}

fn repo_files(client: &dyn Downloader, repo: &str) -> Result<Vec<SearchFile>> {
    read_tree(client, &tree_url(repo), false)
}

fn repo_files_recursive(client: &dyn Downloader, repo: &str) -> Result<Vec<SearchFile>> {
    read_tree(client, &tree_url_recursive(repo), true)
}

fn read_tree(client: &dyn Downloader, url: &str, keep_nested: bool) -> Result<Vec<SearchFile>> {
    let entries: Vec<HubTreeEntry> = serde_json::from_str(&client.get_text(url)?)?;
    Ok(tree_files(entries, keep_nested))
}

fn tree_files(entries: Vec<HubTreeEntry>, keep_nested: bool) -> Vec<SearchFile> {
    entries
        .into_iter()
        .filter(|entry| entry.kind.as_deref() != Some("directory"))
        .filter_map(|entry| {
            let filename = entry.path?;
            if filename.contains("..") || (!keep_nested && filename.contains('/')) {
                return None;
            }
            if keep_nested && filename.contains('/') && filename != "onnx/model.onnx" {
                return None;
            }
            Some(SearchFile {
                filename,
                size_bytes: entry.size,
            })
        })
        .collect()
}

fn inspect_files(
    client: &dyn Downloader,
    repo: &str,
    info: &HubModel,
) -> Result<(ModelFormat, Vec<SearchFile>)> {
    let entries: Vec<HubTreeEntry> = serde_json::from_str(&client.get_text(&tree_url(repo))?)?;
    let folders = entries
        .iter()
        .any(|entry| entry.kind.as_deref() == Some("directory"));
    let mut files = tree_files(entries, false);
    let gguf_repo = files.iter().any(|file| file.filename.ends_with(".gguf"))
        || info.tags.iter().any(|tag| tag.eq_ignore_ascii_case("gguf"))
        || repo.to_ascii_lowercase().contains("gguf");
    if folders && gguf_repo && engine_format(info, &files) != Some(ModelFormat::Mlx) {
        files.extend(
            all_files(client, repo)
                .unwrap_or_default()
                .into_iter()
                .filter(|file| file.filename.contains('/') && file.filename.ends_with(".gguf")),
        );
    }
    if let Some(format) = detect_format(info, &files, repo) {
        return Ok((format, files));
    }
    let nested = repo_files_recursive(client, repo).unwrap_or_else(|_| files.clone());
    if let Some(format) = detect_embedding(info, &nested, repo) {
        return Ok((format, nested));
    }
    Err(Error::Unsupported(format!(
        "{repo} is not a public GGUF, MLX, or embedding model"
    )))
}

fn detect_embedding(info: &HubModel, files: &[SearchFile], repo: &str) -> Option<ModelFormat> {
    if !is_embedding_model(info, repo) {
        return None;
    }
    let has_config = files.iter().any(|file| file.filename == "config.json");
    let has_tokenizer = files.iter().any(|file| {
        file.filename == "tokenizer.json" || file.filename == "sentencepiece.bpe.model"
    });
    let has_weights = files
        .iter()
        .any(|file| file.filename == "model.safetensors" || file.filename == "onnx/model.onnx");
    if has_config && has_tokenizer && has_weights {
        Some(ModelFormat::Embedding)
    } else {
        None
    }
}

fn detect_format(info: &HubModel, files: &[SearchFile], repo: &str) -> Option<ModelFormat> {
    let engine = engine_format(info, files)?;
    if is_image_model(info, repo) {
        Some(ModelFormat::Image)
    } else {
        Some(engine)
    }
}

fn engine_format(info: &HubModel, files: &[SearchFile]) -> Option<ModelFormat> {
    if has_gguf(files) {
        return Some(ModelFormat::Gguf);
    }
    let tagged_mlx = info.tags.iter().any(|tag| tag.eq_ignore_ascii_case("mlx"))
        || info
            .library_name
            .as_deref()
            .is_some_and(|name| name.eq_ignore_ascii_case("mlx"));
    let has_weights = files
        .iter()
        .any(|file| file.filename.ends_with(".safetensors"));
    let has_config = files.iter().any(|file| file.filename == "config.json");
    if tagged_mlx && has_weights && has_config {
        Some(ModelFormat::Mlx)
    } else {
        None
    }
}

fn model_blob(info: &HubModel) -> String {
    format!(
        "{} {}",
        info.pipeline_tag.clone().unwrap_or_default(),
        info.tags.join(" ")
    )
    .to_ascii_lowercase()
}

fn is_image_model(info: &HubModel, repo: &str) -> bool {
    let editing = info.pipeline_tag.as_deref() == Some("image-to-image")
        && image_layout::runnable_family(&repo.replace('/', "-")).is_some();
    let blob = format!("{} {}", model_blob(info), repo).to_ascii_lowercase();
    editing
        || [
            "text-to-image",
            "image-generation",
            "stable-diffusion",
            "stable-diffusion.cpp",
            "sd.cpp",
            "sd-turbo",
            "sdxl",
        ]
        .iter()
        .any(|marker| blob.contains(marker))
}

fn is_embedding_model(info: &HubModel, repo: &str) -> bool {
    let blob = format!("{} {}", model_blob(info), repo).to_ascii_lowercase();
    blob.contains("feature-extraction")
        || blob.contains("sentence-similarity")
        || blob.contains("embeddings")
        || blob.contains("bge-")
        || blob.contains("e5-")
        || blob.contains("/gte-")
        || blob.contains("minilm")
}

fn stamp_task(hit: &mut SearchHit) {
    hit.capabilities.retain(|name| name == "embedding");
    if !hit.capabilities.iter().any(|name| name == "embedding") {
        hit.capabilities.push("embedding".into());
    }
}

fn gguf_spec(hit: &SearchHit, file: Option<&str>) -> Result<ModelSpec> {
    let chosen = match file {
        Some(name) => hit
            .files
            .iter()
            .find(|item| item.filename == name)
            .ok_or_else(|| Error::msg(format!("{name} is not in {}", hit.repo)))?,
        None => default_gguf(
            &hit.files,
            &hit.repo,
            choice::task_for(hit, None).unwrap_or(Task::Chat),
        )?,
    };
    if !chosen.filename.ends_with(".gguf") {
        return Err(Error::msg("GGUF download needs a .gguf file"));
    }
    if ple_table_filename(&chosen.filename) {
        return Err(Error::msg("this file is a PLE table, not a chat model"));
    }
    if let Some((stem, _, _)) = shard_of(&chosen.filename) {
        let split = candidates(&hit.files, &hit.repo)
            .into_iter()
            .find(|item| item.shards.contains(&chosen.filename))
            .ok_or_else(|| {
                Error::msg(format!("{} is missing part of this split model", hit.repo))
            })?;
        return Ok(split_spec(hit, stem, split));
    }
    Ok(ModelSpec {
        id: format!("hf:gguf:{}:{}", hit.repo, chosen.filename),
        name: format!("{} {}", hit.repo, chosen.filename),
        format: ModelFormat::Gguf,
        url: resolve_url(&hit.repo, &chosen.filename),
        filename: safe_filename(&format!(
            "{}-{}",
            hit.repo.replace('/', "--"),
            chosen.filename
        )),
        files: Vec::new(),
        size_bytes: chosen.size_bytes,
        smoke: false,
    })
}

/// Keeps every shard of a split model together in one folder.
fn split_spec(hit: &SearchHit, stem: &str, split: Candidate) -> ModelSpec {
    let url = match stem.rsplit_once('/') {
        Some((folder, _)) => resolve_url(&hit.repo, folder),
        None => format!("{HF_RESOLVE}/{}/resolve/main", encode_repo(&hit.repo)),
    };
    ModelSpec {
        id: format!("hf:gguf:{}:{}", hit.repo, split.file),
        name: format!("{} {stem}", hit.repo),
        format: ModelFormat::Gguf,
        url,
        filename: safe_filename(&format!("{}-{stem}", hit.repo.replace('/', "--"))),
        files: split
            .shards
            .iter()
            .map(|shard| shard.rsplit('/').next().unwrap_or(shard).to_string())
            .collect(),
        size_bytes: split.size_bytes,
        smoke: false,
    }
}

fn image_spec(hit: &SearchHit, file: Option<&str>) -> Result<ModelSpec> {
    if has_gguf(&hit.files) {
        let mut spec = gguf_spec(hit, file)?;
        spec.format = ModelFormat::Image;
        let named = if spec.is_directory() {
            spec.id
                .splitn(4, ':')
                .nth(3)
                .unwrap_or(&spec.filename)
                .to_string()
        } else {
            spec.filename.clone()
        };
        spec.id = format!("hf:image:{}:{named}", hit.repo);
        return Ok(spec);
    }
    mlx_spec(hit, ModelFormat::Image)
}

fn embedding_file(name: &str) -> bool {
    matches!(
        name,
        "config.json"
            | "tokenizer.json"
            | "tokenizer_config.json"
            | "special_tokens_map.json"
            | "sentencepiece.bpe.model"
            | "model.safetensors"
            | "onnx/model.onnx"
    )
}

fn embedding_spec(hit: &SearchHit) -> Result<ModelSpec> {
    let prefer_onnx = hit
        .files
        .iter()
        .any(|file| file.filename == "onnx/model.onnx");
    let files: Vec<String> = hit
        .files
        .iter()
        .filter(|file| embedding_file(&file.filename))
        .filter(|file| !(prefer_onnx && file.filename == "model.safetensors"))
        .map(|file| file.filename.clone())
        .collect();
    if !files.iter().any(|name| name == "config.json")
        || !files
            .iter()
            .any(|name| name == "tokenizer.json" || name == "sentencepiece.bpe.model")
        || !files
            .iter()
            .any(|name| name == "onnx/model.onnx" || name == "model.safetensors")
    {
        return Err(Error::msg(format!(
            "{} is missing embedding config, tokenizer, or weights",
            hit.repo
        )));
    }
    let size_bytes = hit
        .files
        .iter()
        .filter(|file| files.iter().any(|name| name == &file.filename))
        .map(|file| file.size_bytes)
        .sum();
    Ok(ModelSpec {
        id: format!("hf:embed:{}", hit.repo),
        name: hit.repo.clone(),
        format: ModelFormat::Embedding,
        url: format!("{HF_RESOLVE}/{}/resolve/main", hit.repo),
        filename: safe_filename(&hit.repo.replace('/', "--")),
        files,
        size_bytes,
        smoke: false,
    })
}

fn mlx_spec(hit: &SearchHit, format: ModelFormat) -> Result<ModelSpec> {
    let files: Vec<String> = hit
        .files
        .iter()
        .filter(|file| mlx_file(&file.filename))
        .map(|file| file.filename.clone())
        .collect();
    if !files.iter().any(|name| name == "config.json")
        || !files.iter().any(|name| name.ends_with(".safetensors"))
    {
        return Err(Error::msg(format!(
            "{} is missing MLX config or weights",
            hit.repo
        )));
    }
    let size_bytes = hit
        .files
        .iter()
        .filter(|file| mlx_file(&file.filename))
        .map(|file| file.size_bytes)
        .sum();
    Ok(ModelSpec {
        id: format!("hf:mlx:{}", hit.repo),
        name: hit.repo.clone(),
        format,
        url: format!("{HF_RESOLVE}/{}/resolve/main", hit.repo),
        filename: safe_filename(&hit.repo.replace('/', "--")),
        files,
        size_bytes,
        smoke: false,
    })
}

pub fn pick_gguf_file(files: &[SearchFile]) -> Result<&SearchFile> {
    default_gguf(files, "", Task::Chat)
}

/// The model file chosen when no file is named and this computer's memory is not given.
fn default_gguf<'a>(files: &'a [SearchFile], repo: &str, task: Task) -> Result<&'a SearchFile> {
    let found = if task == Task::Image {
        choice::usable_image_files(files, repo)
    } else {
        candidates(files, repo)
            .into_iter()
            .filter(|item| choice::fits_task(item, task, repo))
            .collect()
    };
    let models: Vec<DownloadOption> = found
        .into_iter()
        .map(|item| gguf_option(item, "unknown".into()))
        .collect();
    choice::default_index(&models)
        .and_then(|index| {
            files
                .iter()
                .find(|file| file.filename == models[index].label)
        })
        .ok_or_else(|| Error::msg("no GGUF files were found"))
}

fn has_gguf(files: &[SearchFile]) -> bool {
    files
        .iter()
        .any(|file| file.filename.ends_with(".gguf") && !ple_table_filename(&file.filename))
}

pub(crate) fn ple_table_filename(filename: &str) -> bool {
    let name = filename.to_ascii_lowercase();
    name.contains("-ple-") || name.contains("_ple_") || name.starts_with("ple-")
}

fn mlx_file(name: &str) -> bool {
    matches!(
        name,
        "config.json"
            | "generation_config.json"
            | "tokenizer.json"
            | "tokenizer_config.json"
            | "tokenizer.model"
            | "special_tokens_map.json"
            | "vocab.json"
            | "merges.txt"
            | "added_tokens.json"
            | "chat_template.jinja"
            | "model.safetensors.index.json"
    ) || PROCESSOR_FILES.contains(&name)
        || name.ends_with(".safetensors")
}

fn reject_restricted(info: &HubModel, repo: &str) -> Result<()> {
    reject_with(info, repo, false)
}

fn is_gated(info: &HubModel) -> bool {
    match &info.gated {
        serde_json::Value::Bool(true) => true,
        serde_json::Value::String(value) => value != "false" && !value.is_empty(),
        _ => false,
    }
}

fn reject_with(info: &HubModel, repo: &str, allow_gated: bool) -> Result<()> {
    if info.private {
        return Err(Error::Unsupported(format!("{repo} is private")));
    }
    if is_gated(info) && !allow_gated {
        return Err(Error::Unsupported(format!(
            "{repo} is gated and needs a Hugging Face key"
        )));
    }
    Ok(())
}

fn search_url(query: &str, format: ModelFormat) -> String {
    format!(
        "{HF_API}?search={}&limit={SEARCH_LIMIT}&filter={}&full=true",
        encode(query),
        format.as_str().to_ascii_lowercase()
    )
}

fn recommend_url(filter: &str, sort: Option<&str>) -> String {
    let sort = hub_sort(sort);
    format!(
        "{HF_API}?sort={sort}&direction=-1&limit={SEARCH_LIMIT}&filter={}&full=true",
        encode(&filter.to_ascii_lowercase())
    )
}

fn task_search_url(query: &str, filter: &str) -> String {
    format!(
        "{HF_API}?search={}&limit={SEARCH_LIMIT}&filter={}&full=true",
        encode(query),
        encode(filter)
    )
}

fn staff_url(query: &str) -> String {
    format!(
        "{HF_API}?author={STAFF_AUTHOR}&search={}&limit=50&full=true",
        encode(query)
    )
}

fn readme_url(repo: &str) -> String {
    format!("{HF_RESOLVE}/{}/resolve/main/README.md", encode_repo(repo))
}

fn staff_repos(client: &dyn Downloader, query: &str) -> std::collections::HashSet<String> {
    let Ok(body) = client.get_text(&staff_url(query)) else {
        return std::collections::HashSet::new();
    };
    let Ok(models) = serde_json::from_str::<Vec<HubModel>>(&body) else {
        return std::collections::HashSet::new();
    };
    models.into_iter().filter_map(|model| model.id).collect()
}

fn is_staff_pick(repo: &str, info: &HubModel, staff: &std::collections::HashSet<String>) -> bool {
    if repo.starts_with(&format!("{STAFF_AUTHOR}/")) || staff.contains(repo) {
        return true;
    }
    info.tags.iter().any(|tag| {
        tag.strip_prefix("base_model:").is_some_and(|base| {
            staff
                .iter()
                .any(|item| item.ends_with(base.rsplit('/').next().unwrap_or(base)))
        })
    })
}

fn short_description(readme: &str, info: &HubModel) -> String {
    model_summary(readme).unwrap_or_else(|| info.pipeline_tag.clone().unwrap_or_default())
}

fn count_label(total: u64) -> String {
    let billions = total as f64 / 1_000_000_000.0;
    if billions >= 1.0 {
        format!("{billions:.1}B")
    } else {
        format!("{:.0}M", total as f64 / 1_000_000.0)
    }
}

fn parameter_label(info: &HubModel, name: &str) -> String {
    if let Some(total) = info
        .gguf
        .as_ref()
        .map(|gguf| gguf.total)
        .filter(|total| *total > 0)
    {
        return count_label(total);
    }
    let upper = name.to_ascii_uppercase();
    for token in upper.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.') {
        if let Some(number) = token.strip_suffix('B') {
            if number.chars().all(|ch| ch.is_ascii_digit() || ch == '.') && !number.is_empty() {
                return format!("{number}B");
            }
        }
    }
    String::new()
}

fn capabilities(info: &HubModel, repo: &str) -> Vec<String> {
    let name = repo.rsplit('/').next().unwrap_or(repo).to_ascii_lowercase();
    let tags = model_blob(info);
    let mut found = Vec::new();
    if is_image_model(info, repo) {
        found.push("image_generation".into());
        return found;
    }
    if is_embedding_model(info, repo) {
        found.push("embedding".into());
        return found;
    }
    if tags.contains("image-text-to-text")
        || tags.contains("image-to-text")
        || info
            .tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("vision"))
        || name.contains("vision")
        || name.contains("-vl")
        || name.contains("vl-")
    {
        found.push("vision".into());
    }
    let template = info
        .gguf
        .as_ref()
        .and_then(|gguf| gguf.chat_template.clone())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if info.tags.iter().any(|tag| {
        let tag = tag.to_ascii_lowercase();
        tag == "tools" || tag.contains("function-call") || tag.contains("tool-use")
    }) || name.contains("tool")
        || name.contains("function-call")
        || template.contains("tools")
    {
        found.push("tools".into());
    }
    if tags.contains("reasoning")
        || name.contains("reason")
        || name
            .split(|ch: char| !ch.is_ascii_alphanumeric())
            .any(|token| token == "r1")
    {
        found.push("reasoning".into());
    }
    found
}

fn category_matches_files(hit: &SearchHit, category: Option<&str>) -> bool {
    if !category_matches(hit, category) {
        return false;
    }
    let Some(task) = choice::task_for(hit, category) else {
        return true;
    };
    if hit.format == ModelFormat::Embedding || !has_gguf(&hit.files) {
        return !matches!(task, Task::Lora | Task::Projector);
    }
    candidates(&hit.files, &hit.repo)
        .iter()
        .any(|item| choice::fits_task(item, task, &hit.repo))
}

pub(crate) fn category_matches(hit: &SearchHit, category: Option<&str>) -> bool {
    let Some(category) = category
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "all")
    else {
        return true;
    };
    let blob = format!("{} {} {}", hit.name, hit.description, hit.repo).to_ascii_lowercase();
    match category {
        "chat" | "text" => {
            hit.format != ModelFormat::Image
                && !hit.capabilities.iter().any(|name| name == "embedding")
        }
        "vision" | "image" => hit.capabilities.iter().any(|name| name == "vision"),
        "tools" => hit.capabilities.iter().any(|name| name == "tools"),
        "reasoning" => {
            hit.capabilities.iter().any(|name| name == "reasoning") || blob.contains("reason")
        }
        "image_generation" => {
            hit.format == ModelFormat::Image
                || hit
                    .capabilities
                    .iter()
                    .any(|name| name == "image_generation")
        }
        "embedding" => hit.capabilities.iter().any(|name| name == "embedding"),
        "guard" => {
            matches!(hit.format, ModelFormat::Gguf | ModelFormat::Mlx)
                && !hit.capabilities.iter().any(|name| name == "embedding")
                && looks_like_guard(&hit.repo)
        }
        _ => true,
    }
}

fn gguf_option(item: Candidate, fit: String) -> DownloadOption {
    DownloadOption {
        quant: quant_name(&item.file),
        label: item.file.clone(),
        file: Some(item.file),
        format: ModelFormat::Gguf,
        size_bytes: item.size_bytes,
        recommended: false,
        fit,
    }
}

fn gguf_candidates(hit: &SearchHit, task: Task) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = if task == Task::Image {
        choice::usable_image_files(&hit.files, &hit.repo)
    } else {
        candidates(&hit.files, &hit.repo)
            .into_iter()
            .filter(|item| choice::fits_task(item, task, &hit.repo))
            .collect()
    };
    found.sort_by_key(|item| item.size_bytes);
    found
}

/// The vision projector loaded beside a GGUF model for the Vision task.
fn projector_bytes(hit: &SearchHit, task: Task) -> u64 {
    if task != Task::Vision {
        return 0;
    }
    let projectors: Vec<SearchFile> = hit
        .files
        .iter()
        .filter(|file| !file.filename.contains('/') && is_projector(&file.filename))
        .cloned()
        .collect();
    preferred_projector(&projectors).map_or(0, |file| file.size_bytes)
}

const PROBE_LIMIT: usize = 24;

/// Measures the disk-backed embedding table of candidates too large to fit whole.
fn disk_backed(
    client: &dyn Downloader,
    hit: &SearchHit,
    budget: FitBudget,
    category: Option<&str>,
) -> HashMap<String, u64> {
    let Some(task) = choice::task_for(hit, category) else {
        return HashMap::new();
    };
    if !matches!(
        task,
        Task::Chat | Task::Vision | Task::Tools | Task::Reasoning
    ) {
        return HashMap::new();
    }
    let extra = projector_bytes(hit, task);
    let wanted: Vec<Candidate> = gguf_candidates(hit, task)
        .into_iter()
        .filter(|item| budget.worth_probing(item.size_bytes.saturating_add(extra), task))
        .take(PROBE_LIMIT)
        .collect();
    let chunk = wanted.len().div_ceil(search_workers()).max(1);
    std::thread::scope(|scope| {
        let workers: Vec<_> = wanted
            .chunks(chunk)
            .map(|batch| {
                scope.spawn(move || {
                    batch
                        .iter()
                        .map(|item| {
                            let names = if item.shards.is_empty() {
                                std::slice::from_ref(&item.file)
                            } else {
                                &item.shards[..]
                            };
                            let files: Vec<(String, u64)> = names
                                .iter()
                                .map(|name| {
                                    let size = hit
                                        .files
                                        .iter()
                                        .find(|file| &file.filename == name)
                                        .map_or(item.size_bytes, |file| file.size_bytes);
                                    (resolve_url(&hit.repo, name), size)
                                })
                                .collect();
                            (item.file.clone(), remote_lazy_bytes(client, &files))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap_or_default())
            .collect()
    })
}

fn download_options(
    hit: &SearchHit,
    budget: FitBudget,
    category: Option<&str>,
    on_disk: &HashMap<String, u64>,
) -> Vec<DownloadOption> {
    let Some(task) = choice::task_for(hit, category) else {
        return Vec::new();
    };
    let mut options = Vec::new();
    if hit.format == ModelFormat::Gguf || (hit.format == ModelFormat::Image && has_gguf(&hit.files))
    {
        let extra = projector_bytes(hit, task);
        options.extend(gguf_candidates(hit, task).into_iter().map(|item| {
            let held = item
                .size_bytes
                .saturating_sub(on_disk.get(&item.file).copied().unwrap_or(0));
            let weights = if held == 0 {
                0
            } else {
                held.saturating_add(extra)
            };
            gguf_option(item, budget.label(weights, task))
        }));
    } else if !matches!(task, Task::Lora | Task::Projector) && !adapter_bundle(hit) {
        let spec = match hit.format {
            ModelFormat::Embedding => embedding_spec(hit),
            format => mlx_spec(hit, format),
        };
        let size_bytes = spec
            .map(|spec| spec.size_bytes)
            .unwrap_or_else(|_| hit.files.iter().map(|file| file.size_bytes).sum());
        options.push(DownloadOption {
            file: None,
            label: hit.name.clone(),
            quant: quant_name(&hit.name),
            format: hit.format,
            size_bytes,
            recommended: false,
            fit: budget.label(size_bytes, task),
        });
    }
    if category.map(str::trim) == Some("guard") && !category_matches(hit, Some("guard")) {
        return Vec::new();
    }
    options.retain(|option| option.fit != "too_large");
    if let Some(index) = choice::recommended_index(&options, task) {
        options[index].recommended = true;
    }
    options
}

/// A repository bundle that holds only an adapter's weights.
fn adapter_bundle(hit: &SearchHit) -> bool {
    let mut weights = hit
        .files
        .iter()
        .filter(|file| file.filename.ends_with(".safetensors"))
        .peekable();
    weights.peek().is_some()
        && weights.all(|file| {
            let name = file.filename.to_ascii_lowercase();
            name.starts_with("adapter") || name.contains("lora")
        })
}

fn compare_rank(
    sort: Option<&str>,
    (left, left_id): (&Rank, &str),
    (right, right_id): (&Rank, &str),
) -> std::cmp::Ordering {
    match sort.unwrap_or("") {
        "trending" => right.trending.cmp(&left.trending),
        "likes30d" => right.likes30d.cmp(&left.likes30d),
        "created" => right.created.cmp(&left.created),
        "oldest" => left.created.cmp(&right.created),
        "most_params" => right.parameters.cmp(&left.parameters),
        "least_params" => {
            (left.parameters == 0, left.parameters).cmp(&(right.parameters == 0, right.parameters))
        }
        "id" => left_id.to_lowercase().cmp(&right_id.to_lowercase()),
        _ => right_id.to_lowercase().cmp(&left_id.to_lowercase()),
    }
}

fn sort_hits(hits: &mut [SearchHit], request: &SearchRequest, budget: FitBudget) {
    let sort = request.sort.as_deref();
    if hub_filters::needs_rank(sort) {
        hits.sort_by(|left, right| {
            compare_rank(sort, (&left.rank, &left.repo), (&right.rank, &right.repo))
        });
        return;
    }
    match request.sort.as_deref().unwrap_or("recommended") {
        "downloads" => hits.sort_by(|left, right| right.downloads.cmp(&left.downloads)),
        "likes" | "popularity" => hits.sort_by(|left, right| right.likes.cmp(&left.likes)),
        "updated" => hits.sort_by(|left, right| right.updated_at.cmp(&left.updated_at)),
        _ => hits.sort_by_cached_key(|hit| {
            (
                !hit.staff_pick,
                fit_rank(hit, budget, request.category.as_deref()),
                std::cmp::Reverse(hit.downloads),
            )
        }),
    }
}

/// How well the most fitting file of a repository suits this computer.
fn fit_rank(hit: &SearchHit, budget: FitBudget, category: Option<&str>) -> u8 {
    download_options(hit, budget, category, &HashMap::new())
        .iter()
        .map(|option| match option.fit.as_str() {
            "fits" => 0,
            "tight" => 1,
            _ => 2,
        })
        .min()
        .unwrap_or(3)
}

/// Whether a repository has a file for this task that this computer can run.
pub(crate) fn runnable(hit: &SearchHit, budget: FitBudget, category: &str) -> bool {
    fit_rank(hit, budget, Some(category)) < 3
}

fn model_url(repo: &str) -> String {
    format!("{HF_API}/{}", encode_repo(repo))
}

fn tree_url(repo: &str) -> String {
    format!("{HF_API}/{}/tree/main", encode_repo(repo))
}

fn tree_url_recursive(repo: &str) -> String {
    format!("{HF_API}/{}/tree/main?recursive=true", encode_repo(repo))
}

fn resolve_url(repo: &str, file: &str) -> String {
    format!(
        "{HF_RESOLVE}/{}/resolve/main/{}",
        encode_repo(repo),
        encode_repo(file)
    )
}

fn validate_repo(repo: &str) -> Result<()> {
    let mut parts = repo.split('/');
    let owner = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    if owner.is_empty() || name.is_empty() || parts.next().is_some() || repo.contains("..") {
        return Err(Error::msg(format!("invalid Hugging Face repo: {repo}")));
    }
    Ok(())
}

fn encode_repo(repo: &str) -> String {
    repo.split('/').map(encode).collect::<Vec<_>>().join("/")
}

fn encode(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn safe_filename(name: &str) -> String {
    name.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::ModelFormat;
    use crate::image_layout::tests::gguf_bytes;
    use crate::model_fit::tests::gguf;
    use crate::resources::GIB;
    use std::collections::HashMap;
    use tempfile::tempdir;

    struct FakeHub {
        texts: HashMap<String, String>,
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for FakeHub {
        fn download(&self, url: &str, dest: &std::path::Path) -> Result<u64> {
            let bytes = self
                .files
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg(format!("missing file {url}")))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, &bytes)?;
            Ok(bytes.len() as u64)
        }

        fn get_text(&self, url: &str) -> Result<String> {
            self.texts
                .get(url)
                .or_else(|| {
                    // Fixtures are keyed by the plain listing; a sorted one finds the same list.
                    self.texts.iter().find_map(|(key, body)| {
                        ["downloads", "likes", "updated"].iter().find_map(|sort| {
                            let request = SearchRequest {
                                sort: Some((*sort).into()),
                                ..SearchRequest::default()
                            };
                            [true, false]
                                .into_iter()
                                .any(|widen| {
                                    listing_url(key.clone(), &request, widen).unwrap() == url
                                })
                                .then_some(body)
                        })
                    })
                })
                .cloned()
                .ok_or_else(|| Error::msg(format!("missing text {url}")))
        }

        fn get_prefix(&self, url: &str, length: u64) -> Result<Vec<u8>> {
            let mut bytes = self
                .files
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg(format!("missing file {url}")))?;
            bytes.truncate(length as usize);
            Ok(bytes)
        }
    }

    #[test]
    fn filters_and_sorts_reach_hugging_face() {
        let filters = |value: serde_json::Value| HubFilters::from_value(Some(&value)).unwrap();
        let mut hub = gguf_hub();
        let request = SearchRequest {
            query: "tiny".into(),
            format: Some(ModelFormat::Gguf),
            category: Some("chat".into()),
            sort: Some("least_params".into()),
            filters: filters(
                serde_json::json!({"license": "mit", "max_parameters": "2B", "min_likes": "1"}),
            ),
        };
        let url = listing_url(search_url("tiny", ModelFormat::Gguf), &request, true).unwrap();
        for part in [
            "filter=gguf%2Clicense%3Amit",
            "sort=num_parameters",
            "direction=1",
            "num_parameters=min%3A1%2Cmax%3A2000000000",
            "limit=1000",
            "expand[]=createdAt",
        ] {
            assert!(url.contains(part), "{url}");
        }
        let mut list = vec![
            r#"{"id":"a/quiet","likes":0}"#.to_string(),
            r#"{"id":"a/locked","likes":5,"gated":"auto"}"#.into(),
            r#"{"id":"a/sdxl","likes":5}"#.into(),
            r#"{"id":"example/tiny-gguf","likes":2,"createdAt":"2026-01-01","trendingScore":3,"safetensors":{"total":7}}"#.into(),
        ];
        list.extend((0..40).map(|index| format!(r#"{{"id":"a/missing-{index}","likes":5}}"#)));
        let body = format!("[{}]", list.join(","));
        hub.texts.insert(url, body.clone());
        let hits = search_models(&hub, &request, 8_000_000_000).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!((hits[0].rank.parameters, hits[0].rank.trending), (7, 3));
        assert!(
            search_cache_key(&request).contains("license")
                && recommend_cache_key(&request).contains("license")
        );

        let embedding = SearchRequest {
            category: Some("embedding".into()),
            filters: HubFilters::default(),
            ..request.clone()
        };
        let url = listing_url(
            task_search_url("tiny", "feature-extraction"),
            &embedding,
            true,
        )
        .unwrap();
        assert!(url.contains("num_parameters=min%3A1"));
        hub.texts.insert(url, body.clone());
        search_models(&hub, &embedding, 8_000_000_000).unwrap();

        let vision = SearchRequest {
            category: Some("vision".into()),
            ..embedding.clone()
        };
        assert!(search_models(&hub, &vision, 8_000_000_000).is_err());
        hub.texts.insert(
            listing_url(search_url("tiny", ModelFormat::Gguf), &vision, true).unwrap(),
            body.clone(),
        );
        assert!(search_models(&hub, &vision, 8_000_000_000)
            .unwrap()
            .is_empty());

        let gated = SearchRequest {
            filters: filters(serde_json::json!({"gated": "true"})),
            ..request.clone()
        };
        hub.texts.insert(
            listing_url(search_url("tiny", ModelFormat::Gguf), &gated, true).unwrap(),
            body.clone(),
        );
        let hits = search_models(&hub, &gated, 8_000_000_000).unwrap();
        let mut locked = hits[1].clone();
        assert!(locked.rank.gated && locked.files.is_empty());
        locked.rank = Rank::default();

        let image = SearchRequest {
            category: Some("image_generation".into()),
            ..request.clone()
        };
        let url = listing_url(
            image_search_url("tiny", "text-to-image", Some("least_params"), 200),
            &image,
            true,
        )
        .unwrap();
        assert!(url.contains("expand[]=createdAt"));
        hub.texts.insert(
            url,
            format!(
                "[{},{}]",
                image_entry("a/sdxl-one", 3, "text-to-image", ""),
                image_entry("a/sdxl-two", 4, "text-to-image", "")
            ),
        );
        search_models(&hub, &image, 8_000_000_000).unwrap();

        let audio = SearchRequest {
            category: Some("audio".into()),
            format: None,
            ..request.clone()
        };
        hub.texts.insert(
            listing_url(
                audio_search_url("tiny", None, Some("least_params")),
                &audio,
                true,
            )
            .unwrap(),
            body.clone(),
        );
        assert!(!search_models(&hub, &audio, 8_000_000_000)
            .unwrap()
            .is_empty());
        assert!(audio_search_url("", Some(ModelFormat::Mlx), None).contains("&filter=mlx"));

        let guard = SearchRequest {
            category: Some("guard".into()),
            ..request.clone()
        };
        hub.texts.insert(
            listing_url(
                guard_search_url("tiny", ModelFormat::Gguf, Some("least_params"), 48),
                &guard,
                true,
            )
            .unwrap(),
            "[]".into(),
        );
        assert!(search_models(&hub, &guard, 8_000_000_000)
            .unwrap()
            .is_empty());

        let mut pair = vec![
            locked.clone(),
            SearchHit {
                repo: "z/z".into(),
                rank: Rank {
                    trending: 9,
                    likes30d: 9,
                    created: "2027".into(),
                    parameters: 9,
                    gated: false,
                },
                ..locked.clone()
            },
        ];
        for (sort, first) in [
            ("trending", "z/z"),
            ("likes30d", "z/z"),
            ("created", "z/z"),
            ("oldest", "a/locked"),
            ("most_params", "z/z"),
            ("least_params", "z/z"),
            ("id", "a/locked"),
            ("id_desc", "z/z"),
        ] {
            sort_hits(
                &mut pair,
                &SearchRequest {
                    sort: Some(sort.into()),
                    ..SearchRequest::default()
                },
                FitBudget::from(0),
            );
            assert_eq!(pair[0].repo, first, "{sort}");
        }
    }

    fn gguf_hub() -> FakeHub {
        let repo = "example/tiny-gguf";
        FakeHub {
            texts: HashMap::from([
                (
                    search_url("tiny", ModelFormat::Gguf),
                    r#"[{"id":"example/tiny-gguf","downloads":9,"likes":2}]"#.into(),
                ),
                (
                    model_url(repo),
                    r#"{"id":"example/tiny-gguf","downloads":9,"likes":2,"tags":["gguf"],"gated":false,"private":false}"#.into(),
                ),
                (
                    tree_url(repo),
                    r#"[{"path":"README.md","size":4,"type":"file"},{"path":"tiny-Q4_K_M.gguf","size":20,"type":"file"},{"path":"tiny-Q8_0.gguf","size":30,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::from([
                (resolve_url(repo, "tiny-Q4_K_M.gguf"), vec![7_u8; 20]),
                (resolve_url(repo, "tiny-Q8_0.gguf"), vec![8_u8; 30]),
            ]),
        }
    }

    fn mlx_hub() -> FakeHub {
        let repo = "mlx-community/tiny-mlx";
        FakeHub {
            texts: HashMap::from([
                (
                    search_url("tiny", ModelFormat::Mlx),
                    r#"[{"id":"mlx-community/tiny-mlx","downloads":4,"likes":1}]"#.into(),
                ),
                (
                    model_url(repo),
                    r#"{"id":"mlx-community/tiny-mlx","downloads":4,"likes":1,"tags":["mlx"],"gated":false,"private":false,"library_name":"mlx"}"#.into(),
                ),
                (
                    tree_url(repo),
                    r#"[{"path":"config.json","size":2,"type":"file"},{"path":"model.safetensors","size":20,"type":"file"},{"path":"tokenizer.json","size":2,"type":"file"},{"path":"README.md","size":4,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::from([
                (resolve_url(repo, "config.json"), b"{}".to_vec()),
                (resolve_url(repo, "model.safetensors"), vec![3_u8; 20]),
                (resolve_url(repo, "tokenizer.json"), b"{}".to_vec()),
            ]),
        }
    }

    #[test]
    fn downloads_the_files_that_let_chat_models_see() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let repo = "example/tiny-gguf";
        let mut hub = gguf_hub();
        hub.texts.insert(
            tree_url(repo),
            r#"[{"path":"tiny-Q4_K_M.gguf","size":20,"type":"file"},{"path":"mmproj-BF16.gguf","size":10,"type":"file"},{"path":"mmproj-F16.gguf","size":10,"type":"file"}]"#.into(),
        );
        let plain = download_hub_model(&paths, &hub, repo, None).unwrap();
        assert!(!crate::model_runtime::sees_images(&plain));
        hub.texts.insert(
            model_url(repo),
            r#"{"id":"example/tiny-gguf","tags":["gguf","image-text-to-text"],"gated":false,"private":false}"#.into(),
        );
        hub.files
            .insert(resolve_url(repo, "mmproj-F16.gguf"), vec![1_u8; 10]);
        let control = DownloadControl::default();
        let paused = DownloadControl::new();
        paused.request(crate::fetch::DOWNLOAD_PAUSE);
        assert!(crate::fetch::download_interrupted(
            &add_vision_files(&hub, &plain, Some(&paused)).unwrap_err()
        ));
        let seeing = download_hub_model_with(&paths, &hub, repo, None, Some(&control)).unwrap();
        assert!(crate::model_runtime::gguf_projector(&seeing)
            .unwrap()
            .ends_with("mmproj-F16.gguf"));
        add_vision_files(&hub, &seeing, None).unwrap();
        crate::models::delete_installed_model(&paths, &seeing.id).unwrap();
        assert!(!crate::model_runtime::projector_dir(&seeing.path).exists());

        let mlx_repo = "mlx-community/tiny-mlx";
        let mut hub = mlx_hub();
        let mlx = download_hub_model(&paths, &hub, mlx_repo, None).unwrap();
        hub.texts.insert(
            tree_url(mlx_repo),
            r#"[{"path":"config.json","size":2,"type":"file"},{"path":"preprocessor_config.json","size":2,"type":"file"},{"path":"processor_config.json","size":2,"type":"file"}]"#.into(),
        );
        for name in ["preprocessor_config.json", "processor_config.json"] {
            hub.files
                .insert(resolve_url(mlx_repo, name), b"{}".to_vec());
        }
        add_vision_files(&hub, &mlx, None).unwrap();
        assert!(mlx.path.join("preprocessor_config.json").is_file());
        add_vision_files(
            &FakeHub {
                texts: HashMap::new(),
                files: HashMap::new(),
            },
            &mlx,
            None,
        )
        .unwrap();
        let nested_dir = dir.path().join("nested");
        std::fs::create_dir_all(&nested_dir).unwrap();
        let nested = InstalledModel {
            id: format!("hf:mlx:{mlx_repo}:sub"),
            path: nested_dir.clone(),
            ..mlx.clone()
        };
        hub.texts.insert(
            tree_url_recursive(mlx_repo),
            r#"[{"path":"sub/processor_config.json","size":2,"type":"file"}]"#.into(),
        );
        hub.files.insert(
            resolve_url(mlx_repo, "sub/processor_config.json"),
            b"{}".to_vec(),
        );
        add_vision_files(&hub, &nested, None).unwrap();
        assert!(nested_dir.join("processor_config.json").is_file());
        let other = InstalledModel {
            id: "other".into(),
            ..mlx
        };
        add_vision_files(&hub, &other, None).unwrap();
    }

    #[test]
    fn lists_vision_projectors_apart_from_model_options() {
        let mut hub = gguf_hub();
        hub.texts.insert(
            tree_url("example/tiny-gguf"),
            r#"[{"path":"tiny-Q4_K_M.gguf","size":20,"type":"file"},{"path":"mmproj-F16.gguf","size":10,"type":"file"}]"#.into(),
        );
        let detail = hub_model(&hub, "example/tiny-gguf", 8_000_000_000).unwrap();
        assert_eq!(detail.options.len(), 1);
        assert_eq!(detail.projectors.len(), 1);
        assert_eq!(detail.projectors[0].filename, "mmproj-F16.gguf");
    }

    #[test]
    fn reads_the_card_of_any_public_repository() {
        let mut hub = gguf_hub();
        hub.texts.insert(
            model_url("org/painter"),
            r#"{"id":"org/painter","downloads":7,"likes":3,"tags":["license:mit"],"library_name":"diffusers","pipeline_tag":"text-to-image","createdAt":"2024-01-02T00:00:00.000Z","safetensors":{"total":2000000000}}"#.into(),
        );
        hub.texts
            .insert(readme_url("org/painter"), "# Painter".into());
        assert!(hub_model(&hub, "org/painter", 8_000_000_000).is_err());
        let card = hub_model_for(&hub, "org/painter", 8_000_000_000, Some(CARD)).unwrap();
        assert_eq!((card.downloads, card.likes), (7, 3));
        assert_eq!(card.license, "mit");
        assert_eq!(card.task, "text-to-image");
        assert_eq!(card.created_at, "2024-01-02T00:00:00.000Z");
        assert_eq!(card.parameters, "2.0B");
        assert_eq!(card.formats, ["diffusers"]);
        assert_eq!(card.readme, "# Painter");
        assert!(card.options.is_empty());

        hub.texts.insert(
            model_url("org/locked"),
            r#"{"id":"org/locked","gated":"auto","safetensors":{"total":500000000}}"#.into(),
        );
        let locked = hub_model_for(&hub, "org/locked", 8_000_000_000, Some(CARD)).unwrap();
        assert_eq!(locked.parameters, "500M");
        assert!(locked.readme.is_empty() && !locked.readme_failed && locked.formats.is_empty());
        hub.texts.insert(
            model_url("org/hidden"),
            r#"{"id":"org/hidden","private":true}"#.into(),
        );
        assert!(hub_model_for(&hub, "org/hidden", 8_000_000_000, Some(CARD)).is_err());
    }

    #[test]
    fn records_whether_the_readme_could_be_fetched() {
        let mut hub = gguf_hub();
        assert!(
            hub_model(&hub, "example/tiny-gguf", 8_000_000_000)
                .unwrap()
                .readme_failed
        );
        hub.texts
            .insert(readme_url("example/tiny-gguf"), "# Tiny".into());
        let detail = hub_model(&hub, "example/tiny-gguf", 8_000_000_000).unwrap();
        assert!(!detail.readme_failed);
        assert_eq!(detail.readme, "# Tiny");
    }

    #[test]
    fn searches_and_downloads_gguf() {
        let hub = gguf_hub();
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "tiny".into(),
                format: Some(ModelFormat::Gguf),
                ..SearchRequest::default()
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(hits[0].repo, "example/tiny-gguf");
        assert_eq!(hits[0].format, ModelFormat::Gguf);
        assert_eq!(
            pick_gguf_file(&hits[0].files).unwrap().filename,
            "tiny-Q4_K_M.gguf"
        );
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let installed = download_hub_model(&paths, &hub, "example/tiny-gguf", None).unwrap();
        assert_eq!(installed.format, ModelFormat::Gguf);
        assert!(installed
            .path
            .ends_with("example--tiny-gguf-tiny-Q4_K_M.gguf"));
        let chosen =
            download_hub_model(&paths, &hub, "example/tiny-gguf", Some("tiny-Q8_0.gguf")).unwrap();
        assert!(chosen.path.ends_with("example--tiny-gguf-tiny-Q8_0.gguf"));
        assert!(
            download_hub_model(&paths, &hub, "example/tiny-gguf", Some("missing.gguf")).is_err()
        );
        let repo = "example/ple-and-chat";
        let ple = FakeHub {
            texts: HashMap::from([
                (
                    model_url(repo),
                    r#"{"id":"example/ple-and-chat","downloads":1,"likes":1,"tags":["gguf"],"gated":false,"private":false}"#.into(),
                ),
                (
                    tree_url(repo),
                    r#"[{"path":"Qwen4-35B-A3B-PLE-Q4.gguf","size":20,"type":"file"},{"path":"chat-Q4_K_M.gguf","size":20,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::new(),
        };
        let err = hub_spec(&ple, repo, Some("Qwen4-35B-A3B-PLE-Q4.gguf")).unwrap_err();
        assert!(err.to_string().contains("PLE table"), "{err}");
        assert_eq!(
            hub_spec(&ple, repo, None).unwrap().filename,
            "example--ple-and-chat-chat-Q4_K_M.gguf"
        );
    }

    fn embedding_hub() -> FakeHub {
        let repo = "intfloat/multilingual-e5-small";
        FakeHub {
            texts: HashMap::from([
                (
                    task_search_url("multilingual-e5-small", "sentence-similarity"),
                    r#"[{"id":"intfloat/multilingual-e5-small","author":"intfloat","downloads":9,"likes":2,"pipeline_tag":"sentence-similarity"}]"#.into(),
                ),
                (
                    task_search_url("multilingual-e5-small", "feature-extraction"),
                    "[]".into(),
                ),
                (
                    model_url(repo),
                    r#"{"id":"intfloat/multilingual-e5-small","author":"intfloat","downloads":9,"likes":2,"tags":["sentence-transformers"],"gated":false,"private":false,"pipeline_tag":"sentence-similarity","library_name":"sentence-transformers"}"#.into(),
                ),
                (
                    tree_url(repo),
                    r#"[{"path":"config.json","size":2,"type":"file"},{"path":"model.safetensors","size":20,"type":"file"},{"path":"tokenizer.json","size":2,"type":"file"},{"path":"sentencepiece.bpe.model","size":2,"type":"file"}]"#.into(),
                ),
                (
                    tree_url_recursive(repo),
                    r#"[{"path":"config.json","size":2,"type":"file"},{"path":"model.safetensors","size":20,"type":"file"},{"path":"tokenizer.json","size":2,"type":"file"},{"path":"sentencepiece.bpe.model","size":2,"type":"file"},{"path":"onnx/model.onnx","size":24,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::from([
                (resolve_url(repo, "config.json"), b"{}".to_vec()),
                (resolve_url(repo, "tokenizer.json"), b"{}".to_vec()),
                (resolve_url(repo, "sentencepiece.bpe.model"), b"sp".to_vec()),
                (
                    format!("https://huggingface.co/{repo}/resolve/main/onnx/model.onnx"),
                    vec![4_u8; 24],
                ),
            ]),
        }
    }

    #[test]
    fn searches_and_downloads_the_default_embedding_model() {
        let hub = embedding_hub();
        let detail = hub_model(&hub, "intfloat/multilingual-e5-small", 8_000_000_000).unwrap();
        assert_eq!(detail.formats, vec!["Embedding".to_string()]);
        assert!(detail.capabilities.iter().any(|name| name == "embedding"));
        assert_eq!(detail.options[0].file, None);
        let spec = hub_spec(&hub, "intfloat/multilingual-e5-small", None).unwrap();
        assert_eq!(spec.format, ModelFormat::Embedding);
        assert!(spec.files.iter().any(|name| name == "onnx/model.onnx"));
        assert!(!spec.files.iter().any(|name| name == "model.safetensors"));
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let installed =
            download_hub_model(&paths, &hub, "intfloat/multilingual-e5-small", None).unwrap();
        assert_eq!(installed.format, ModelFormat::Embedding);
        assert!(installed.path.join("onnx").join("model.onnx").is_file());
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "multilingual-e5-small".into(),
                category: Some("embedding".into()),
                sort: Some("downloads".into()),
                ..SearchRequest::default()
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(hits[0].repo, "intfloat/multilingual-e5-small");
        assert_eq!(hits[0].format, ModelFormat::Embedding);
    }

    #[test]
    fn finds_and_downloads_guard_models() {
        let mut hub = gguf_hub();
        let repo = "example/Llama-Guard-3-8B-GGUF";
        let empty = "example/other-Guard-GGUF";
        let list = format!(
            r#"[{{"downloads":1}},{{"id":"example/tiny-gguf"}},{{"id":"meta-llama/Llama-Guard-3-8B","gated":"manual"}},{{"id":"nobody/Guard-missing"}},{{"id":"{empty}"}},{{"id":"{repo}","downloads":5}}]"#
        );
        hub.texts.insert(
            guard_search_url("llama", ModelFormat::Gguf, None, 48),
            list.clone(),
        );
        hub.texts.insert(
            model_url(repo),
            format!(r#"{{"id":"{repo}","tags":["gguf"],"gated":false}}"#),
        );
        hub.texts.insert(
            tree_url(repo),
            r#"[{"path":"guard-Q4_K_M.gguf","size":20,"type":"file"}]"#.into(),
        );
        hub.texts.insert(
            model_url(empty),
            format!(r#"{{"id":"{empty}","tags":["gguf","text-to-image"],"gated":false}}"#),
        );
        hub.texts.insert(
            tree_url(empty),
            r#"[{"path":"image.gguf","size":20,"type":"file"}]"#.into(),
        );
        hub.files
            .insert(resolve_url(repo, "guard-Q4_K_M.gguf"), vec![1_u8; 20]);
        let request = SearchRequest {
            query: "llama".into(),
            format: Some(ModelFormat::Gguf),
            category: Some("guard".into()),
            ..SearchRequest::default()
        };
        let hits = search_models(&hub, &request, 8_000_000_000).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].repo, repo);
        let detail = hub_model_for(&hub, repo, 8_000_000_000, Some("guard")).unwrap();
        assert_eq!(detail.options[0].file.as_deref(), Some("guard-Q4_K_M.gguf"));
        let other = hub_model_for(&hub, "example/tiny-gguf", 8_000_000_000, Some("guard")).unwrap();
        assert!(other.options.is_empty());
        let dir = tempdir().unwrap();
        let installed = download_hub_model(
            &AppPaths::from_home(dir.path()),
            &hub,
            repo,
            detail.options[0].file.as_deref(),
        )
        .unwrap();
        assert!(crate::recommended::is_guard_model(&installed));

        for family in GUARD_FAMILIES {
            for format in [ModelFormat::Gguf, ModelFormat::Mlx] {
                hub.texts.insert(
                    guard_search_url(family, format, Some("likes"), 8),
                    list.clone(),
                );
            }
        }
        let browse = SearchRequest {
            category: Some("guard".into()),
            sort: Some("likes".into()),
            ..SearchRequest::default()
        };
        let hits = recommend_models(&hub, &browse, 8_000_000_000).unwrap();
        assert_eq!(
            hits.iter().map(|hit| hit.repo.as_str()).collect::<Vec<_>>(),
            vec![repo]
        );
        assert!(recommend_models(
            &hub,
            &SearchRequest {
                sort: None,
                ..browse.clone()
            },
            8_000_000_000
        )
        .is_err());
        let image_only = SearchRequest {
            format: Some(ModelFormat::Image),
            ..browse
        };
        assert!(recommend_models(&hub, &image_only, 8_000_000_000)
            .unwrap()
            .is_empty());

        let crowd: Vec<String> = (0..6).map(|index| format!("crowd/Guard-{index}")).collect();
        let listed = crowd
            .iter()
            .map(|name| format!(r#"{{"id":"{name}"}}"#))
            .collect::<Vec<_>>()
            .join(",");
        for name in &crowd {
            hub.texts.insert(
                model_url(name),
                format!(r#"{{"id":"{name}","tags":["gguf"]}}"#),
            );
            hub.texts.insert(
                tree_url(name),
                r#"[{"path":"m-Q4_K_M.gguf","size":20,"type":"file"}]"#.into(),
            );
        }
        hub.texts.insert(
            guard_search_url(GUARD_FAMILIES[0], ModelFormat::Gguf, Some("likes"), 8),
            format!("[{listed}]"),
        );
        let browsed = SearchRequest {
            format: Some(ModelFormat::Gguf),
            category: Some("guard".into()),
            sort: Some("likes".into()),
            ..SearchRequest::default()
        };
        assert_eq!(
            recommend_models(&hub, &browsed, 8_000_000_000)
                .unwrap()
                .len(),
            5
        );
        assert_eq!(hub_sort(Some("updated")), "lastModified");
    }

    #[test]
    fn searches_and_downloads_mlx() {
        let hub = mlx_hub();
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "tiny".into(),
                format: Some(ModelFormat::Mlx),
                ..SearchRequest::default()
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(hits[0].format, ModelFormat::Mlx);
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let installed = download_hub_model(&paths, &hub, "mlx-community/tiny-mlx", None).unwrap();
        assert!(installed.path.is_dir());
        assert!(installed.path.join("config.json").exists());
        assert!(installed.path.join("model.safetensors").exists());
    }

    #[test]
    fn rejects_bad_search_and_restricted_repos() {
        let hub = FakeHub {
            texts: HashMap::from([
                (
                    model_url("meta/secret"),
                    r#"{"id":"meta/secret","gated":"manual","private":false,"tags":["gguf"]}"#
                        .into(),
                ),
                (
                    model_url("meta/hidden"),
                    r#"{"id":"meta/hidden","gated":false,"private":true,"tags":["gguf"]}"#.into(),
                ),
                (
                    model_url("org/other"),
                    r#"{"id":"org/other","gated":false,"private":false,"tags":["transformers"]}"#
                        .into(),
                ),
                (
                    tree_url("org/other"),
                    r#"[{"path":"model.bin","size":4,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::new(),
        };
        assert!(search_models(
            &hub,
            &SearchRequest {
                query: "  ".into(),
                format: None,
                ..SearchRequest::default()
            },
            0,
        )
        .is_err());
        assert!(download_hub_model(
            &AppPaths::from_home(tempdir().unwrap().path()),
            &hub,
            "bad",
            None
        )
        .is_err());
        assert!(hub_spec(&hub, "meta/secret", None).is_err());
        assert!(hub_spec(&hub, "meta/hidden", None).is_err());
        assert!(hub_spec(&hub, "org/other", None).is_err());
        assert!(pick_gguf_file(&[]).is_err());
        assert!(validate_repo("only-one").is_err());
        assert_eq!(encode("a b"), "a%20b");
        assert!(safe_filename("a/b").contains('_'));
        let only_q8 = [SearchFile {
            filename: "model-Q8_0.gguf".into(),
            size_bytes: 3,
        }];
        assert_eq!(
            pick_gguf_file(&only_q8).unwrap().filename,
            "model-Q8_0.gguf"
        );
        let mmproj = [
            SearchFile {
                filename: "mmproj.gguf".into(),
                size_bytes: 1,
            },
            SearchFile {
                filename: "plain.gguf".into(),
                size_bytes: 1,
            },
        ];
        assert_eq!(pick_gguf_file(&mmproj).unwrap().filename, "plain.gguf");
        let shards = [
            SearchFile {
                filename: "model.shard-00001-of-00005.gguf".into(),
                size_bytes: 1,
            },
            SearchFile {
                filename: "model-q8_0.gguf".into(),
                size_bytes: 1,
            },
        ];
        assert_eq!(pick_gguf_file(&shards).unwrap().filename, "model-q8_0.gguf");
        let ple = [
            SearchFile {
                filename: "Qwen4-35B-A3B-PLE-Q4.gguf".into(),
                size_bytes: 11,
            },
            SearchFile {
                filename: "model-Q4_K_M.gguf".into(),
                size_bytes: 4,
            },
        ];
        assert_eq!(pick_gguf_file(&ple).unwrap().filename, "model-Q4_K_M.gguf");
        assert!(pick_gguf_file(&ple[..1]).is_err());
    }

    #[test]
    fn combined_search_reads_both_filters() {
        let mut texts = gguf_hub().texts;
        texts.extend(mlx_hub().texts);
        texts.insert(
            search_url("tiny", ModelFormat::Gguf),
            r#"[{"id":"example/tiny-gguf","downloads":9,"likes":2}]"#.into(),
        );
        let hub = FakeHub {
            texts,
            files: HashMap::new(),
        };
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "tiny".into(),
                format: None,
                ..SearchRequest::default()
            },
            8_000_000_000,
        )
        .unwrap();
        assert!(hits.iter().any(|hit| hit.format == ModelFormat::Gguf));
        assert!(hits.iter().any(|hit| hit.format == ModelFormat::Mlx));
        let detail = hub_model(&gguf_hub(), "example/tiny-gguf", 8_000_000_000).unwrap();
        assert_eq!(detail.options.len(), 2);
        assert!(detail
            .options
            .iter()
            .any(|option| option.recommended && option.quant.contains("q4_k_m")));
        assert_eq!(detail.publisher, "example");
        assert_eq!(detail.options[0].fit, "fits");
    }

    #[test]
    fn search_sorts_filters_and_marks_staff_picks() {
        let mut hub = gguf_hub();
        hub.texts
            .insert(staff_url("tiny"), r#"[{"id":"example/tiny-gguf"}]"#.into());
        hub.texts.insert(
            readme_url("example/tiny-gguf"),
            "---\nlicense: apache\n---\n# Tiny\nA tiny instruct model for local chat.\n".into(),
        );
        hub.texts.insert(
            model_url("example/tiny-gguf"),
            r#"{"id":"example/tiny-gguf","author":"example","downloads":9,"likes":2,"tags":["gguf","base_model:example/tiny-gguf"],"gated":false,"private":false,"lastModified":"2024-09-19T12:54:25.000Z","pipeline_tag":"text-generation","gguf":{"total":7600000000,"architecture":"qwen2","chat_template":"tools"}}"#.into(),
        );
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "tiny".into(),
                format: Some(ModelFormat::Gguf),
                category: Some("tools".into()),
                sort: Some("likes".into()),
                filters: Default::default(),
            },
            30,
        )
        .unwrap();
        assert_eq!(hits[0].staff_pick, true);
        assert!(hits[0].description.contains("tiny instruct"));
        hub.texts.insert(
            recommend_url("GGUF", Some("downloads")),
            r#"[{"id":"example/tiny-gguf","downloads":9,"likes":2}]"#.into(),
        );
        hub.texts.insert(
            staff_url("instruct"),
            r#"[{"id":"example/tiny-gguf"}]"#.into(),
        );
        let recommended = recommend_models(
            &hub,
            &SearchRequest {
                query: String::new(),
                format: Some(ModelFormat::Gguf),
                category: Some("text".into()),
                sort: Some("downloads".into()),
                filters: Default::default(),
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(recommended[0].repo, "example/tiny-gguf");
        assert!(recommended[0]
            .capabilities
            .iter()
            .any(|name| name == "tools"));
        hub.texts.insert(
            image_search_url("", "text-to-image", Some("likes"), 200),
            r#"[{"id":"example/tiny-image","author":"example","downloads":4,"likes":8,"pipeline_tag":"text-to-image"}]"#.into(),
        );
        hub.files.insert(
            resolve_url("example/tiny-image", "tiny-image-Q4_0.gguf"),
            gguf_bytes(
                "",
                &["conditioner.w", "first_stage_model.w", "diffusion_model.w"],
            ),
        );
        hub.texts.insert(
            model_url("example/tiny-image"),
            r#"{"id":"example/tiny-image","author":"example","downloads":4,"likes":8,"tags":["gguf","text-to-image"],"gated":false,"private":false,"pipeline_tag":"text-to-image"}"#.into(),
        );
        hub.texts.insert(
            tree_url("example/tiny-image"),
            r#"[{"path":"tiny-image-Q4_0.gguf","size":40,"type":"file"}]"#.into(),
        );
        let images = recommend_models(
            &hub,
            &SearchRequest {
                query: String::new(),
                category: Some("image_generation".into()),
                sort: Some("popularity".into()),
                ..SearchRequest::default()
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(images[0].repo, "example/tiny-image");
        assert_eq!(images[0].format, ModelFormat::Image);
        assert!(images[0]
            .capabilities
            .iter()
            .any(|name| name == "image_generation"));
        hub.texts.insert(
            task_search_url("embed", "feature-extraction"),
            r#"[{"id":"example/tiny-embed","author":"example","downloads":3,"likes":1,"pipeline_tag":"feature-extraction"}]"#.into(),
        );
        hub.texts
            .insert(task_search_url("embed", "sentence-similarity"), "[]".into());
        hub.texts.insert(
            model_url("example/tiny-embed"),
            r#"{"id":"example/tiny-embed","author":"example","downloads":3,"likes":1,"tags":["gguf","feature-extraction"],"gated":false,"private":false,"pipeline_tag":"feature-extraction"}"#.into(),
        );
        hub.texts.insert(
            tree_url("example/tiny-embed"),
            r#"[{"path":"tiny-embed-Q8_0.gguf","size":16,"type":"file"}]"#.into(),
        );
        let embeddings = search_models(
            &hub,
            &SearchRequest {
                query: "embed".into(),
                format: Some(ModelFormat::Gguf),
                category: Some("embedding".into()),
                sort: Some("downloads".into()),
                filters: Default::default(),
            },
            8_000_000_000,
        )
        .unwrap();
        assert_eq!(embeddings[0].repo, "example/tiny-embed");
        assert!(embeddings[0]
            .capabilities
            .iter()
            .any(|name| name == "embedding"));
        let image_detail = hub_model(&hub, "example/tiny-image", 8_000_000_000).unwrap();
        assert!(image_detail
            .capabilities
            .iter()
            .any(|name| name == "image_generation"));
        assert_eq!(
            image_detail.options[0].file.as_deref(),
            Some("tiny-image-Q4_0.gguf")
        );
        let hidden = search_models(
            &hub,
            &SearchRequest {
                query: "tiny".into(),
                format: Some(ModelFormat::Gguf),
                category: Some("vision".into()),
                sort: Some("updated".into()),
                filters: Default::default(),
            },
            30,
        )
        .unwrap();
        assert!(hidden.is_empty());
        let detail = hub_model(&hub, "example/tiny-gguf", 42).unwrap();
        assert_eq!(detail.parameters, "7.6B");
        assert_eq!(detail.architecture, "qwen2");
        assert!(detail.capabilities.iter().any(|name| name == "tools"));
        assert!(detail.options.iter().any(|option| option.fit == "tight"));
        let huge = hub_model(&hub, "example/tiny-gguf", 10).unwrap();
        assert!(huge.options.is_empty());
        assert_eq!(FitBudget::from(100).label(0, Task::Chat), "unknown");
        assert_eq!(
            parameter_label(
                &HubModel {
                    id: None,
                    author: None,
                    likes: 0,
                    downloads: 0,
                    tags: vec![],
                    gated: serde_json::Value::Null,
                    private: false,
                    library_name: None,
                    last_modified: None,
                    pipeline_tag: None,
                    gguf: None,
                    ..HubModel::default()
                },
                "Qwen2.5-7B"
            ),
            "7B"
        );
        let tagged = HubModel {
            id: None,
            author: None,
            likes: 0,
            downloads: 0,
            tags: vec!["vision".into()],
            gated: serde_json::Value::Null,
            private: false,
            library_name: None,
            last_modified: None,
            pipeline_tag: None,
            gguf: None,
            ..HubModel::default()
        };
        assert!(capabilities(&tagged, "example/vl")
            .iter()
            .any(|name| name == "vision"));
        assert!(!capabilities(&tagged, "example/vl")
            .iter()
            .any(|name| name == "tools"));
        let diffusion = HubModel {
            id: None,
            author: None,
            likes: 0,
            downloads: 0,
            tags: vec![
                "gguf".into(),
                "stable-diffusion.cpp".into(),
                "sd-turbo".into(),
            ],
            gated: serde_json::Value::Null,
            private: false,
            library_name: None,
            last_modified: None,
            pipeline_tag: None,
            gguf: None,
            ..HubModel::default()
        };
        assert!(is_image_model(&diffusion, "Green-Sky/SD-Turbo-GGUF"));
        assert_eq!(
            capabilities(&diffusion, "Green-Sky/SD-Turbo-GGUF"),
            vec!["image_generation".to_string()]
        );
        let noisy = HubModel {
            id: None,
            author: None,
            likes: 0,
            downloads: 0,
            tags: vec!["gguf".into(), "feature-extraction".into()],
            gated: serde_json::Value::Null,
            private: false,
            library_name: None,
            last_modified: None,
            pipeline_tag: None,
            gguf: None,
            ..HubModel::default()
        };
        assert_eq!(
            capabilities(&noisy, "example/bge-small"),
            vec!["embedding".to_string()]
        );
    }

    fn image_entry(repo: &str, downloads: u64, tag: &str, extra: &str) -> String {
        format!(
            r#"{{"id":"{repo}","downloads":{downloads},"likes":{downloads},"lastModified":"2026-01-{downloads:02}","pipeline_tag":"{tag}","tags":["gguf"{extra}]}}"#
        )
    }

    fn add_image(hub: &mut FakeHub, entry: &str, files: &[(&str, u64, Vec<u8>)]) {
        let repo = serde_json::from_str::<HubModel>(entry).unwrap().id.unwrap();
        hub.texts.insert(model_url(&repo), entry.into());
        let mut root = Vec::new();
        let mut nested = Vec::new();
        for (name, size, bytes) in files {
            let item = format!(r#"{{"path":"{name}","size":{size},"type":"file"}}"#);
            if let Some((folder, _)) = name.split_once('/') {
                root.push(format!(r#"{{"path":"{folder}","type":"directory"}}"#));
            } else {
                root.push(item.clone());
            }
            nested.push(item);
            hub.files.insert(resolve_url(&repo, name), bytes.clone());
        }
        hub.texts
            .insert(tree_url(&repo), format!("[{}]", root.join(",")));
        hub.texts
            .insert(tree_url_recursive(&repo), format!("[{}]", nested.join(",")));
    }

    #[test]
    fn lists_only_image_models_the_app_can_run() {
        let mut hub = gguf_hub();
        let transformer = || gguf_bytes("", &["transformer_blocks.0.w"]);
        let complete = gguf_bytes(
            "",
            &["conditioner.w", "first_stage_model.w", "diffusion_model.w"],
        );
        let tti = "text-to-image";
        let kept = [
            image_entry(
                "a/Z-Image-Turbo-GGUF",
                9,
                tti,
                r#","base_model:quantized:b/z-image""#,
            ),
            image_entry("a/sd-turbo-pack", 7, tti, ""),
            image_entry("a/plain-art", 5, tti, ""),
        ];
        add_image(
            &mut hub,
            &kept[0],
            &[
                ("z-image-Q4_0.gguf", 40, transformer()),
                ("text_encoders/Qwen3-4B-Q4_0.gguf", 10, Vec::new()),
                ("ae-f16.gguf", 5, Vec::new()),
            ],
        );
        add_image(
            &mut hub,
            &kept[1],
            &[
                ("part.gguf", 10, gguf_bytes("odd", &[])),
                ("sd-turbo.gguf", 50, complete),
            ],
        );
        add_image(
            &mut hub,
            &kept[2],
            &[("out/flux-2-klein-4b-Q4_0.gguf", 40, transformer())],
        );
        let edit = image_entry("b/Qwen-Image-Edit-GGUF", 8, "image-to-image", "");
        add_image(&mut hub, &edit, &[("edit-Q4_0.gguf", 40, transformer())]);

        let mut dropped = vec![
            r#"{"downloads":1}"#.into(),
            image_entry("c/speech", 30, "text-to-speech", ""),
            image_entry("c/plain", 30, "", ""),
            r#"{"id":"c/gated","gated":true,"pipeline_tag":"text-to-image"}"#.into(),
            image_entry("c/flux-3-TE-GGUF", 30, tti, ""),
            image_entry("c/no-tree", 30, tti, ""),
        ];
        let mut drop =
            |hub: &mut FakeHub, repo: &str, extra: &str, files: &[(&str, u64, Vec<u8>)]| {
                let entry = image_entry(repo, 20, tti, extra);
                add_image(hub, &entry, files);
                dropped.push(entry);
            };
        drop(&mut hub, "c/empty", "", &[]);
        drop(
            &mut hub,
            "c/FLUX.1-dev-GGUF",
            "",
            &[("flux1.gguf", 40, transformer())],
        );
        drop(
            &mut hub,
            "c/Qwen-Image-2.1-Uncensored",
            "",
            &[("m.gguf", 40, gguf_bytes("qwen3vl", &[]))],
        );
        drop(
            &mut hub,
            "c/Qwen-Image-GGUF",
            r#","base_model:Qwen/Qwen-Image-2.1""#,
            &[("m.gguf", 40, transformer())],
        );
        drop(
            &mut hub,
            "c/Z-Image-split",
            "",
            &[
                ("m-00001-of-00002.gguf", 20, transformer()),
                ("m-00002-of-00002.gguf", 20, transformer()),
            ],
        );
        let list = format!("[{},{}]", dropped.join(","), kept.join(","));
        for sort in ["recommended", "likes", "updated", "downloads"] {
            hub.texts
                .insert(image_search_url("", tti, Some(sort), 200), list.clone());
            hub.texts.insert(
                image_search_url("", "image-to-image", Some(sort), 60),
                format!(
                    "[{edit},{}]",
                    image_entry("c/Real-ESRGAN-GGUF", 30, "image-to-image", "")
                ),
            );
            let request = SearchRequest {
                category: Some("image_generation".into()),
                sort: Some(sort.into()),
                ..SearchRequest::default()
            };
            let hits = recommend_models(&hub, &request, GIB).unwrap();
            let repos: Vec<_> = hits.iter().map(|hit| hit.repo.as_str()).collect();
            assert_eq!(
                repos,
                [
                    "a/Z-Image-Turbo-GGUF",
                    "b/Qwen-Image-Edit-GGUF",
                    "a/sd-turbo-pack",
                    "a/plain-art"
                ]
            );
            for hit in &hits {
                assert_eq!(hit.format, ModelFormat::Image);
                assert_eq!(
                    hub_spec(&hub, &hit.repo, None).unwrap().format,
                    ModelFormat::Image
                );
            }
        }
        let detail =
            hub_model_for(&hub, "a/Z-Image-Turbo-GGUF", GIB, Some("image_generation")).unwrap();
        assert_eq!(detail.options.len(), 1);
        assert_eq!(detail.options[0].file.as_deref(), Some("z-image-Q4_0.gguf"));

        hub.texts
            .insert(image_search_url("tiny", tti, None, 200), list.clone());
        hub.texts
            .insert(image_search_url("tiny", tti, None, 100), list.clone());
        let typed = SearchRequest {
            query: "tiny".into(),
            format: Some(ModelFormat::Gguf),
            category: Some("image_generation".into()),
            sort: None,
            filters: Default::default(),
        };
        assert_eq!(search_models(&hub, &typed, GIB).unwrap().len(), 3);
        let all = search_models(
            &hub,
            &SearchRequest {
                category: None,
                ..typed.clone()
            },
            GIB,
        )
        .unwrap();
        assert!(all.iter().any(|hit| hit.repo == "a/plain-art"));
        let mlx = SearchRequest {
            format: Some(ModelFormat::Mlx),
            ..typed.clone()
        };
        assert!(search_models(&hub, &mlx, GIB).unwrap().is_empty());
        let missing = SearchRequest {
            query: "nothing".into(),
            ..typed
        };
        assert!(search_models(&hub, &missing, GIB).is_err());
    }

    #[test]
    fn caps_image_results_and_reads_longer_headers() {
        let mut hub = gguf_hub();
        let mut entries = Vec::new();
        for index in 0..IMAGE_RESULTS + 4 {
            let entry = image_entry(
                &format!("many/Z-Image-{index}"),
                index as u64,
                "text-to-image",
                "",
            );
            add_image(&mut hub, &entry, &[("m-Q4_0.gguf", 40, vec![1_u8; 4])]);
            entries.push(entry);
        }
        hub.texts.insert(
            image_search_url("", "text-to-image", None, 200),
            format!("[{}]", entries.join(",")),
        );
        let request = SearchRequest {
            category: Some("image_generation".into()),
            ..SearchRequest::default()
        };
        assert_eq!(
            recommend_models(&hub, &request, GIB).unwrap().len(),
            IMAGE_RESULTS
        );

        assert!(runnable_remote(&hub, "gone", "z-image.gguf", true));
        hub.files.insert("big".into(), vec![0_u8; 4 * 1024 * 1024]);
        assert!(!runnable_remote(&hub, "big", "z-image.gguf", true));
    }

    #[test]
    fn caches_recommendations_and_reuses_them_until_refresh() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mut hub = gguf_hub();
        hub.texts.insert(
            recommend_url("GGUF", Some("downloads")),
            r#"[{"id":"example/tiny-gguf","downloads":9,"likes":2}]"#.into(),
        );
        hub.texts.insert(
            staff_url("instruct"),
            r#"[{"id":"example/tiny-gguf"}]"#.into(),
        );
        let request = SearchRequest {
            query: String::new(),
            format: Some(ModelFormat::Gguf),
            category: Some("all".into()),
            sort: Some("downloads".into()),
            filters: Default::default(),
        };
        let first = recommend_models_cached(&paths, &hub, &request, 8_000_000_000, false).unwrap();
        assert_eq!(first[0].repo, "example/tiny-gguf");
        hub.texts.clear();
        let cached = recommend_models_cached(&paths, &hub, &request, 8_000_000_000, false).unwrap();
        assert_eq!(cached[0].repo, "example/tiny-gguf");
        let kept = recommend_models_cached(&paths, &hub, &request, 8_000_000_000, true).unwrap();
        assert_eq!(kept[0].repo, "example/tiny-gguf");
        std::fs::remove_file(paths.recommendations_cache_path()).unwrap();
        assert!(recommend_models_cached(&paths, &hub, &request, 8_000_000_000, true).is_err());
    }

    #[test]
    fn caches_searches_for_one_hour_per_query_and_filters() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mut hub = gguf_hub();
        let request = SearchRequest {
            query: "tiny".into(),
            format: Some(ModelFormat::Gguf),
            category: Some("all".into()),
            sort: Some("recommended".into()),
            filters: Default::default(),
        };
        let first = search_models_cached(&paths, &hub, &request, 8_000_000_000).unwrap();
        assert_eq!(first[0].repo, "example/tiny-gguf");
        hub.texts.clear();
        let same = SearchRequest {
            query: " tiny ".into(),
            category: None,
            sort: None,
            ..request.clone()
        };
        let cached = search_models_cached(&paths, &hub, &same, 8_000_000_000).unwrap();
        assert_eq!(cached, first);
        for other in [
            SearchRequest {
                query: "other".into(),
                ..request.clone()
            },
            SearchRequest {
                format: None,
                ..request.clone()
            },
            SearchRequest {
                category: Some("chat".into()),
                ..request.clone()
            },
            SearchRequest {
                sort: Some("downloads".into()),
                ..request.clone()
            },
        ] {
            assert!(search_models_cached(&paths, &hub, &other, 8_000_000_000).is_err());
        }

        let path = paths.search_cache_path();
        let mut cache = read_cache(&path);
        assert_eq!(cache.entries.len(), 1);
        let entry = cache.entries.values_mut().next().unwrap();
        entry.saved_at -= SEARCH_CACHE_SECS - 60;
        write_cache(&paths, &path, &mut cache).unwrap();
        assert!(search_models_cached(&paths, &hub, &request, 8_000_000_000).is_ok());
        cache.version = 0;
        std::fs::write(&path, serde_json::to_string(&cache).unwrap()).unwrap();
        assert!(search_models_cached(&paths, &hub, &request, 8_000_000_000).is_err());
        cache.entries.values_mut().next().unwrap().saved_at -= 60;
        write_cache(&paths, &path, &mut cache).unwrap();
        assert!(search_models_cached(&paths, &hub, &request, 8_000_000_000).is_err());

        let hub = gguf_hub();
        let sorted = SearchRequest {
            sort: Some("likes".into()),
            ..request.clone()
        };
        search_models_cached(&paths, &hub, &sorted, 8_000_000_000).unwrap();
        let cache = read_cache(&path);
        assert_eq!(cache.entries.len(), 1);
        assert!(cache.entries.contains_key(&search_cache_key(&sorted)));
        let ahead = RecommendCacheEntry {
            saved_at: 100,
            hits: Vec::new(),
        };
        assert!(!search_entry_fresh(&ahead, 50));
    }

    fn split_hub(repo: &str) -> FakeHub {
        let root = r#"{"path":"model-LoRA-F16.gguf","size":2,"type":"file"},{"path":"mmproj-F16.gguf","size":3,"type":"file"}"#;
        let nested = r#"{"path":"Q4/model-Q4_K_XL-00001-of-00002.gguf","size":20,"type":"file"},{"path":"Q4/model-Q4_K_XL-00002-of-00002.gguf","size":10,"type":"file"},{"path":"Q8/model-Q8_0-00001-of-00002.gguf","size":80,"type":"file"},{"path":"Q8/model-Q8_0-00002-of-00002.gguf","size":80,"type":"file"},{"path":"mtp_patch/a.bin","size":1,"type":"file"}"#;
        FakeHub {
            texts: HashMap::from([
                (
                    search_url("split", ModelFormat::Gguf),
                    format!(r#"[{{"id":"{repo}"}}]"#),
                ),
                (
                    model_url(repo),
                    format!(r#"{{"id":"{repo}","tags":["gguf"]}}"#),
                ),
                (
                    tree_url(repo),
                    format!(r#"[{{"path":"Q4","type":"directory"}},{root}]"#),
                ),
                (tree_url_recursive(repo), format!("[{root},{nested}]")),
            ]),
            files: HashMap::from([
                (
                    resolve_url(repo, "Q4/model-Q4_K_XL-00001-of-00002.gguf"),
                    vec![1_u8; 20],
                ),
                (
                    resolve_url(repo, "Q4/model-Q4_K_XL-00002-of-00002.gguf"),
                    vec![2_u8; 10],
                ),
            ]),
        }
    }

    #[test]
    fn offers_only_split_chat_models_and_downloads_every_shard() {
        let repo = "example/split-GGUF";
        let hub = split_hub(repo);
        let detail = hub_model_for(&hub, repo, 100, Some("chat")).unwrap();
        assert_eq!(detail.options.len(), 1);
        let option = &detail.options[0];
        assert_eq!(option.quant, "q4_k_xl");
        assert_eq!(option.size_bytes, 30);
        assert!(option.recommended);
        for (task, file) in [
            ("lora", "model-LoRA-F16.gguf"),
            ("projector", "mmproj-F16.gguf"),
        ] {
            let part = hub_model_for(&hub, repo, 100, Some(task)).unwrap();
            assert_eq!(part.options.len(), 1);
            assert_eq!(part.options[0].file.as_deref(), Some(file));
        }
        for task in ["vision", "embedding", "image_generation"] {
            assert!(hub_model_for(&hub, repo, 100, Some(task))
                .unwrap()
                .options
                .is_empty());
        }
        let hits = search_models(
            &hub,
            &SearchRequest {
                query: "split".into(),
                format: Some(ModelFormat::Gguf),
                category: Some("lora".into()),
                sort: None,
                filters: Default::default(),
            },
            100,
        )
        .unwrap();
        assert_eq!(hits.len(), 1);

        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let model = download_hub_model(&paths, &hub, repo, option.file.as_deref()).unwrap();
        assert!(model.path.ends_with("model-Q4_K_XL-00001-of-00002.gguf"));
        assert!(model
            .path
            .with_file_name("model-Q4_K_XL-00002-of-00002.gguf")
            .is_file());
        assert_eq!(model.size_bytes, 30);
        let folder = model.path.parent().unwrap().to_path_buf();
        assert_eq!(
            download_hub_model(&paths, &hub, repo, None).unwrap().id,
            model.id
        );
        crate::models::delete_installed_model(&paths, &model.id).unwrap();
        assert!(!folder.exists());

        let image = "example/split-sdxl-GGUF";
        let hub = split_hub(image);
        let spec = hub_spec(&hub, image, None).unwrap();
        assert_eq!(spec.format, ModelFormat::Image);
        assert_eq!(
            crate::download::hub_target(&paths, &spec.id)
                .unwrap()
                .1
                .as_deref(),
            Some("Q4/model-Q4_K_XL-00001-of-00002.gguf")
        );
        let model = download_hub_model(&paths, &hub, image, None).unwrap();
        assert!(model.path.is_file());
    }

    #[test]
    fn handles_root_splits_and_bundles_without_a_model() {
        let repo = "example/tiny-gguf";
        let mut hub = gguf_hub();
        hub.texts.insert(
            tree_url(repo),
            r#"[{"path":"m-00001-of-00002.gguf","size":5,"type":"file"},{"path":"m-00002-of-00002.gguf","size":5,"type":"file"},{"path":"n-00001-of-00003.gguf","size":5,"type":"file"}]"#.into(),
        );
        let spec = hub_spec(&hub, repo, Some("m-00002-of-00002.gguf")).unwrap();
        assert_eq!(spec.id, format!("hf:gguf:{repo}:m-00001-of-00002.gguf"));
        assert!(spec
            .file_url(&spec.files[1])
            .ends_with("/main/m-00002-of-00002.gguf"));
        assert!(hub_spec(&hub, repo, Some("n-00001-of-00003.gguf")).is_err());

        hub.texts.insert(
            tree_url(repo),
            r#"[{"path":"only-lora.gguf","size":5,"type":"file"}]"#.into(),
        );
        let hit = inspect_repo(&hub, repo, None, 0, 0, &Default::default()).unwrap();
        assert!(!category_matches_files(&hit, Some("chat")));
        assert!(!category_matches_files(&hit, Some("embedding")));
        assert!(category_matches_files(&hit, Some("lora")));

        let mlx = "mlx-community/tiny-mlx";
        let mut hub = mlx_hub();
        assert!(hub_model_for(&hub, mlx, 100, Some("lora"))
            .unwrap()
            .options
            .is_empty());
        let hit = inspect_repo(&hub, mlx, None, 0, 0, &Default::default()).unwrap();
        assert!(!category_matches_files(&hit, Some("projector")));
        assert!(category_matches_files(&hit, Some("chat")));
        hub.texts.insert(
            tree_url(mlx),
            r#"[{"path":"config.json","size":2,"type":"file"},{"path":"adapters.safetensors","size":20,"type":"file"}]"#.into(),
        );
        assert!(hub_model(&hub, mlx, 100).unwrap().options.is_empty());
        let broken = SearchHit {
            files: Vec::new(),
            ..hit
        };
        let none = HashMap::new();
        assert_eq!(
            download_options(&broken, FitBudget::from(100), None, &none)[0].size_bytes,
            0
        );
        assert_eq!(fit_rank(&broken, FitBudget::from(100), None), 2);
        assert_eq!(fit_rank(&broken, FitBudget::from(100), Some("lora")), 3);
    }

    #[test]
    fn offers_models_whose_disk_backed_table_leaves_enough_memory() {
        let repo = "example/qwen-GGUF";
        let file =
            |name: &str, size: u64| format!(r#"{{"path":"{name}","size":{size},"type":"file"}}"#);
        let tree = [
            file("m-Q2_K.gguf", 8 * GIB),
            file("m-Q4_K_M.gguf", 30 * GIB),
            file("m-Q5_K_M-00001-of-00002.gguf", 20 * GIB),
            file("m-Q5_K_M-00002-of-00002.gguf", 10 * GIB),
            file("m-Q8_0.gguf", 40 * GIB),
            file("mmproj-F16.gguf", GIB),
        ]
        .join(",");
        let hub = FakeHub {
            texts: HashMap::from([
                (
                    model_url(repo),
                    format!(
                        r#"{{"id":"{repo}","tags":["gguf","vision"],"gguf":{{"architecture":"qwen4exp"}}}}"#
                    ),
                ),
                (tree_url(repo), format!("[{tree}]")),
            ]),
            files: HashMap::from([
                (
                    resolve_url(repo, "m-Q4_K_M.gguf"),
                    gguf("qwen4exp", 12 * GIB, true),
                ),
                (
                    resolve_url(repo, "m-Q5_K_M-00001-of-00002.gguf"),
                    gguf("qwen4exp", 1, true),
                ),
                (
                    resolve_url(repo, "m-Q5_K_M-00002-of-00002.gguf"),
                    gguf("", 9 * GIB, false),
                ),
            ]),
        };
        let detail = hub_model_for(&hub, repo, 33 * GIB, Some("chat")).unwrap();
        let quants: Vec<_> = detail
            .options
            .iter()
            .map(|option| option.quant.as_str())
            .collect();
        assert_eq!(quants, ["q2_k", "q4_k_m", "q5_k_m"]);
        assert!(detail.options.iter().all(|option| option.fit == "fits"));
        assert!(detail.options[2].recommended);
        assert_eq!(detail.options[1].size_bytes, 30 * GIB);
        let vision = hub_model_for(&hub, repo, 33 * GIB, Some("vision")).unwrap();
        assert_eq!(vision.options[2].fit, "tight");
        assert!(vision.options[1].recommended);
        for task in ["lora", "embedding"] {
            assert!(hub_model_for(&hub, repo, 33 * GIB, Some(task))
                .unwrap()
                .options
                .is_empty());
        }
    }

    #[test]
    fn lists_and_resolves_files_in_subfolders() {
        let repo = "example/nested";
        let image = "example/nested-sdxl";
        let tree = r#"[{"path":"Q4","type":"directory"},{"path":"Q4/model-Q4_K_M.gguf","size":10,"type":"file"},{"path":"4bit/config.json","size":2,"type":"file"},{"path":"4bit/model.safetensors","size":8,"type":"file"},{"path":"4bit/extra/x.json","size":1,"type":"file"},{"path":"../bad.gguf","size":1,"type":"file"}]"#;
        let hub = FakeHub {
            texts: HashMap::from([
                (model_url(repo), format!(r#"{{"id":"{repo}"}}"#)),
                (tree_url_recursive(repo), tree.into()),
                (model_url(image), format!(r#"{{"id":"{image}"}}"#)),
                (tree_url_recursive(image), tree.into()),
            ]),
            files: HashMap::new(),
        };
        assert_eq!(hub_files(&hub, repo).unwrap().len(), 4);
        let gguf = hub_spec(&hub, repo, Some("Q4/model-Q4_K_M.gguf")).unwrap();
        assert_eq!(gguf.format, ModelFormat::Gguf);
        assert!(gguf.url.ends_with("/resolve/main/Q4/model-Q4_K_M.gguf"));
        assert!(!gguf.filename.contains('/'));
        let mlx = hub_spec(&hub, repo, Some("4bit/config.json")).unwrap();
        assert_eq!(mlx.format, ModelFormat::Mlx);
        assert_eq!(mlx.files.len(), 2);
        assert!(mlx
            .file_url("config.json")
            .ends_with("/resolve/main/4bit/config.json"));
        assert_eq!(
            hub_spec(&hub, image, Some("Q4/model-Q4_K_M.gguf"))
                .unwrap()
                .format,
            ModelFormat::Image
        );
        assert_eq!(
            hub_spec(&hub, image, Some("4bit/model.safetensors"))
                .unwrap()
                .format,
            ModelFormat::Image
        );
        assert!(hub_spec(&hub, repo, Some("Q8/none.gguf")).is_err());
    }
}
