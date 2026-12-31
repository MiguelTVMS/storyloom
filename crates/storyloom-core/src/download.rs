use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::catalog::{model_by_id, ModelSpec};
use crate::error::{Error, Result};
use crate::fetch::{
    adopt_legacy_part, discard_partial, download_interrupted, saved_bytes, DownloadControl,
    Downloader, ResumeInfo, DOWNLOAD_CANCEL, DOWNLOAD_PAUSE, DOWNLOAD_RUN, DOWNLOAD_STOP,
};
use crate::hub::{download_hub_model_with, hub_spec};
use crate::models::{
    download_model_with, downloaded_bytes, has_partial, load_installed, prepare_resume,
    InstalledModel,
};
use crate::paths::AppPaths;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadStatus {
    pub id: Option<String>,
    pub state: String,
    pub bytes: u64,
    pub total: u64,
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<ResumeInfo>,
}

/// What a download was fetching, kept so it can continue after the app restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repo: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dest: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec: Option<ModelSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: String,
    pub name: String,
    pub state: String,
    pub bytes: u64,
    pub total: u64,
    pub error: Option<String>,
    #[serde(default)]
    pub finished_at: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<ResumeInfo>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<DownloadSource>,
}

pub const COMPLETE_HOLD_MS: i64 = 8_000;

struct Job {
    id: String,
    name: Option<String>,
    home: PathBuf,
    spec: Option<ModelSpec>,
    source: Option<DownloadSource>,
    control: DownloadControl,
    state: String,
    error: Option<String>,
    finished_at: Option<i64>,
}

fn slot() -> &'static Mutex<Option<Job>> {
    static SLOT: OnceLock<Mutex<Option<Job>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

#[cfg(test)]
pub(crate) fn download_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static TEST_LOCK: Mutex<()> = Mutex::new(());
    TEST_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn lock_job() -> Result<std::sync::MutexGuard<'static, Option<Job>>> {
    slot()
        .lock()
        .map_err(|_| Error::msg("download state is unavailable"))
}

fn history_slot() -> &'static Mutex<Vec<DownloadRecord>> {
    static HISTORY: OnceLock<Mutex<Vec<DownloadRecord>>> = OnceLock::new();
    HISTORY.get_or_init(|| Mutex::new(Vec::new()))
}

fn download_name(id: &str) -> String {
    model_by_id(id)
        .map(|spec| spec.name)
        .unwrap_or_else(|_| id.trim_start_matches("hf:").to_string())
}

fn apply_job_name(record: &mut DownloadRecord, name: Option<&str>) {
    if let Some(name) = name.map(str::trim).filter(|name| !name.is_empty()) {
        record.name = name.to_string();
    }
}

fn record_of(status: &DownloadStatus, finished_at: Option<i64>) -> Option<DownloadRecord> {
    let id = status.id.clone()?;
    if status.state == "idle" {
        return None;
    }
    Some(DownloadRecord {
        name: download_name(&id),
        id,
        state: status.state.clone(),
        bytes: status.bytes,
        total: status.total,
        error: status.error.clone(),
        finished_at: if status.state == "complete" {
            finished_at
        } else {
            None
        },
        resume: status.resume.clone(),
        source: None,
    })
}

fn job_record(job: &Job) -> Option<DownloadRecord> {
    let mut record = record_of(&status_of(job), job.finished_at)?;
    apply_job_name(&mut record, job.name.as_deref());
    record.source = job.source.clone();
    Some(record)
}

fn still_listed(record: &DownloadRecord, now: i64) -> bool {
    if record.state != "complete" {
        return true;
    }
    record
        .finished_at
        .is_some_and(|finished| now.saturating_sub(finished) < COMPLETE_HOLD_MS)
}

fn remember(record: DownloadRecord) {
    let Ok(mut history) = history_slot().lock() else {
        return;
    };
    history.retain(|item| item.id != record.id);
    history.insert(0, record);
    history.truncate(20);
}

fn remembered(id: &str) -> Option<DownloadRecord> {
    history_slot()
        .lock()
        .ok()?
        .iter()
        .find(|item| item.id == id)
        .cloned()
}

fn history_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("downloads.json")
}

fn save_history(paths: &AppPaths) {
    let Ok(history) = history_slot().lock() else {
        return;
    };
    let _ = paths.ensure_layout();
    if let Ok(text) = serde_json::to_string_pretty(&*history) {
        let _ = std::fs::write(history_path(paths), text);
    }
}

fn load_history(paths: &AppPaths) {
    let Ok(mut history) = history_slot().lock() else {
        return;
    };
    if !history.is_empty() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(history_path(paths)) else {
        return;
    };
    if let Ok(mut saved) = serde_json::from_str::<Vec<DownloadRecord>>(&text) {
        for record in saved.iter_mut().filter(|record| record.state == "running") {
            // The app closed while this download was running.
            record.state = "stopped".into();
            record.error = Some("download stopped".into());
        }
        *history = saved;
    }
}

fn source_spec(record: &DownloadRecord) -> Option<ModelSpec> {
    model_by_id(&record.id).ok().or_else(|| {
        record
            .source
            .as_ref()
            .and_then(|source| source.spec.clone())
    })
}

fn projector_partials(dest: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(crate::model_runtime::projector_dir(dest)) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let base = name.strip_suffix(".part")?;
            Some(entry.path().with_file_name(base))
        })
        .collect()
}

/// Adds the bytes of a projector left half downloaded next to a finished chat model.
fn on_disk(paths: &AppPaths, spec: &ModelSpec) -> u64 {
    let bytes = downloaded_bytes(paths, spec);
    if crate::models::split_gguf(spec) {
        let first = paths.model_path(&spec.filename).join(&spec.files[0]);
        let projector: u64 = projector_partials(&first)
            .iter()
            .map(|path| saved_bytes(path))
            .sum();
        return bytes + projector;
    }
    if spec.is_directory() || bytes > 0 {
        return bytes;
    }
    let dest = paths.model_path(&spec.filename);
    let projector: u64 = projector_partials(&dest)
        .iter()
        .map(|path| saved_bytes(path))
        .sum();
    if projector == 0 {
        return 0;
    }
    std::fs::metadata(&dest).map(|meta| meta.len()).unwrap_or(0) + projector
}

fn refresh_from_disk(paths: &AppPaths, record: &mut DownloadRecord) {
    if !matches!(record.state.as_str(), "paused" | "stopped" | "error") {
        return;
    }
    let bytes = if let Some(spec) = source_spec(record) {
        on_disk(paths, &spec)
    } else if let Some(dest) = record
        .source
        .as_ref()
        .and_then(|source| source.dest.as_ref())
    {
        saved_bytes(dest)
    } else {
        0
    };
    if bytes > 0 {
        record.bytes = bytes;
    }
}

fn partial_records(paths: &AppPaths) -> Vec<DownloadRecord> {
    crate::catalog::model_catalog()
        .into_iter()
        .chain(
            crate::model_options::extra_specs()
                .into_iter()
                .filter(|spec| !spec.id.starts_with("hf:")),
        )
        .filter_map(|spec| {
            if !has_partial(paths, &spec) {
                return None;
            }
            Some(DownloadRecord {
                bytes: downloaded_bytes(paths, &spec),
                id: spec.id,
                name: spec.name,
                state: "stopped".into(),
                total: spec.size_bytes,
                error: None,
                finished_at: None,
                resume: None,
                source: None,
            })
        })
        .collect()
}

fn idle_status() -> DownloadStatus {
    DownloadStatus {
        id: None,
        state: "idle".into(),
        bytes: 0,
        total: 0,
        error: None,
        resume: None,
    }
}

fn status_of(job: &Job) -> DownloadStatus {
    DownloadStatus {
        id: Some(job.id.clone()),
        state: job.state.clone(),
        bytes: job.control.bytes(),
        total: job.control.total(),
        error: job.error.clone(),
        resume: job.control.resume_info(),
    }
}

pub fn download_status() -> DownloadStatus {
    match lock_job() {
        Ok(guard) => guard.as_ref().map(status_of).unwrap_or_else(idle_status),
        Err(_) => idle_status(),
    }
}

pub fn list_downloads(paths: &AppPaths) -> Vec<DownloadRecord> {
    load_history(paths);
    let mut records = Vec::new();
    let current = lock_job().ok().and_then(|guard| {
        guard
            .as_ref()
            .and_then(|job| Some((job_record(job)?, job.spec.clone())))
    });
    if let Some((mut record, spec)) = current {
        if let Some(spec) = spec.or_else(|| model_by_id(&record.id).ok()) {
            if record.total == 0 {
                record.total = spec.size_bytes;
            }
        }
        records.push(record);
    }
    if let Ok(history) = history_slot().lock() {
        for item in history.iter() {
            if records.iter().any(|known| known.id == item.id) {
                continue;
            }
            records.push(item.clone());
        }
    }
    for record in records.iter_mut() {
        refresh_from_disk(paths, record);
    }
    for item in partial_records(paths) {
        if records.iter().any(|known| known.id == item.id) {
            continue;
        }
        records.push(item);
    }
    let now = crate::store::now_ms();
    records.retain(|record| still_listed(record, now));
    records
}

/// The source a listed download started from.
pub fn download_source(paths: &AppPaths, id: &str) -> Option<DownloadSource> {
    load_history(paths);
    let current = lock_job().ok().and_then(|guard| {
        guard
            .as_ref()
            .filter(|job| job.id == id)
            .and_then(|job| job.source.clone())
    });
    current.or_else(|| remembered(id).and_then(|record| record.source))
}

/// The repository and file a `hf:` download id stands for.
pub fn hub_target(paths: &AppPaths, id: &str) -> Option<(String, Option<String>)> {
    let rest = id.strip_prefix("hf:")?;
    if let Some(source) = download_source(paths, id) {
        if let Some(repo) = source.repo {
            return Some((repo, source.file));
        }
    }
    let Some((kind, named)) = rest.split_once(':') else {
        return Some((rest.to_string(), None));
    };
    let (repo, file) = match named.split_once(':') {
        Some((repo, file)) => (repo, Some(file)),
        None => (named, None),
    };
    let file = match (kind, file) {
        ("gguf", file) => file.map(str::to_string),
        ("mlx", Some(folder)) => Some(format!("{folder}/config.json")),
        ("image", Some(nested)) if !nested.ends_with(".gguf") => {
            Some(format!("{nested}/config.json"))
        }
        ("image", Some(named)) if crate::download_options::shard_of(named).is_some() => {
            Some(named.to_string())
        }
        ("image", Some(named)) => named
            .strip_prefix(&format!("{}-", repo.replace('/', "--")))
            .map(str::to_string),
        _ => None,
    };
    Some((repo.to_string(), file))
}

pub fn download_running_for(paths: &AppPaths, id: &str) -> bool {
    lock_job()
        .ok()
        .and_then(|guard| {
            guard
                .as_ref()
                .map(|job| job.state == "running" && job.id == id && job.home == paths.home)
        })
        .unwrap_or(false)
}

fn begin(paths: &AppPaths, id: &str, spec: Option<ModelSpec>) -> Result<DownloadControl> {
    load_history(paths);
    let mut guard = lock_job()?;
    if guard.as_ref().is_some_and(|job| job.state == "running") {
        return Err(Error::msg("a download is already running"));
    }
    if let Some(previous) = guard.as_ref().and_then(job_record) {
        remember(previous);
    }
    let control = DownloadControl::new();
    control.request(DOWNLOAD_RUN);
    if let Some(spec) = spec.as_ref() {
        if spec.size_bytes > 0 {
            control.set_total(spec.size_bytes);
        }
        prepare_resume(paths, spec, Some(&control));
    }
    let job = Job {
        id: id.to_string(),
        name: None,
        home: paths.home.clone(),
        spec,
        source: None,
        control: control.clone(),
        state: "running".into(),
        error: None,
        finished_at: None,
    };
    *guard = Some(job);
    drop(guard);
    persist_running(paths);
    crate::logging::event(
        paths,
        "core",
        "download",
        crate::logging::LogLevel::Info,
        "start",
        Some(id),
    );
    Ok(control)
}

/// Saves the running download, so an app restart still lists it.
fn persist_running(paths: &AppPaths) {
    let record = lock_job()
        .ok()
        .and_then(|guard| guard.as_ref().and_then(job_record));
    if let Some(record) = record {
        remember(record);
        save_history(paths);
    }
}

fn describe(paths: &AppPaths, name: Option<&str>, source: DownloadSource) {
    if let Ok(mut guard) = lock_job() {
        if let Some(job) = guard.as_mut() {
            if let Some(name) = name {
                job.name = Some(name.to_string());
            }
            job.source = Some(source);
        }
    }
    persist_running(paths);
}

fn settle(paths: &AppPaths, outcome: std::result::Result<u64, String>) {
    let record = {
        let Ok(mut guard) = lock_job() else {
            return;
        };
        let Some(job) = guard.as_mut() else {
            return;
        };
        match outcome {
            Ok(size) => {
                job.state = "complete".into();
                job.error = None;
                job.control.set_bytes(size);
                if job.control.total() == 0 {
                    job.control.set_total(size);
                }
                job.finished_at = Some(crate::store::now_ms());
            }
            Err(text) => {
                job.state = if text.contains("download paused") {
                    "paused".into()
                } else if text.contains("download stopped") {
                    "stopped".into()
                } else if text.contains("download cancelled") {
                    job.control.clear_resume();
                    "cancelled".into()
                } else {
                    "error".into()
                };
                job.error = Some(text);
            }
        }
        job_record(job)
    };
    if let Some(record) = record {
        let phase = match record.state.as_str() {
            "complete" => "success",
            "paused" => "paused",
            "stopped" => "stopped",
            "cancelled" => "cancelled",
            _ => "error",
        };
        let level = if phase == "error" {
            crate::logging::LogLevel::Error
        } else {
            crate::logging::LogLevel::Info
        };
        crate::logging::event(paths, "core", "download", level, phase, Some(&record));
        remember(record);
        save_history(paths);
    }
}

fn file_source(url: &str, dest: &Path) -> DownloadSource {
    let (repo, file) = url
        .strip_prefix("https://huggingface.co/")
        .and_then(|rest| rest.split_once("/resolve/main/"))
        .map(|(repo, file)| (Some(repo.to_string()), Some(file.to_string())))
        .unwrap_or_default();
    DownloadSource {
        repo,
        file,
        dest: Some(dest.to_path_buf()),
        spec: None,
    }
}

/// Download one file and keep the transfer on the Model files list.
pub fn run_file_download(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    id: &str,
    name: &str,
    url: &str,
    dest: &Path,
    total: u64,
) -> Result<u64> {
    let control = begin(paths, id, None)?;
    if total > 0 {
        control.set_total(total);
    }
    adopt_legacy_part(dest);
    control.expect_resume(dest);
    describe(paths, Some(name), file_source(url, dest));
    let result = downloader.download_with(url, dest, Some(&control));
    settle(
        paths,
        result.as_ref().copied().map_err(|err| err.to_string()),
    );
    result
}

fn finish(paths: &AppPaths, result: &Result<InstalledModel>) {
    settle(
        paths,
        result
            .as_ref()
            .map(|model| model.size_bytes)
            .map_err(|err| err.to_string()),
    );
}

fn signal_running(signal: u8, id: Option<&str>) -> Result<DownloadStatus> {
    let mut guard = lock_job()?;
    let Some(job) = guard.as_mut() else {
        return Err(Error::msg("no download is running"));
    };
    if job.state != "running" {
        return Err(Error::msg("no download is running"));
    }
    if id.is_some_and(|wanted| wanted != job.id) {
        return Err(Error::msg("that download is not running"));
    }
    job.control.request(signal);
    Ok(status_of(job))
}

pub fn pause_download() -> Result<DownloadStatus> {
    pause_download_for(None)
}

pub fn pause_download_for(id: Option<&str>) -> Result<DownloadStatus> {
    signal_running(DOWNLOAD_PAUSE, id)
}

pub fn stop_download() -> Result<DownloadStatus> {
    stop_download_for(None)
}

pub fn stop_download_for(id: Option<&str>) -> Result<DownloadStatus> {
    signal_running(DOWNLOAD_STOP, id)
}

fn wait_until_idle() {
    for _ in 0..200 {
        let running = lock_job()
            .ok()
            .and_then(|guard| guard.as_ref().map(|job| job.state == "running"))
            .unwrap_or(false);
        if !running {
            return;
        }
        thread::sleep(Duration::from_millis(25));
    }
}

fn clear_partials(paths: &AppPaths, spec: &ModelSpec) {
    let dest = paths.model_path(&spec.filename);
    let installed = load_installed(paths)
        .unwrap_or_default()
        .iter()
        .any(|item| item.id == spec.id);
    prepare_resume(paths, spec, None);
    if spec.is_directory() {
        for file in &spec.files {
            discard_partial(&dest.join(file));
        }
        if crate::models::split_gguf(spec) {
            for path in projector_partials(&dest.join(&spec.files[0])) {
                discard_partial(&path);
            }
        }
        if !installed {
            let _ = std::fs::remove_dir_all(&dest);
        }
        return;
    }
    discard_partial(&dest);
    for path in projector_partials(&dest) {
        discard_partial(&path);
    }
    if !installed && dest.is_file() {
        let _ = std::fs::remove_file(&dest);
    }
}

fn clear_download(paths: &AppPaths, id: &str, only_uninstalled: bool) {
    let source = download_source(paths, id).unwrap_or_default();
    if let Some(dest) = source
        .dest
        .as_ref()
        .filter(|dest| dest.starts_with(&paths.home))
    {
        discard_partial(dest);
    }
    let current = lock_job().ok().and_then(|guard| {
        guard
            .as_ref()
            .filter(|job| job.id == id)
            .and_then(|job| job.spec.clone())
    });
    let Some(spec) = current.or_else(|| model_by_id(id).ok()).or(source.spec) else {
        return;
    };
    let installed = load_installed(paths)
        .unwrap_or_default()
        .iter()
        .any(|item| item.id == spec.id);
    if !(only_uninstalled && installed) {
        clear_partials(paths, &spec);
    }
}

pub fn cancel_download(paths: &AppPaths) -> Result<DownloadStatus> {
    cancel_download_for(paths, None)
}

pub fn cancel_download_for(paths: &AppPaths, id: Option<&str>) -> Result<DownloadStatus> {
    load_history(paths);
    let running = {
        let mut guard = lock_job()?;
        match guard.as_mut() {
            Some(job) if job.state == "running" && id.map_or(true, |wanted| wanted == job.id) => {
                job.control.request(DOWNLOAD_CANCEL);
                true
            }
            Some(job) if id.map_or(true, |wanted| wanted == job.id) => false,
            Some(job) if job.state != "running" => false,
            Some(_) => return Err(Error::msg("that download is not active")),
            None => false,
        }
    };
    if running {
        wait_until_idle();
    }
    let target = id
        .map(str::to_string)
        .or_else(|| download_status().id)
        .ok_or_else(|| Error::msg("no download to cancel"))?;
    let known = download_status().id.as_deref() == Some(target.as_str())
        || list_downloads(paths).iter().any(|item| item.id == target)
        || model_by_id(&target)
            .ok()
            .is_some_and(|spec| has_partial(paths, &spec));
    if !known {
        return Err(Error::msg("no download to cancel"));
    }
    let source = download_source(paths, &target);
    let name = remembered(&target).map(|record| record.name);
    clear_download(paths, &target, false);
    let status = {
        let mut guard = lock_job()?;
        if let Some(job) = guard.as_mut().filter(|job| job.id == target) {
            job.state = "cancelled".into();
            job.error = Some("download cancelled".into());
            job.control.set_bytes(0);
            job.control.clear_resume();
            status_of(job)
        } else {
            DownloadStatus {
                id: Some(target.clone()),
                state: "cancelled".into(),
                bytes: 0,
                total: model_by_id(&target)
                    .ok()
                    .or_else(|| source.as_ref().and_then(|source| source.spec.clone()))
                    .map(|spec| spec.size_bytes)
                    .unwrap_or(0),
                error: Some("download cancelled".into()),
                resume: None,
            }
        }
    };
    let saved = lock_job().ok().and_then(|guard| {
        guard
            .as_ref()
            .filter(|job| job.id == target)
            .and_then(job_record)
    });
    if let Some(mut record) = saved.or_else(|| record_of(&status, None)) {
        if record.source.is_none() {
            record.source = source;
            apply_job_name(&mut record, name.as_deref());
        }
        remember(record);
        save_history(paths);
    }
    Ok(status)
}

fn forget_download(paths: &AppPaths, id: &str) {
    if let Ok(mut history) = history_slot().lock() {
        history.retain(|item| item.id != id);
    }
    if let Ok(mut guard) = lock_job() {
        if guard
            .as_ref()
            .is_some_and(|job| job.id == id && job.state != "running")
        {
            *guard = None;
        }
    }
    save_history(paths);
}

pub fn delete_download(paths: &AppPaths, id: &str) -> Result<()> {
    let listed = list_downloads(paths).iter().any(|item| item.id == id);
    let running =
        download_status().id.as_deref() == Some(id) && download_status().state == "running";
    if !listed && !running {
        return Err(Error::msg("no download to delete"));
    }
    if running
        || list_downloads(paths).iter().any(|item| {
            item.id == id && matches!(item.state.as_str(), "running" | "paused" | "stopped")
        })
    {
        if cancel_download_for(paths, Some(id)).is_err() && !running {
            clear_download(paths, id, false);
        }
    } else {
        clear_download(paths, id, true);
    }
    forget_download(paths, id);
    Ok(())
}

pub fn run_catalog_download(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    id: &str,
) -> Result<InstalledModel> {
    let spec = if crate::mock::is_mock_model(id) {
        None
    } else {
        Some(model_by_id(id)?)
    };
    let control = begin(paths, id, spec)?;
    let result = download_model_with(paths, downloader, id, Some(&control));
    if result
        .as_ref()
        .err()
        .is_some_and(|error| error.to_string().contains("download cancelled"))
    {
        if let Ok(spec) = model_by_id(id) {
            clear_partials(paths, &spec);
        }
    }
    finish(paths, &result);
    result
}

pub fn run_hub_download(
    paths: &AppPaths,
    downloader: &dyn Downloader,
    repo: &str,
    file: Option<&str>,
) -> Result<InstalledModel> {
    let id = format!("hf:{repo}");
    let spec = hub_spec(downloader, repo, file).ok();
    let source = DownloadSource {
        repo: Some(repo.to_string()),
        file: file.map(str::to_string),
        dest: None,
        spec: spec.clone(),
    };
    let control = begin(paths, &id, spec)?;
    describe(paths, None, source.clone());
    let result = download_hub_model_with(paths, downloader, repo, file, Some(&control));
    if result
        .as_ref()
        .err()
        .is_some_and(|error| error.to_string().contains("download cancelled"))
    {
        if let Some(spec) = source.spec.as_ref() {
            clear_partials(paths, spec);
        }
    }
    finish(paths, &result);
    result
}

pub fn download_was_interrupted(error: &Error) -> bool {
    download_interrupted(error)
}

#[cfg(test)]
pub fn reset_download_session() {
    if let Ok(mut guard) = lock_job() {
        *guard = None;
    }
    if let Ok(mut history) = history_slot().lock() {
        history.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{model_by_id, SMOKE_MODEL_ID};
    use crate::models::list_models;
    use std::collections::HashMap;
    use tempfile::tempdir;

    struct FakeDownloader {
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for FakeDownloader {
        fn download(&self, url: &str, dest: &std::path::Path) -> Result<u64> {
            let bytes = self
                .files
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg("missing fixture"))?;
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(dest, &bytes)?;
            Ok(bytes.len() as u64)
        }
    }

    #[test]
    fn catalog_download_can_pause_resume_stop_and_cancel() {
        let _guard = download_test_lock();
        reset_download_session();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let spec = model_by_id(SMOKE_MODEL_ID).unwrap();
        let payload = vec![7_u8; (spec.size_bytes / 2) as usize + 8];
        let downloader = FakeDownloader {
            files: HashMap::from([(spec.url.clone(), payload.clone())]),
        };
        assert_eq!(download_status().state, "idle");
        assert!(pause_download().is_err());
        assert!(stop_download().is_err());
        assert!(cancel_download(&paths).is_err());

        let installed = run_catalog_download(&paths, &downloader, SMOKE_MODEL_ID).unwrap();
        assert_eq!(installed.size_bytes, payload.len() as u64);
        assert_eq!(download_status().state, "complete");
        assert!(list_models(&paths).unwrap()[0].installed);
        assert!(list_downloads(&paths)
            .iter()
            .any(|item| item.id == SMOKE_MODEL_ID && item.state == "complete"));
        let past = crate::store::now_ms() - COMPLETE_HOLD_MS - 1;
        if let Ok(mut history) = history_slot().lock() {
            for item in history.iter_mut() {
                if item.state == "complete" {
                    item.finished_at = Some(past);
                }
            }
        }
        if let Ok(mut guard) = lock_job() {
            if let Some(job) = guard.as_mut() {
                job.finished_at = Some(past);
            }
        }
        assert!(!list_downloads(&paths)
            .iter()
            .any(|item| item.id == SMOKE_MODEL_ID && item.state == "complete"));
        assert!(list_models(&paths).unwrap()[0].installed);

        reset_download_session();
        let paused = DownloadControl::new();
        paused.request(DOWNLOAD_PAUSE);
        let other = tempdir().unwrap();
        let other_paths = AppPaths::from_home(other.path());
        assert!(
            download_model_with(&other_paths, &downloader, SMOKE_MODEL_ID, Some(&paused)).is_err()
        );
        assert!(!list_models(&other_paths).unwrap()[0].installed);

        let part = crate::fetch::part_path(&other_paths.model_path(&spec.filename));
        std::fs::create_dir_all(part.parent().unwrap()).unwrap();
        std::fs::write(&part, b"partial").unwrap();
        let control = begin(&other_paths, SMOKE_MODEL_ID, Some(spec.clone())).unwrap();
        control.request(DOWNLOAD_STOP);
        let stopped =
            download_model_with(&other_paths, &downloader, SMOKE_MODEL_ID, Some(&control));
        finish(&other_paths, &stopped);
        assert!(stopped
            .unwrap_err()
            .to_string()
            .contains("download stopped"));
        assert_eq!(download_status().state, "stopped");
        assert!(part.is_file());
        let listed = list_downloads(&other_paths);
        assert_eq!(listed[0].id, SMOKE_MODEL_ID);
        assert_eq!(listed[0].state, "stopped");
        assert!(listed[0].bytes > 0);

        let cancelled = cancel_download_for(&other_paths, Some(SMOKE_MODEL_ID)).unwrap();
        assert_eq!(cancelled.state, "cancelled");
        assert!(!part.exists());
        assert_eq!(list_downloads(&other_paths)[0].state, "cancelled");

        reset_download_session();
        assert!(run_catalog_download(&paths, &downloader, "missing").is_err());
        assert!(download_was_interrupted(&Error::msg("download paused")));
        assert!(!download_was_interrupted(&Error::msg("network failed")));

        let begun = begin(&other_paths, SMOKE_MODEL_ID, Some(spec.clone())).unwrap();
        assert!(run_catalog_download(&other_paths, &downloader, SMOKE_MODEL_ID).is_err());
        begun.request(DOWNLOAD_CANCEL);
        finish(&other_paths, &Err(Error::msg("download cancelled")));
        assert_eq!(cancel_download(&other_paths).unwrap().state, "cancelled");
        reset_download_session();
        assert!(pause_download_for(Some(SMOKE_MODEL_ID)).is_err());
        assert!(cancel_download_for(&other_paths, Some("missing-download")).is_err());

        reset_download_session();
        let part = crate::fetch::part_path(&other_paths.model_path(&spec.filename));
        std::fs::write(&part, b"partial").unwrap();
        let listed = list_downloads(&other_paths);
        assert!(listed.iter().any(|item| item.id == SMOKE_MODEL_ID));
        delete_download(&other_paths, SMOKE_MODEL_ID).unwrap();
        assert!(!part.exists());
        assert!(!list_downloads(&other_paths)
            .iter()
            .any(|item| item.id == SMOKE_MODEL_ID));
        assert!(delete_download(&other_paths, "missing-download").is_err());
        reset_download_session();
    }

    struct LocalHub {
        base: String,
        texts: HashMap<String, String>,
    }

    impl Downloader for LocalHub {
        fn download(&self, url: &str, dest: &Path) -> Result<u64> {
            self.download_with(url, dest, None)
        }

        fn download_with(
            &self,
            url: &str,
            dest: &Path,
            control: Option<&DownloadControl>,
        ) -> Result<u64> {
            let (_, file) = url.split_once("/resolve/main/").unwrap();
            crate::fetch::HttpDownloader.download_with(
                &format!("{}/{file}", self.base),
                dest,
                control,
            )
        }

        fn get_text(&self, url: &str) -> Result<String> {
            self.texts
                .get(url)
                .cloned()
                .ok_or_else(|| Error::msg(format!("missing text {url}")))
        }
    }

    fn hub(
        repo: &str,
        info: &str,
        files: &[(&str, usize)],
    ) -> (LocalHub, crate::fetch::test_server::FileServer) {
        let tree: Vec<_> = files
            .iter()
            .map(|(name, size)| serde_json::json!({"path": name, "size": size, "type": "file"}))
            .collect();
        let tree = serde_json::to_string(&tree).unwrap();
        let api = format!("https://huggingface.co/api/models/{repo}");
        let server = crate::fetch::test_server::serve_files(
            files
                .iter()
                .map(|(name, size)| (name.to_string(), vec![5_u8; *size]))
                .collect(),
        );
        let local = LocalHub {
            base: server.base.clone(),
            texts: HashMap::from([
                (api.clone(), info.to_string()),
                (format!("{api}/tree/main"), tree.clone()),
                (format!("{api}/tree/main?recursive=true"), tree),
            ]),
        };
        (local, server)
    }

    #[test]
    fn multi_file_and_nested_downloads_continue_after_a_restart() {
        let _guard = download_test_lock();
        reset_download_session();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let repo = "example/nested";
        let (local, server) = hub(
            repo,
            r#"{"id":"example/nested","tags":["mlx"],"library_name":"mlx"}"#,
            &[
                ("weights/4bit/config.json", 4),
                ("weights/4bit/model.safetensors", 40),
                ("weights/4bit/tokenizer.json", 4),
            ],
        );
        let id = format!("hf:{repo}");
        *server.cut_after.lock().unwrap() = Some(10);
        assert!(run_hub_download(&paths, &local, repo, Some("weights/4bit/config.json")).is_err());
        let failed = download_status();
        assert_eq!(failed.state, "error");
        assert_eq!(failed.bytes, 14);

        // Simulate the app closing while the download runs.
        let mut saved: Vec<DownloadRecord> =
            serde_json::from_str(&std::fs::read_to_string(history_path(&paths)).unwrap()).unwrap();
        saved[0].state = "running".into();
        saved[0].bytes = 0;
        std::fs::write(history_path(&paths), serde_json::to_string(&saved).unwrap()).unwrap();
        reset_download_session();
        let listed = list_downloads(&paths);
        assert_eq!(listed[0].state, "stopped");
        assert_eq!(listed[0].bytes, 14);

        let (again, file) = hub_target(&paths, &id).unwrap();
        assert_eq!(file.as_deref(), Some("weights/4bit/config.json"));
        let model = run_hub_download(&paths, &local, &again, file.as_deref()).unwrap();
        assert_eq!(model.size_bytes, 48);
        assert_eq!(download_status().resume.unwrap().from_bytes, 14);
        let requests = server.requests.lock().unwrap().clone();
        assert_eq!(requests[2], ("weights/4bit/model.safetensors".into(), 10));
        assert_eq!(requests.len(), 4);

        reset_download_session();
        let embed = "example/embed";
        let (mut local, server) = hub(
            embed,
            r#"{"id":"example/embed","pipeline_tag":"feature-extraction"}"#,
            &[
                ("config.json", 4),
                ("tokenizer.json", 4),
                ("onnx/model.onnx", 40),
            ],
        );
        local.texts.insert(
            format!("https://huggingface.co/api/models/{embed}/tree/main"),
            "[]".into(),
        );
        *server.cut_after.lock().unwrap() = Some(10);
        assert!(run_hub_download(&paths, &local, embed, None).is_err());
        let spec = hub_spec(&local, embed, None).unwrap();
        let nested = paths.model_path(&spec.filename).join("onnx/model.onnx");
        assert_eq!(saved_bytes(&nested), 10);
        reset_download_session();
        let cancelled = cancel_download_for(&paths, Some("hf:example/embed")).unwrap();
        assert_eq!(cancelled.total, 48);
        assert_eq!(saved_bytes(&nested), 0);

        *server.cut_after.lock().unwrap() = Some(10);
        assert!(run_hub_download(&paths, &local, embed, None).is_err());
        run_hub_download(&paths, &local, embed, None).unwrap();
        assert!(server
            .requests
            .lock()
            .unwrap()
            .contains(&("onnx/model.onnx".into(), 10)));
        reset_download_session();
    }

    #[test]
    fn split_models_track_their_shards_and_projector() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let repo = "example/split";
        let (local, _) = hub(
            repo,
            r#"{"id":"example/split","tags":["gguf"]}"#,
            &[("m-00001-of-00002.gguf", 8), ("m-00002-of-00002.gguf", 8)],
        );
        let spec = hub_spec(&local, repo, None).unwrap();
        let first = paths.model_path(&spec.filename).join(&spec.files[0]);
        let projector = crate::model_runtime::projector_dir(&first).join("mmproj.gguf");
        std::fs::create_dir_all(projector.parent().unwrap()).unwrap();
        std::fs::write(&first, [1_u8; 8]).unwrap();
        std::fs::write(crate::fetch::part_path(&projector), [1_u8; 4]).unwrap();
        assert_eq!(on_disk(&paths, &spec), 12);
        clear_partials(&paths, &spec);
        assert!(!first.exists());
        assert_eq!(saved_bytes(&projector), 0);
    }

    #[test]
    fn single_file_and_projector_downloads_remember_their_source() {
        let _guard = download_test_lock();
        reset_download_session();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let repo = "example/seeing";
        let (local, server) = hub(
            repo,
            r#"{"id":"example/seeing","tags":["gguf","image-text-to-text"]}"#,
            &[("model-Q8_0.gguf", 8), ("mmproj-F16.gguf", 40)],
        );
        let spec = hub_spec(&local, repo, Some("model-Q8_0.gguf")).unwrap();
        let dest = paths.model_path(&spec.filename);
        let projector = crate::model_runtime::projector_dir(&dest).join("mmproj-F16.gguf");
        *server.cut_after.lock().unwrap() = Some(10);
        // A projector failure does not fail the chat model, but its bytes stay.
        run_hub_download(&paths, &local, repo, Some("model-Q8_0.gguf")).unwrap();
        assert_eq!(on_disk(&paths, &spec), 18);
        run_hub_download(&paths, &local, repo, Some("model-Q8_0.gguf")).unwrap();
        assert_eq!(download_status().resume.unwrap().from_bytes, 18);
        assert!(projector.is_file());

        let part = paths.models_dir().join("parts/vae.safetensors");
        let url = crate::image_layout::companion_url(repo, "mmproj-F16.gguf");
        *server.cut_after.lock().unwrap() = Some(10);
        assert!(
            run_file_download(&paths, &local, "image-part|m|vae", "VAE", &url, &part, 40).is_err()
        );
        reset_download_session();
        let listed = list_downloads(&paths);
        let record = listed
            .iter()
            .find(|item| item.id == "image-part|m|vae")
            .unwrap();
        assert_eq!(record.bytes, 10);
        assert_eq!(record.source.as_ref().unwrap().repo.as_deref(), Some(repo));
        run_file_download(&paths, &local, "image-part|m|vae", "VAE", &url, &part, 40).unwrap();
        assert_eq!(download_status().resume.unwrap().from_bytes, 10);

        let other = paths.models_dir().join("parts/other.bin");
        *server.cut_after.lock().unwrap() = Some(10);
        assert!(run_file_download(&paths, &local, "other", "Other", &url, &other, 40).is_err());
        let control = begin(&paths, "image-part|m|vae", None).unwrap();
        control.request(DOWNLOAD_STOP);
        settle(&paths, Err("download stopped".into()));
        delete_download(&paths, "other").unwrap();
        assert_eq!(saved_bytes(&other), 0);

        std::fs::write(crate::fetch::part_path(&projector), b"abc").unwrap();
        clear_partials(&paths, &spec);
        assert_eq!(saved_bytes(&projector), 0);
        assert!(file_source("http://example.test/a", &part).repo.is_none());
        reset_download_session();
    }

    #[test]
    fn directory_models_count_saved_files_and_adopt_older_partials() {
        let _guard = download_test_lock();
        reset_download_session();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mut spec = model_by_id(crate::catalog::MLX_SMOKE_MODEL_ID).unwrap();
        spec.files = vec!["config.json".into(), "sub/model.safetensors".into()];
        let dest = paths.model_path(&spec.filename);
        let weights = dest.join("sub/model.safetensors");
        std::fs::create_dir_all(weights.parent().unwrap()).unwrap();
        std::fs::write(dest.join("config.json"), b"{}").unwrap();
        std::fs::write(crate::fetch::legacy_part_path(&weights), b"abc").unwrap();
        assert!(has_partial(&paths, &spec));
        let control = begin(&paths, &spec.id, Some(spec.clone())).unwrap();
        prepare_resume(&paths, &spec, Some(&control));
        assert_eq!(control.bytes(), 5);
        assert_eq!(control.resume_info().unwrap().from_bytes, 5);
        discard_partial(&weights);
        std::fs::write(&weights, b"abcdef").unwrap();
        let done = DownloadControl::new();
        prepare_resume(&paths, &spec, Some(&done));
        assert_eq!(done.bytes(), 8);
        assert!(done.resume_info().is_none());
        reset_download_session();
    }

    #[test]
    fn hub_ids_name_their_repository_and_file() {
        let _guard = download_test_lock();
        reset_download_session();
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let target = |id: &str| hub_target(&paths, id).unwrap();
        let some = |file: &str| Some(file.to_string());
        assert!(hub_target(&paths, SMOKE_MODEL_ID).is_none());
        assert_eq!(target("hf:a/b"), ("a/b".into(), None));
        assert_eq!(target("hf:gguf:a/b:x/y.gguf").1, some("x/y.gguf"));
        assert_eq!(target("hf:mlx:a/b:four").1, some("four/config.json"));
        assert_eq!(target("hf:image:a/b:four").1, some("four/config.json"));
        assert_eq!(target("hf:image:a/b:a--b-m.gguf").1, some("m.gguf"));
        assert_eq!(target("hf:embed:a/b"), ("a/b".into(), None));
    }
}
