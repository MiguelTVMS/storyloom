use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::catalog::ModelFormat;
use crate::embed::{Embedder, HashEmbedder, MOCK_EMBED_MODEL_ID};
use crate::error::{Error, Result};
use crate::fetch::Downloader;
use crate::hub;
use crate::models::{load_installed, model_present, InstalledModel};
use crate::paths::AppPaths;
use crate::runners::{installed_runner, load_installed as load_runners};
use crate::scheduler::{self, Job, Kind, MemoryDecision};
use crate::settings::Settings;
use crate::store;

pub const DEFAULT_EMBED_REPO: &str = "intfloat/multilingual-e5-small";
pub const DEFAULT_EMBED_NAME: &str = "multilingual-e5-small";

const EMBED_SCRIPT: &str = r#"
import json, sys
from pathlib import Path
import numpy as np
import onnxruntime as ort
import tokenizers

model_dir = Path(sys.argv[1])
max_length = int(sys.argv[2]) if len(sys.argv) > 2 else 512
pooling = sys.argv[3] if len(sys.argv) > 3 else "mean"
payload = json.loads(sys.stdin.buffer.read().decode("utf-8"))
tokenizer = tokenizers.Tokenizer.from_file(str(model_dir / "tokenizer.json"))
if hasattr(tokenizer, "compile"):
    tokenizer.truncation = tokenizers.Truncation(max_length=max_length)
    tokenizer.padding = None
    tokenizer = tokenizer.compile()
else:
    tokenizer.enable_truncation(max_length=max_length)
    tokenizer.no_padding()
opts = ort.SessionOptions()
opts.intra_op_num_threads = int(sys.argv[4]) if len(sys.argv) > 4 else 1
opts.inter_op_num_threads = 1
session = ort.InferenceSession(str(model_dir / "onnx" / "model.onnx"), sess_options=opts, providers=["CPUExecutionProvider"])
inputs = {item.name for item in session.get_inputs()}
vectors = []
for text in payload:
    encoded = tokenizer.encode(text)
    ids = np.array([encoded.ids], dtype=np.int64)
    mask = np.array([encoded.attention_mask], dtype=np.int64)
    feeds = {}
    if "input_ids" in inputs:
        feeds["input_ids"] = ids
    if "attention_mask" in inputs:
        feeds["attention_mask"] = mask
    if "token_type_ids" in inputs:
        feeds["token_type_ids"] = np.zeros_like(ids)
    hidden = session.run(None, feeds)[0]
    weights = mask[..., None]
    summed = (hidden * weights).sum(axis=1)
    counts = np.clip(weights.sum(axis=1), 1e-9, None)
    vector = summed / counts
    if pooling == "cls":
        vector = hidden[:, 0]
    elif pooling == "last":
        vector = hidden[:, -1]
    norm = np.linalg.norm(vector, axis=1, keepdims=True)
    vector = vector / np.clip(norm, 1e-9, None)
    vectors.append(vector[0].astype(float).tolist())
print(json.dumps(vectors))
"#;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryEmbeddingPlan {
    pub needed: bool,
    pub available: bool,
    pub name: String,
    pub repo: String,
    #[serde(default)]
    pub error: Option<String>,
}

pub fn mocks_skip_download(paths: &AppPaths) -> Result<bool> {
    Ok(Settings::load(paths)?.use_mock || crate::mock::mock_requested())
}

pub fn installed_embedding_model(paths: &AppPaths) -> Result<Option<InstalledModel>> {
    let settings = Settings::load(paths)?;
    let installed = load_installed(paths)?;
    let chosen = crate::network::routes::owner_id(settings.embedding_model_id.trim());
    if !chosen.is_empty() {
        if let Some(model) = installed
            .iter()
            .find(|item| item.id == chosen && usable_embedding(item))
        {
            return Ok(Some(model.clone()));
        }
    }
    Ok(installed.into_iter().find(usable_embedding))
}

pub(crate) fn usable_embedding(model: &InstalledModel) -> bool {
    if !model_present(model) {
        return false;
    }
    if model.format == ModelFormat::Embedding {
        return model.path.join("onnx").join("model.onnx").is_file()
            || model.path.join("model.safetensors").is_file();
    }
    model.format == ModelFormat::Gguf && looks_like_embedding(&model.id, &model.name)
}

pub(crate) fn looks_like_embedding(id: &str, name: &str) -> bool {
    let blob = format!("{id} {name}").to_ascii_lowercase();
    blob.contains("embed")
        || blob.contains("bge-")
        || blob.contains("e5-")
        || blob.contains("gte-")
        || blob.contains("minilm")
}

pub fn default_model_available(client: &dyn Downloader) -> bool {
    client
        .get_text(&format!(
            "https://huggingface.co/api/models/{}",
            DEFAULT_EMBED_REPO
        ))
        .ok()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .is_some_and(|info| {
            info.get("id").and_then(|value| value.as_str()) == Some(DEFAULT_EMBED_REPO)
                && info.get("private").and_then(|value| value.as_bool()) != Some(true)
        })
}

pub fn memory_embedding_plan(
    paths: &AppPaths,
    client: &dyn Downloader,
) -> Result<MemoryEmbeddingPlan> {
    if Settings::load(paths)?.cleared("embedding")
        || hosted_embedding(paths)?.is_some()
        || remote_embedding(paths)?.is_some()
        || routed_embedding(paths)?.is_some()
        || mocks_skip_download(paths)?
        || installed_embedding_model(paths)?.is_some()
        || crate::app::require_local(paths).is_err()
    {
        return Ok(MemoryEmbeddingPlan {
            needed: false,
            available: true,
            name: DEFAULT_EMBED_NAME.into(),
            repo: DEFAULT_EMBED_REPO.into(),
            error: store::embedding_error(paths)?,
        });
    }
    Ok(MemoryEmbeddingPlan {
        needed: true,
        available: default_model_available(client),
        name: DEFAULT_EMBED_NAME.into(),
        repo: DEFAULT_EMBED_REPO.into(),
        error: store::embedding_error(paths)?,
    })
}

pub fn ensure_memory_embedding(
    paths: &AppPaths,
    client: &dyn Downloader,
) -> Result<Option<InstalledModel>> {
    if Settings::load(paths)?.cleared("embedding") {
        return Ok(None);
    }
    if let Some(id) = hosted_embedding(paths)? {
        let model = crate::providers::model(paths, &id)?;
        store::set_embedding_model(paths, &id)?;
        return Ok(Some(model));
    }
    if let Some(id) = routed_embedding(paths)? {
        let owner = crate::network::routes::owner_id(&id);
        let local = installed_embedding_model(paths)?.filter(|model| model.id == owner);
        let stored = if local.is_some() && !mocks_skip_download(paths)? {
            owner
        } else {
            &id
        };
        store::set_embedding_model(paths, stored)?;
        return Ok(Some(InstalledModel {
            name: stored.into(),
            id: stored.into(),
            format: ModelFormat::Embedding,
            path: PathBuf::new(),
            size_bytes: 0,
        }));
    }
    if let Some(id) = remote_embedding(paths)? {
        store::set_embedding_model(paths, &id)?;
        return Ok(Some(InstalledModel {
            name: id.clone(),
            id,
            format: ModelFormat::Embedding,
            path: PathBuf::new(),
            size_bytes: 0,
        }));
    }
    if mocks_skip_download(paths)? {
        return Ok(None);
    }
    if let Some(model) = installed_embedding_model(paths)? {
        if crate::network::is_remote(&Settings::load(paths)?.embedding_model_id) {
            store::set_embedding_model(paths, &model.id)?;
        } else {
            activate_embedding_model(paths, &model)?;
        }
        return Ok(Some(model));
    }
    if crate::app::require_local(paths).is_err() || !default_model_available(client) {
        return Ok(None);
    }
    let installed = hub::download_hub_model(paths, client, DEFAULT_EMBED_REPO, None)?;
    prepare_embedding_runtime(paths)?;
    activate_embedding_model(paths, &installed)?;
    Ok(Some(installed))
}

/// Settings saved for another embedding model give way to the ones an app option runs best with.
fn settings_for_model(settings: Settings, id: &str) -> Result<Settings> {
    let saved = crate::network::routes::owner_id(settings.embedding_model_id.trim());
    let own = crate::model_options::settings_for("embedding", id);
    if saved.is_empty() || saved == id || own.is_empty() {
        return Ok(settings);
    }
    let mut value = serde_json::to_value(settings)?;
    for (key, setting) in own {
        value[key] = setting;
    }
    Ok(serde_json::from_value(value)?)
}

pub fn activate_embedding_model(paths: &AppPaths, model: &InstalledModel) -> Result<()> {
    let mut settings = Settings::load(paths)?;
    if settings.embedding_model_id != model.id {
        settings = settings_for_model(settings, &model.id)?;
        settings.embedding_model_id = model.id.clone();
        settings.save(paths)?;
    }
    store::set_embedding_model(paths, &model.id)?;
    Ok(())
}

pub fn note_downloaded_embedding(paths: &AppPaths, model: &InstalledModel) -> Result<()> {
    if usable_embedding(model)
        || (crate::providers::is_external(&model.id) && model.format == ModelFormat::Embedding)
    {
        activate_embedding_model(paths, model)?;
    }
    Ok(())
}

fn routed_embedding(paths: &AppPaths) -> Result<Option<String>> {
    let chosen = Settings::load(paths)?.embedding_model_id;
    if !crate::network::is_remote(&chosen) {
        return Ok(None);
    }
    Ok(crate::network::routes::available_model(
        paths,
        crate::network::JobKind::Embedding,
        Some(&chosen),
    ))
}

/// A remote embedding model that this computer cannot stand in for.
fn remote_embedding(paths: &AppPaths) -> Result<Option<String>> {
    let id = Settings::load(paths)?.embedding_model_id;
    if !crate::network::is_remote(&id) {
        return Ok(None);
    }
    let shared = crate::network::routes::follows(paths, crate::network::JobKind::Embedding, &id);
    let here = mocks_skip_download(paths)? || installed_embedding_model(paths)?.is_some();
    Ok((!shared || !here).then_some(id))
}

pub(crate) fn embedder_for_model(
    paths: &AppPaths,
    model: InstalledModel,
) -> Result<Box<dyn Embedder>> {
    if !usable_embedding(&model) {
        return Err(Error::msg("that model cannot make embeddings"));
    }
    if mocks_skip_download(paths)? {
        return Ok(Box::new(HashEmbedder { model_id: model.id }));
    }
    live_embedder(paths, model)
}

/// An embedding model chosen from an API provider.
fn hosted_embedding(paths: &AppPaths) -> Result<Option<String>> {
    let id = Settings::load(paths)?.embedding_model_id;
    let hosted = crate::providers::is_external(&id)
        && crate::providers::saved_model(paths, &id).is_ok_and(|model| model.kind == "embedding");
    Ok(hosted.then_some(id))
}

struct HostedEmbedder {
    paths: AppPaths,
    id: String,
    options: EmbedOptions,
}

impl HostedEmbedder {
    /// Reuses vectors already fetched, since each chat turn looks at every memory again.
    fn run(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        static SEEN: OnceLock<Mutex<HashMap<(PathBuf, String, String), Vec<f32>>>> =
            OnceLock::new();
        let seen = SEEN.get_or_init(Mutex::default);
        let key = |text: &String| (self.paths.outputs_dir(), self.id.clone(), text.clone());
        let mut missing: Vec<String> = {
            let cache = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
            texts
                .iter()
                .filter(|text| !cache.contains_key(&key(text)))
                .cloned()
                .collect()
        };
        missing.sort();
        missing.dedup();
        let fetched = crate::providers::media::embed(&self.paths, &self.id, &missing)?;
        let mut cache = seen.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if cache.len() > 20_000 {
            cache.clear();
        }
        cache.extend(missing.iter().map(key).zip(fetched));
        Ok(texts
            .iter()
            .map(|text| cache.get(&key(text)).cloned().unwrap_or_default())
            .collect())
    }
}

impl Embedder for HostedEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        self.embed_passage(text)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self
            .run(&[format!("{}{text}", self.options.query_prefix)])?
            .remove(0))
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.embed_passages(&[text.into()])?.remove(0))
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        self.run(&self.options.passages(texts))
    }
}

pub fn memory_embedder(paths: &AppPaths) -> Result<Option<Box<dyn Embedder>>> {
    if Settings::load(paths)?.cleared("embedding") {
        return Ok(None);
    }
    if let Some(id) = hosted_embedding(paths)? {
        let options = EmbedOptions::load(paths, &id)?;
        return Ok(Some(Box::new(HostedEmbedder {
            paths: paths.clone(),
            id,
            options,
        })));
    }
    if let Some(id) = routed_embedding(paths)? {
        let remote = crate::app::RemoteEmbedder {
            paths: paths.clone(),
            id,
        };
        let local = local_embedder(paths).ok().flatten();
        return Ok(Some(Box::new(crate::app::RoutedEmbedder::new(
            remote, local,
        ))));
    }
    if remote_embedding(paths)?.is_some() {
        return Ok(None);
    }
    crate::network::routes::note_unavailable(paths, crate::network::JobKind::Embedding);
    local_embedder(paths)
}

fn local_embedder(paths: &AppPaths) -> Result<Option<Box<dyn Embedder>>> {
    if mocks_skip_download(paths)? {
        return Ok(Some(Box::new(HashEmbedder {
            model_id: MOCK_EMBED_MODEL_ID.into(),
        })));
    }
    let Some(model) = installed_embedding_model(paths)? else {
        return Ok(None);
    };
    Ok(Some(live_embedder(paths, model)?))
}

/// How text is prepared before an embedding model reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct EmbedOptions {
    query_prefix: String,
    passage_prefix: String,
    max_length: u32,
    pooling: String,
}

impl EmbedOptions {
    fn load(paths: &AppPaths, id: &str) -> Result<Self> {
        let settings = settings_for_model(Settings::load(paths)?, id)?;
        Ok(Self {
            query_prefix: settings.embedding_query_prefix,
            passage_prefix: settings.embedding_passage_prefix,
            max_length: settings.embedding_max_length,
            pooling: settings.embedding_pooling,
        })
    }

    fn passages(&self, texts: &[String]) -> Vec<String> {
        texts
            .iter()
            .map(|text| format!("{}{text}", self.passage_prefix))
            .collect()
    }
}

fn live_embedder(paths: &AppPaths, model: InstalledModel) -> Result<Box<dyn Embedder>> {
    let options = EmbedOptions::load(paths, &model.id)?;
    if model.format == ModelFormat::Gguf {
        return Ok(Box::new(GgufEmbedder {
            paths: paths.clone(),
            model,
            options,
        }));
    }
    prepare_embedding_runtime(paths)?;
    Ok(Box::new(OnnxEmbedder {
        paths: paths.clone(),
        model,
        options,
    }))
}

pub fn prepare_embedding_runtime(paths: &AppPaths) -> Result<PathBuf> {
    let root = paths.runners_dir().join("embed");
    let python = embed_python(&root);
    if python.is_file() && runtime_ready(&python) {
        write_embed_script(&root)?;
        return Ok(python);
    }
    std::fs::create_dir_all(&root)?;
    let desktop = crate::python_env::desktop();
    let _one = desktop.then(crate::python_env::installing);
    if desktop && python.is_file() && runtime_ready(&python) {
        write_embed_script(&root)?;
        return Ok(python);
    }
    let managed = desktop
        && crate::python_env::create_managed(
            paths,
            &crate::fetch::HttpDownloader,
            &crate::runners::StdProcessRunner,
            &root.join("venv"),
        )
        .is_ok();
    if !managed {
        create_host_venv(&root)?;
    }
    let pip = Command::new(&python)
        .args([
            "-m",
            "pip",
            "install",
            "--disable-pip-version-check",
            "onnxruntime",
            "numpy",
            "tokenizers",
        ])
        .status()
        .map_err(|err| {
            Error::msg(format!(
                "embedding runtime packages could not be installed: {err}"
            ))
        })?;
    if !pip.success() || !runtime_ready(&python) {
        return Err(Error::msg("embedding runtime packages are missing"));
    }
    write_embed_script(&root)?;
    Ok(python)
}

fn create_host_venv(root: &Path) -> Result<()> {
    #[cfg(windows)]
    let mut command = host_python()?;
    #[cfg(not(windows))]
    let mut command = Command::new("python3");
    let status = command
        .args(["-m", "venv", root.join("venv").to_str().unwrap_or("venv")])
        .status()
        .map_err(|err| Error::msg(format!("embedding runtime could not start: {err}")))?;
    if !status.success() {
        return Err(Error::msg(
            "embedding runtime could not create its Python environment",
        ));
    }
    Ok(())
}

fn embed_python(root: &Path) -> PathBuf {
    if cfg!(windows) {
        root.join("venv").join("Scripts").join("python.exe")
    } else {
        root.join("venv").join("bin").join("python")
    }
}

#[cfg(any(windows, test))]
fn host_python() -> Result<Command> {
    for candidate in python_candidates() {
        if python_runs(&candidate) {
            let mut command = Command::new(&candidate.program);
            command.args(&candidate.prefix);
            hide_windows_console(&mut command);
            return Ok(command);
        }
    }
    Err(Error::msg(
        "embedding runtime could not start: Python 3 was not found",
    ))
}

#[cfg(any(windows, test))]
struct PythonCandidate {
    program: PathBuf,
    prefix: Vec<String>,
}

#[cfg(any(windows, test))]
fn python_candidates() -> Vec<PythonCandidate> {
    let mut found = Vec::new();
    if cfg!(windows) {
        push_python(&mut found, PathBuf::from("python.exe"), &[]);
        push_python(&mut found, PathBuf::from("python3.exe"), &[]);
        push_python(&mut found, PathBuf::from("py"), &["-3"]);
        for path in windows_python_paths() {
            push_python(&mut found, path, &[]);
        }
    }
    push_python(&mut found, PathBuf::from("python3"), &[]);
    push_python(&mut found, PathBuf::from("python"), &[]);
    found
}

#[cfg(any(windows, test))]
fn push_python(found: &mut Vec<PythonCandidate>, program: PathBuf, prefix: &[&str]) {
    if found
        .iter()
        .any(|item| item.program == program && item.prefix == prefix)
    {
        return;
    }
    found.push(PythonCandidate {
        program,
        prefix: prefix.iter().map(|item| (*item).to_string()).collect(),
    });
}

#[cfg(any(windows, test))]
fn windows_python_paths() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if !cfg!(windows) {
        return paths;
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in ["python.exe", "python3.exe"] {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    paths.push(candidate);
                }
            }
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let root = PathBuf::from(local).join("Programs").join("Python");
        collect_python_exes(&root, &mut paths);
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"));
    if let Some(home) = home {
        let versions = PathBuf::from(home)
            .join(".pyenv")
            .join("pyenv-win")
            .join("versions");
        collect_python_exes(&versions, &mut paths);
    }
    paths
}

#[cfg(any(windows, test))]
fn collect_python_exes(root: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path().join("python.exe"))
        .filter(|path| path.is_file())
        .collect();
    found.sort();
    paths.extend(found);
}

#[cfg(any(windows, test))]
fn python_runs(candidate: &PythonCandidate) -> bool {
    let mut command = Command::new(&candidate.program);
    command
        .args(&candidate.prefix)
        .args(["-c", "import sys"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    hide_windows_console(&mut command);
    command
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(any(windows, test))]
fn hide_windows_console(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn runtime_ready(python: &Path) -> bool {
    Command::new(python)
        .args(["-c", "import onnxruntime, numpy, tokenizers"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

fn write_embed_script(root: &Path) -> Result<()> {
    std::fs::write(root.join("embed.py"), EMBED_SCRIPT)?;
    Ok(())
}

struct OnnxEmbedder {
    paths: AppPaths,
    model: InstalledModel,
    options: EmbedOptions,
}

impl Embedder for OnnxEmbedder {
    fn model_id(&self) -> &str {
        &self.model.id
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        self.embed_passage(text)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        self.one(&self.options.query_prefix, text)
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        self.one(&self.options.passage_prefix, text)
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        run_onnx(
            &self.paths,
            &self.model,
            &self.options,
            &self.options.passages(texts),
        )
    }
}

impl OnnxEmbedder {
    fn one(&self, prefix: &str, text: &str) -> Result<Vec<f32>> {
        let vectors = run_onnx(
            &self.paths,
            &self.model,
            &self.options,
            &[format!("{prefix}{text}")],
        )?;
        vectors
            .into_iter()
            .next()
            .ok_or_else(|| Error::msg("embedding model returned no vector"))
    }
}

fn schedule_embedding(
    paths: &AppPaths,
    model: &InstalledModel,
) -> Result<crate::scheduler::Permit> {
    if !scheduler::enabled() {
        return scheduler::acquire(
            Job::new(&model.id, 0, Kind::Other),
            &mut |_| Ok(MemoryDecision::Ready),
            &|| false,
            &mut |_| Ok(()),
        );
    }
    let settings = Settings::load(paths)?;
    static HARDWARE: std::sync::OnceLock<crate::hardware::HardwareInfo> =
        std::sync::OnceLock::new();
    let probe = crate::hardware::SystemProbe;
    let hardware = HARDWARE.get_or_init(|| crate::hardware::detect(&probe));
    let job = Job::new(
        &model.id,
        crate::resources::chat_model_bytes(model).saturating_add(crate::resources::GIB / 4),
        Kind::Other,
    );
    let image = crate::image_job::in_session(paths);
    let result = scheduler::acquire(
        job.clone(),
        &mut |active| crate::resources::schedule_memory(&job, active, &settings, hardware, &probe),
        &|| {
            (scheduler::is_background() && scheduler::shutting_down())
                || (image && crate::image_job::check_stopped(paths).is_err())
        },
        &mut |reason| {
            scheduler::report_waiting(reason)?;
            if image {
                crate::image_job::set_waiting(paths, Some(reason));
            }
            Ok(())
        },
    );
    if image {
        crate::image_job::set_waiting(paths, None);
    }
    result
}

fn run_onnx(
    paths: &AppPaths,
    model: &InstalledModel,
    options: &EmbedOptions,
    texts: &[String],
) -> Result<Vec<Vec<f32>>> {
    let log =
        crate::logging::Operation::start(paths, "model", "embed_onnx", Some((&model.id, texts)));
    let result = run_onnx_inner(paths, model, options, texts);
    log.finish(&result);
    result
}

fn run_onnx_inner(
    paths: &AppPaths,
    model: &InstalledModel,
    options: &EmbedOptions,
    texts: &[String],
) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let _permit = schedule_embedding(paths, model)?;
    let python = prepare_embedding_runtime(paths)?;
    let script = paths.runners_dir().join("embed").join("embed.py");
    let mut command = Command::new(python);
    command
        .arg(&script)
        .arg(&model.path)
        .arg(options.max_length.to_string())
        .arg(&options.pooling)
        .arg(crate::resources::inference_threads())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    own_group(&mut command);
    #[cfg(test)]
    let _processes = crate::owned::TEST_PROCESS_LOCK
        .read()
        .unwrap_or_else(|poison| poison.into_inner());
    let mut child = command
        .spawn()
        .map_err(|err| Error::msg(format!("embedding model could not start: {err}")))?;
    let pid = child.id();
    crate::owned::remember(pid);
    crate::scheduler::attach_process(pid);
    let payload = serde_json::to_string(texts)?;
    let written = child
        .stdin
        .take()
        .ok_or_else(|| Error::msg("embedding model input is closed"))
        .and_then(|mut stdin| Ok(stdin.write_all(payload.as_bytes())?));
    let output = child.wait_with_output();
    crate::owned::forget(pid);
    written?;
    let output = output.map_err(|err| Error::msg(format!("embedding model failed: {err}")))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(Error::msg(format!(
            "embedding model failed: {}",
            detail.trim()
        )));
    }
    Ok(serde_json::from_slice(&output.stdout)?)
}

struct GgufEmbedder {
    paths: AppPaths,
    model: InstalledModel,
    options: EmbedOptions,
}

impl Embedder for GgufEmbedder {
    fn model_id(&self) -> &str {
        &self.model.id
    }

    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        self.embed_passage(text)
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        let query = format!("{}{text}", self.options.query_prefix);
        embed_gguf(&self.paths, &self.model, &self.options.pooling, &[query])?
            .into_iter()
            .next()
            .ok_or_else(|| Error::msg("embedding model returned no vector"))
    }

    fn embed_passage(&self, text: &str) -> Result<Vec<f32>> {
        let passage = format!("{}{text}", self.options.passage_prefix);
        embed_gguf(&self.paths, &self.model, &self.options.pooling, &[passage])?
            .into_iter()
            .next()
            .ok_or_else(|| Error::msg("embedding model returned no vector"))
    }

    fn embed_passages(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        let prefixed = self.options.passages(texts);
        embed_gguf(&self.paths, &self.model, &self.options.pooling, &prefixed)
    }
}

fn embed_gguf(
    paths: &AppPaths,
    model: &InstalledModel,
    pooling: &str,
    texts: &[String],
) -> Result<Vec<Vec<f32>>> {
    let log =
        crate::logging::Operation::start(paths, "model", "embed_gguf", Some((&model.id, texts)));
    let result = embed_gguf_inner(paths, model, pooling, texts);
    log.finish(&result);
    result
}

fn embed_gguf_inner(
    paths: &AppPaths,
    model: &InstalledModel,
    pooling: &str,
    texts: &[String],
) -> Result<Vec<Vec<f32>>> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let _permit = schedule_embedding(paths, model)?;
    let runners = load_runners(paths)?;
    let runner = installed_runner(&runners, "llama.cpp")?;
    let dir = runner.binary.parent();
    #[cfg(windows)]
    let server = dir.and_then(|dir| crate::fetch::find_file(dir, &["llama-server"]).ok());
    #[cfg(not(windows))]
    let server = dir
        .map(|dir| dir.join("llama-server"))
        .filter(|path| path.is_file());
    let server = server.ok_or_else(|| Error::msg("llama-server is missing"))?;
    let port = free_port()?;
    let mut command = Command::new(&server);
    command
        .args([
            "-m",
            model.path.to_str().unwrap_or_default(),
            "--embeddings",
            "--pooling",
            pooling,
            "--port",
            &port.to_string(),
            "--threads",
            &crate::resources::inference_threads(),
            "--threads-batch",
            &crate::resources::inference_threads(),
            "--host",
            "127.0.0.1",
        ])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    own_group(&mut command);
    #[cfg(test)]
    let _processes = crate::owned::TEST_PROCESS_LOCK
        .read()
        .unwrap_or_else(|poison| poison.into_inner());
    let mut child = command
        .spawn()
        .map_err(|err| Error::msg(format!("embedding server could not start: {err}")))?;
    crate::owned::remember(child.id());
    crate::scheduler::attach_process(child.id());
    let result = (|| {
        wait_for_server(port)?;
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(60))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        let response = client
            .post(format!("http://127.0.0.1:{port}/v1/embeddings"))
            .header("content-type", "application/json")
            .body(serde_json::to_vec(&serde_json::json!({ "input": texts }))?)
            .send()
            .map_err(|err| Error::msg(format!("embedding request failed: {err}")))?;
        if !response.status().is_success() {
            return Err(Error::msg("embedding request failed"));
        }
        let body: serde_json::Value =
            serde_json::from_str(&response.text().map_err(|err| Error::msg(err.to_string()))?)?;
        let mut vectors = Vec::new();
        if let Some(rows) = body.get("data").and_then(|value| value.as_array()) {
            for row in rows {
                let values = row
                    .get("embedding")
                    .and_then(|value| value.as_array())
                    .ok_or_else(|| Error::msg("embedding response is missing a vector"))?;
                vectors.push(
                    values
                        .iter()
                        .map(|value| value.as_f64().unwrap_or(0.0) as f32)
                        .collect(),
                );
            }
        }
        if vectors.len() != texts.len() {
            return Err(Error::msg(
                "embedding server returned the wrong number of vectors",
            ));
        }
        Ok(vectors)
    })();
    crate::owned::kill_child(&mut child);
    result
}

fn own_group(command: &mut Command) {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    hide_windows_console(command);
}

fn wait_for_server(port: u16) -> Result<()> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new());
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(30) {
        if client
            .get(format!("http://127.0.0.1:{port}/health"))
            .send()
            .map(|response| response.status().is_success())
            .unwrap_or(false)
        {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(Error::msg("embedding server did not start"))
}

fn free_port() -> Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

pub fn record_reindex(paths: &AppPaths, result: Result<()>) -> Result<()> {
    match result {
        Ok(()) => store::set_embedding_error(paths, None),
        Err(err) => {
            let text = err.to_string();
            let detail = text
                .lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or("unknown error");
            let detail: String = detail.chars().take(300).collect();
            store::set_embedding_error(paths, Some(&detail))
        }
    }
}

pub fn reindex_memories(paths: &AppPaths, embedder: &dyn Embedder) -> Result<()> {
    let memories = store::list_memories(paths, None, None)?;
    let texts: Vec<String> = memories
        .iter()
        .map(|memory| crate::search::content_words(&memory.text))
        .collect();
    let vectors = embedder.embed_passages(&texts)?;
    for (memory, vector) in memories.iter().zip(vectors) {
        store::put_embedding(paths, "memory", &memory.id, embedder.model_id(), &vector)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Downloader;
    use std::collections::HashMap;
    use tempfile::tempdir;

    struct MapHub {
        texts: HashMap<String, String>,
        files: HashMap<String, Vec<u8>>,
    }

    impl Downloader for MapHub {
        fn download(&self, url: &str, dest: &Path) -> Result<u64> {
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
                .cloned()
                .ok_or_else(|| Error::msg(format!("missing {url}")))
        }
    }

    #[test]
    fn plan_waits_for_a_memory_action_and_skips_mocks() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let hub = MapHub {
            texts: HashMap::from([(
                format!("https://huggingface.co/api/models/{DEFAULT_EMBED_REPO}"),
                format!(r#"{{"id":"{DEFAULT_EMBED_REPO}","private":false}}"#),
            )]),
            files: HashMap::new(),
        };
        let plan = memory_embedding_plan(&paths, &hub).unwrap();
        assert!(plan.needed);
        assert!(plan.available);
        assert_eq!(plan.name, DEFAULT_EMBED_NAME);
        let mut settings = Settings::load(&paths).unwrap();
        settings.use_mock = true;
        settings.save(&paths).unwrap();
        assert!(!memory_embedding_plan(&paths, &hub).unwrap().needed);
        assert!(ensure_memory_embedding(&paths, &hub).unwrap().is_none());
        let embedder = memory_embedder(&paths).unwrap().unwrap();
        assert_eq!(embedder.model_id(), MOCK_EMBED_MODEL_ID);
    }

    #[test]
    fn missing_default_model_is_not_downloaded() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let hub = MapHub {
            texts: HashMap::new(),
            files: HashMap::new(),
        };
        let plan = memory_embedding_plan(&paths, &hub).unwrap();
        assert!(plan.needed);
        assert!(!plan.available);
        assert!(ensure_memory_embedding(&paths, &hub).unwrap().is_none());
        assert!(memory_embedder(&paths).unwrap().is_none());
        let hash = crate::embed::HashEmbedder {
            model_id: "mock-embed".into(),
        };
        reindex_memories(&paths, &hash).unwrap();
        assert!(!default_model_available(&hub));
        assert_eq!(plan.error, None);
        record_reindex(
            &paths,
            Err(Error::msg(
                "embedding model failed: Traceback\n  AttributeError: boom\n",
            )),
        )
        .unwrap();
        assert_eq!(
            memory_embedding_plan(&paths, &hub)
                .unwrap()
                .error
                .as_deref(),
            Some("AttributeError: boom")
        );
        record_reindex(&paths, Ok(())).unwrap();
        assert_eq!(memory_embedding_plan(&paths, &hub).unwrap().error, None);
        assert!(EMBED_SCRIPT.contains("tokenizer.compile()"));
    }

    #[test]
    fn installed_embedding_model_is_reused() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let model_dir = paths.model_path("intfloat--multilingual-e5-small");
        std::fs::create_dir_all(model_dir.join("onnx")).unwrap();
        std::fs::write(model_dir.join("config.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("tokenizer.json"), b"{}").unwrap();
        std::fs::write(model_dir.join("onnx").join("model.onnx"), b"onnx").unwrap();
        let model = InstalledModel {
            id: "hf:embed:intfloat/multilingual-e5-small".into(),
            name: "intfloat/multilingual-e5-small".into(),
            format: ModelFormat::Embedding,
            path: model_dir,
            size_bytes: 4,
        };
        crate::models::save_installed(&paths, std::slice::from_ref(&model)).unwrap();
        note_downloaded_embedding(&paths, &model).unwrap();
        assert_eq!(
            installed_embedding_model(&paths).unwrap().unwrap().id,
            model.id
        );
        let hub = MapHub {
            texts: HashMap::new(),
            files: HashMap::new(),
        };
        assert!(!memory_embedding_plan(&paths, &hub).unwrap().needed);
        assert_eq!(Settings::load(&paths).unwrap().embedding_model_id, model.id);
    }

    fn write_exec(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        #[cfg(unix)]
        {
            std::fs::write(path, body).unwrap();
            use std::os::unix::fs::PermissionsExt;
            let mut permissions = std::fs::metadata(path).unwrap().permissions();
            permissions.set_mode(0o755);
            std::fs::set_permissions(path, permissions).unwrap();
        }
        #[cfg(windows)]
        {
            write_windows_exec(path, body);
        }
    }

    #[cfg(windows)]
    fn write_windows_exec(path: &Path, body: &str) {
        if path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case("python.exe"))
        {
            let mode = if body.contains("boom") {
                "boom\n"
            } else if body.contains("[[1.0,0.0]]") {
                "ok\n[[1.0,0.0]]\n"
            } else if body.contains("[[0.25,0.75]]") {
                "ok\n[[0.25,0.75]]\n"
            } else {
                "fail\n"
            };
            compile_python_stub(path);
            std::fs::write(format!("{}.mode", path.display()), mode).unwrap();
            return;
        }
        let cmd = path.with_extension("cmd");
        let script = path.with_extension("py");
        std::fs::write(
            &script,
            "import json, sys\nfrom http.server import BaseHTTPRequestHandler, HTTPServer\nport = int(sys.argv[sys.argv.index('--port') + 1])\nclass H(BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200); self.end_headers(); self.wfile.write(b'ok')\n    def do_POST(self):\n        length = int(self.headers.get('content-length', '0'))\n        body = json.loads(self.rfile.read(length) or b'{}')\n        rows = [{'embedding': [0.5, 0.5]} for _ in body.get('input', [])]\n        payload = json.dumps({'data': rows}).encode()\n        self.send_response(200); self.send_header('content-type', 'application/json'); self.end_headers(); self.wfile.write(payload)\n    def log_message(self, *args):\n        pass\nHTTPServer(('127.0.0.1', port), H).serve_forever()\n",
        )
        .unwrap();
        let python = windows_python();
        std::fs::write(
            &cmd,
            format!("@echo off\r\n\"{python}\" \"%~dp0llama-server.py\" %*\r\n"),
        )
        .unwrap();
        let _ = body;
    }

    #[cfg(windows)]
    fn windows_python() -> String {
        let mut candidates = Vec::new();
        if let Some(home) = std::env::var_os("USERPROFILE") {
            let versions = PathBuf::from(home)
                .join(".pyenv")
                .join("pyenv-win")
                .join("versions");
            if let Ok(entries) = std::fs::read_dir(versions) {
                for entry in entries.flatten() {
                    candidates.push(entry.path().join("python.exe"));
                }
            }
        }
        for candidate in candidates {
            if candidate.is_file() {
                return candidate.to_string_lossy().into_owned();
            }
        }
        "python.exe".into()
    }

    #[cfg(windows)]
    fn compile_python_stub(path: &Path) {
        let source = path.with_extension("rs");
        std::fs::write(
            &source,
            r#"
fn main() {
    let exe = std::env::current_exe().unwrap();
    let mode = std::fs::read_to_string(format!("{}.mode", exe.display())).unwrap_or_default();
    let args: Vec<String> = std::env::args().collect();
    if mode.starts_with("fail") {
        std::process::exit(1);
    }
    if args.iter().any(|arg| arg == "-c") {
        return;
    }
    if mode.starts_with("boom") {
        eprintln!("boom");
        std::process::exit(1);
    }
    let payload = mode.lines().nth(1).unwrap_or("[[0.25,0.75]]");
    print!("{payload}");
}
"#,
        )
        .unwrap();
        let status = std::process::Command::new("rustc")
            .args(["-O", "-o"])
            .arg(path)
            .arg(&source)
            .status()
            .unwrap();
        assert!(status.success(), "rustc failed for {}", path.display());
    }

    #[test]
    fn switching_embedding_options_brings_their_settings() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let mut settings = Settings::load(&paths).unwrap();
        settings.embedding_model_id = "hf:embed:intfloat/multilingual-e5-small".into();
        settings.save(&paths).unwrap();
        let id = "bge-small-en-v1.5-f16";
        assert_eq!(EmbedOptions::load(&paths, id).unwrap().pooling, "cls");
        let model = InstalledModel {
            id: id.into(),
            name: id.into(),
            format: ModelFormat::Gguf,
            path: paths.model_path("bge.gguf"),
            size_bytes: 1,
        };
        activate_embedding_model(&paths, &model).unwrap();
        let mut settings = Settings::load(&paths).unwrap();
        assert_eq!(settings.embedding_pooling, "cls");
        assert_eq!(settings.embedding_passage_prefix, "");
        settings.embedding_pooling = "mean".into();
        settings.save(&paths).unwrap();
        assert_eq!(EmbedOptions::load(&paths, id).unwrap().pooling, "mean");
        assert_eq!(
            EmbedOptions::load(&paths, "custom-embed").unwrap().pooling,
            "mean"
        );
    }

    #[test]
    fn onnx_embedder_uses_the_local_runtime() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let python = embed_python(&paths.runners_dir().join("embed"));
        write_exec(
            &python,
            "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\ncat >/dev/null\nprintf '[[0.25,0.75]]'\n",
        );
        let model_dir = paths.model_path("e5");
        std::fs::create_dir_all(model_dir.join("onnx")).unwrap();
        std::fs::write(model_dir.join("onnx").join("model.onnx"), b"onnx").unwrap();
        let model = InstalledModel {
            id: "hf:embed:intfloat/multilingual-e5-small".into(),
            name: DEFAULT_EMBED_REPO.into(),
            format: ModelFormat::Embedding,
            path: model_dir,
            size_bytes: 4,
        };
        crate::models::save_installed(&paths, std::slice::from_ref(&model)).unwrap();
        let embedder = memory_embedder(&paths).unwrap().unwrap();
        assert_eq!(embedder.model_id(), model.id);
        assert_eq!(embedder.embed_query("harbor").unwrap(), vec![0.25, 0.75]);
        assert_eq!(
            embedder.embed_passages(&["lantern".into()]).unwrap(),
            vec![vec![0.25, 0.75]]
        );
        assert!(embedder.embed_passages(&[]).unwrap().is_empty());
        #[cfg(unix)]
        {
            let seen = dir.path().join("seen");
            let mut settings = Settings::load(&paths).unwrap();
            settings.embedding_query_prefix = "q=".into();
            settings.embedding_passage_prefix = "p=".into();
            settings.embedding_max_length = 256;
            settings.embedding_pooling = "cls".into();
            settings.save(&paths).unwrap();
            write_exec(
                &python,
                &format!("#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\n{{ echo \"$3 $4\"; cat; }} > '{}' \nprintf '[[0.5]]'\n", seen.display()),
            );
            let custom = memory_embedder(&paths).unwrap().unwrap();
            custom.embed_query("a").unwrap();
            assert_eq!(
                std::fs::read_to_string(&seen).unwrap(),
                r#"256 cls
["q=a"]"#
            );
            custom.embed_passages(&["b".into()]).unwrap();
            assert!(std::fs::read_to_string(&seen).unwrap().contains("p=b"));
            custom.embed("c").unwrap();
            assert!(std::fs::read_to_string(&seen).unwrap().contains("p=c"));
        }
        write_exec(
            &python,
            "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\necho boom >&2\nexit 1\n",
        );
        assert!(embedder.embed("harbor").is_err());
    }

    #[test]
    fn gguf_embedder_reads_llama_server_vectors() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let runner_dir = dir.path().join("llama");
        let binary = runner_dir.join("llama-cli");
        write_exec(&binary, "#!/bin/sh\nexit 0\n");
        write_exec(
            &runner_dir.join("llama-server"),
            "#!/bin/sh\nport=8080\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"--port\" ]; then port=\"$2\"; fi\n  shift\ndone\npython3 - \"$port\" <<'PY'\nimport json, sys\nfrom http.server import BaseHTTPRequestHandler, HTTPServer\nport = int(sys.argv[1])\nclass H(BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200); self.end_headers(); self.wfile.write(b'ok')\n    def do_POST(self):\n        length = int(self.headers.get('content-length', '0'))\n        body = json.loads(self.rfile.read(length) or b'{}')\n        rows = [{'embedding': [0.5, 0.5]} for _ in body.get('input', [])]\n        payload = json.dumps({'data': rows}).encode()\n        self.send_response(200); self.send_header('content-type', 'application/json'); self.end_headers(); self.wfile.write(payload)\n    def log_message(self, *args):\n        pass\nHTTPServer(('127.0.0.1', port), H).serve_forever()\nPY\n",
        );
        #[cfg(windows)]
        {
            let cmd = runner_dir.join("llama-server.cmd");
            let py = runner_dir.join("llama-server.py");
            if py.is_file() && cmd.is_file() {
                let _ = std::fs::remove_file(runner_dir.join("llama-server"));
            }
        }
        crate::runners::save_installed(
            &paths,
            &[crate::runners::InstalledRunner {
                id: "llama.cpp".into(),
                name: "llama.cpp".into(),
                version: "test".into(),
                formats: vec![ModelFormat::Gguf],
                install_dir: runner_dir.clone(),
                binary,
            }],
        )
        .unwrap();
        let gguf = paths.model_path("multilingual-e5-small.gguf");
        std::fs::write(&gguf, b"gguf").unwrap();
        let model = InstalledModel {
            id: "hf:gguf:example/multilingual-e5-small:model.gguf".into(),
            name: "multilingual-e5-small".into(),
            format: ModelFormat::Gguf,
            path: gguf,
            size_bytes: 4,
        };
        crate::models::save_installed(&paths, std::slice::from_ref(&model)).unwrap();
        let embedder = memory_embedder(&paths).unwrap().unwrap();
        assert_eq!(embedder.model_id(), model.id);
        assert_eq!(embedder.embed("lantern").unwrap(), vec![0.5, 0.5]);
        assert_eq!(embedder.embed_query("harbor").unwrap(), vec![0.5, 0.5]);
        assert_eq!(
            embedder
                .embed_passages(&["lantern".into(), "pier".into()])
                .unwrap()
                .len(),
            2
        );
        assert!(embedder.embed_passages(&[]).unwrap().is_empty());
    }

    #[test]
    fn gguf_embedder_fails_without_llama_server() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let gguf = paths.model_path("e5.gguf");
        std::fs::write(&gguf, b"gguf").unwrap();
        crate::models::save_installed(
            &paths,
            &[InstalledModel {
                id: "e5-gguf".into(),
                name: "multilingual-e5-small".into(),
                format: ModelFormat::Gguf,
                path: gguf,
                size_bytes: 4,
            }],
        )
        .unwrap();
        let embedder = memory_embedder(&paths).unwrap().unwrap();
        assert!(embedder.embed_query("harbor").is_err());
    }

    #[test]
    fn ensure_downloads_the_default_model_when_it_is_available() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let python = embed_python(&paths.runners_dir().join("embed"));
        write_exec(
            &python,
            "#!/bin/sh\nif [ \"$1\" = \"-c\" ]; then exit 0; fi\ncat >/dev/null\nprintf '[[1.0,0.0]]'\n",
        );
        let repo = DEFAULT_EMBED_REPO;
        let hub = MapHub {
            texts: HashMap::from([
                (
                    format!("https://huggingface.co/api/models/{repo}"),
                    format!(
                        r#"{{"id":"{repo}","author":"intfloat","downloads":9,"likes":2,"tags":["sentence-transformers"],"gated":false,"private":false,"pipeline_tag":"sentence-similarity","library_name":"sentence-transformers"}}"#
                    ),
                ),
                (
                    format!("https://huggingface.co/api/models/{repo}/tree/main"),
                    r#"[{"path":"config.json","size":2,"type":"file"},{"path":"tokenizer.json","size":2,"type":"file"},{"path":"sentencepiece.bpe.model","size":2,"type":"file"}]"#.into(),
                ),
                (
                    format!("https://huggingface.co/api/models/{repo}/tree/main?recursive=true"),
                    r#"[{"path":"config.json","size":2,"type":"file"},{"path":"tokenizer.json","size":2,"type":"file"},{"path":"sentencepiece.bpe.model","size":2,"type":"file"},{"path":"onnx/model.onnx","size":4,"type":"file"}]"#.into(),
                ),
            ]),
            files: HashMap::from([
                (format!("https://huggingface.co/{repo}/resolve/main/config.json"), b"{}".to_vec()),
                (format!("https://huggingface.co/{repo}/resolve/main/tokenizer.json"), b"{}".to_vec()),
                (format!("https://huggingface.co/{repo}/resolve/main/sentencepiece.bpe.model"), b"sp".to_vec()),
                (format!("https://huggingface.co/{repo}/resolve/main/onnx/model.onnx"), b"onnx".to_vec()),
            ]),
        };
        let installed = ensure_memory_embedding(&paths, &hub).unwrap().unwrap();
        assert_eq!(installed.format, ModelFormat::Embedding);
        assert!(installed.path.join("onnx").join("model.onnx").is_file());
        assert!(!memory_embedding_plan(&paths, &hub).unwrap().needed);
        let again = ensure_memory_embedding(&paths, &hub).unwrap().unwrap();
        assert_eq!(again.id, installed.id);
        let embedder = memory_embedder(&paths).unwrap().unwrap();
        reindex_memories(&paths, embedder.as_ref()).unwrap();
    }

    #[test]
    fn embedding_runtime_reports_a_broken_python() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let python = embed_python(&paths.runners_dir().join("embed"));
        write_exec(&python, "#!/bin/sh\nexit 1\n");
        #[cfg(unix)]
        assert!(prepare_embedding_runtime(&paths).is_err());
        #[cfg(windows)]
        {
            assert!(!runtime_ready(&python));
            let repaired = prepare_embedding_runtime(&paths).unwrap();
            assert!(runtime_ready(&repaired));
        }
        assert!(looks_like_embedding("bge-small", "BGE"));
        assert!(looks_like_embedding("gte-small", "gte"));
        assert!(looks_like_embedding("minilm", "MiniLM"));
        assert!(!looks_like_embedding("qwen", "Qwen"));
        assert_eq!(DEFAULT_EMBED_NAME, "multilingual-e5-small");
        assert!(free_port().unwrap() > 0);
        assert_eq!(DEFAULT_EMBED_REPO, "intfloat/multilingual-e5-small");
    }

    #[test]
    fn host_python_finds_a_working_interpreter() {
        let candidates = python_candidates();
        assert!(candidates.iter().any(|item| {
            item.program == Path::new("python3") || item.program == Path::new("python.exe")
        }));
        let mut python = host_python().unwrap();
        assert!(!python.get_program().is_empty());
        let status = python.args(["-c", "import sys"]).status().unwrap();
        assert!(status.success());
    }

    #[test]
    fn windows_python_search_includes_a_real_interpreter() {
        if !cfg!(windows) {
            assert!(windows_python_paths().is_empty());
            return;
        }
        let paths = windows_python_paths();
        assert!(paths.iter().any(|path| path.is_file()));
        assert!(paths.iter().any(|path| python_runs(&PythonCandidate {
            program: path.clone(),
            prefix: Vec::new(),
        })));
    }
}
