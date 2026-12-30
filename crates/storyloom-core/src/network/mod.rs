//! Lets allowed machines on the local network run each other's models.

pub mod channel;
pub mod discovery;
pub mod jobs;
pub mod routes;

use std::collections::{HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::app::Runtime;
use crate::catalog::{ModelFormat, ModelSpec};
use crate::error::{Error, Result};
use crate::models::{InstalledModel, ModelStatus};
use crate::paths::AppPaths;
use channel::{Channel, Writer};
use discovery::{Problem, Stage};

pub use jobs::{JobKind, JobOutput, JobRequest, JobSettings};

pub const DISCOVERY_PORT: u16 = 47_650;
pub const SERVICE_PORT: u16 = 47_651;
const APP: &str = "drph-executor-1";
const REMOTE: &str = "remote:";
const CONTROL_LIMIT: usize = 1024 * 1024;
const SEEN_FOR: Duration = Duration::from_secs(10);
const PAIR_FOR: Duration = Duration::from_secs(180);
const MAX_CONNECTIONS: usize = 32;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    enabled: bool,
    #[serde(default)]
    name: String,
    private_key: String,
    public_key: String,
    #[serde(default)]
    peers: Vec<Peer>,
    #[serde(default)]
    speech_machine: String,
    /// Computers chosen by older versions. They become chosen models on start.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    routes: std::collections::BTreeMap<JobKind, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Peer {
    id: String,
    name: String,
    key: String,
    address: String,
    #[serde(default)]
    models: Vec<SharedModel>,
    #[serde(default)]
    speech: Option<bool>,
}

/// What one machine tells an allowed machine about a model. Local paths stay home.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedModel {
    pub id: String,
    pub name: String,
    pub format: ModelFormat,
    pub size_bytes: u64,
    #[serde(default)]
    pub context_limit: Option<u32>,
    #[serde(default)]
    pub recommended_context: Option<u32>,
    #[serde(default)]
    pub thinking: Option<crate::thinking::ThinkingKey>,
    /// Kinds of work for which the owner uses this model by default.
    #[serde(default)]
    pub preferred: Vec<JobKind>,
    /// A chat model that also reads images.
    #[serde(default)]
    pub sees_images: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Beacon {
    app: String,
    id: String,
    name: String,
    port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Hello {
    name: String,
    port: u16,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Request {
    Pair { hello: Hello, commitment: String },
    Models,
    Revoke,
    Job(Box<JobRequest>),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Reply {
    Nonce {
        hello: Hello,
        nonce: String,
    },
    Models {
        models: Vec<SharedModel>,
        #[serde(default)]
        speech: Option<bool>,
    },
    Ok,
    Refused {
        message: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum PairMessage {
    Reveal { nonce: String },
    Confirm,
    Reject,
    Saved,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum NetworkAction {
    Read,
    Enable { enabled: bool },
    Rename { name: String },
    Allow { id: String },
    AllowAddress { address: String },
    Confirm { id: String },
    Reject { id: String },
    Revoke { id: String },
    Refresh,
    Speech { id: String },
    Route { kind: JobKind, id: String },
    Stop { job: u64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MachineView {
    pub id: String,
    pub name: String,
    pub address: String,
    pub online: bool,
    pub models: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingView {
    pub id: String,
    pub name: String,
    pub code: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobView {
    pub id: u64,
    pub machine: String,
    pub model: String,
    pub kind: JobKind,
    /// True when this machine runs the job for the other one.
    pub incoming: bool,
    pub state: String,
    #[serde(default)]
    pub position: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkView {
    pub enabled: bool,
    pub id: String,
    pub name: String,
    pub address: String,
    pub discovered: Vec<MachineView>,
    pub allowed: Vec<MachineView>,
    pub pending: Vec<PendingView>,
    pub jobs: Vec<JobView>,
    pub last_job: Option<JobView>,
    pub speech_machine: String,
    #[serde(default)]
    pub discovery_problems: Vec<Problem>,
    #[serde(default)]
    pub routes: Vec<routes::RouteView>,
    #[serde(default)]
    pub fallback: Option<routes::FallbackView>,
}

struct Seen {
    name: String,
    address: SocketAddr,
    at: Instant,
}

struct Pending {
    name: String,
    code: String,
    confirmed: bool,
    decision: mpsc::Sender<bool>,
}

struct ActiveJob {
    view: JobView,
    peer: String,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct State {
    seen: HashMap<String, Seen>,
    online: HashMap<String, bool>,
    pending: HashMap<String, Pending>,
    jobs: Vec<ActiveJob>,
    last_job: Option<JobView>,
    next_job: u64,
    fallback: Option<(Instant, routes::FallbackView)>,
    next_fallback: u64,
    shared: Option<(String, Instant, Vec<SharedModel>)>,
    problems: Vec<Problem>,
}

impl State {
    fn report(&mut self, stage: Stage, problem: Option<Problem>) {
        self.problems.retain(|item| item.stage != stage);
        self.problems.extend(problem);
    }
}

#[derive(Default)]
struct Queue {
    running: bool,
    waiting: VecDeque<u64>,
    next: u64,
}

pub type Factory = Arc<dyn Fn() -> Runtime + Send + Sync>;

pub struct Service {
    pub(crate) paths: AppPaths,
    id: String,
    private: Vec<u8>,
    port: u16,
    factory: Factory,
    running: AtomicBool,
    connections: AtomicUsize,
    state: Mutex<State>,
    queue: Mutex<Queue>,
    queue_changed: Condvar,
}

static SERVICES: OnceLock<Mutex<HashMap<PathBuf, Arc<Service>>>> = OnceLock::new();
static STORE: Mutex<()> = Mutex::new(());
static RESUME_FAILURES: OnceLock<Mutex<HashMap<PathBuf, Problem>>> = OnceLock::new();

fn resume_failures() -> MutexGuard<'static, HashMap<PathBuf, Problem>> {
    lock(RESUME_FAILURES.get_or_init(|| Mutex::new(HashMap::new())))
}

fn services() -> MutexGuard<'static, HashMap<PathBuf, Arc<Service>>> {
    lock(SERVICES.get_or_init(|| Mutex::new(HashMap::new())))
}

pub fn service(paths: &AppPaths) -> Option<Arc<Service>> {
    services().get(&paths.home).cloned()
}

fn store_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("network.json")
}

fn read_store(paths: &AppPaths) -> Result<Option<Stored>> {
    match std::fs::read_to_string(store_path(paths)) {
        Ok(text) => Ok(Some(serde_json::from_str(&text)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn write_store(paths: &AppPaths, stored: &Stored) -> Result<()> {
    std::fs::create_dir_all(&paths.home)?;
    let path = store_path(paths);
    let partial = paths.home.join("network.json.partial");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&partial)?;
    std::io::Write::write_all(&mut file, &serde_json::to_vec_pretty(stored)?)?;
    drop(file);
    std::fs::rename(partial, path)?;
    Ok(())
}

fn update_store<T>(paths: &AppPaths, change: impl FnOnce(&mut Stored) -> Result<T>) -> Result<T> {
    let _guard = lock(&STORE);
    let mut stored = match read_store(paths)? {
        Some(stored) => stored,
        None => {
            let (private, public) = channel::keypair()?;
            Stored {
                name: default_name(),
                private_key: channel::encode(&private),
                public_key: channel::encode(&public),
                ..Stored::default()
            }
        }
    };
    let result = change(&mut stored)?;
    write_store(paths, &stored)?;
    Ok(result)
}

fn load(paths: &AppPaths) -> Result<Stored> {
    let _guard = lock(&STORE);
    read_store(paths)?.ok_or_else(|| Error::msg("model sharing is off"))
}

fn clean_name(name: &str) -> String {
    name.chars()
        .filter(|ch| !ch.is_control())
        .take(48)
        .collect::<String>()
        .trim()
        .to_string()
}

fn default_name() -> String {
    #[cfg(windows)]
    let found = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(windows))]
    let found = std::process::Command::new("hostname")
        .output()
        .ok()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string());
    let name = clean_name(found.as_deref().unwrap_or("").trim_end_matches(".local"));
    if name.is_empty() {
        "This computer".into()
    } else {
        name
    }
}

fn default_factory(paths: &AppPaths) -> Factory {
    let paths = paths.clone();
    Arc::new(move || {
        Runtime::with_parts(
            paths.clone(),
            Box::new(crate::hardware::SystemProbe),
            Box::new(crate::fetch::HttpDownloader),
            Box::new(crate::runners::StdProcessRunner),
        )
    })
}

/// Starts sharing at app launch when the user left it on.
pub fn resume(paths: &AppPaths) -> Result<()> {
    let migrated = routes::migrate(paths);
    let result = resume_if_enabled(paths).and(migrated);
    if let Err(error) = &result {
        resume_failures().insert(
            paths.home.clone(),
            Problem {
                stage: Stage::Start,
                detail: error.to_string(),
                local_network_access: false,
            },
        );
    }
    result
}

fn resume_if_enabled(paths: &AppPaths) -> Result<()> {
    let enabled = {
        let _guard = lock(&STORE);
        read_store(paths)?.is_some_and(|stored| stored.enabled)
    };
    if enabled {
        start(paths, default_factory(paths), DISCOVERY_PORT, SERVICE_PORT)?;
    }
    Ok(())
}

pub fn start(
    paths: &AppPaths,
    factory: Factory,
    discovery: u16,
    port: u16,
) -> Result<Arc<Service>> {
    let mut all = services();
    if let Some(existing) = all.get(&paths.home) {
        return Ok(existing.clone());
    }
    let stored = update_store(paths, |stored| {
        stored.enabled = true;
        Ok(stored.clone())
    })?;
    let _ = std::fs::remove_dir_all(jobs::scratch_root(paths));
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, port))
        .or_else(|_| TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)))?;
    listener.set_nonblocking(true)?;
    let service = Arc::new(Service {
        paths: paths.clone(),
        id: channel::machine_id(&channel::decode(&stored.public_key)?),
        private: channel::decode(&stored.private_key)?,
        port: listener.local_addr()?.port(),
        factory,
        running: AtomicBool::new(true),
        connections: AtomicUsize::new(0),
        state: Mutex::new(State::default()),
        queue: Mutex::new(Queue::default()),
        queue_changed: Condvar::new(),
    });
    all.insert(paths.home.clone(), service.clone());
    drop(all);
    let accepting = service.clone();
    std::thread::spawn(move || accepting.accept(listener));
    let socket = service.open_discovery(discovery);
    let finding = service.clone();
    std::thread::spawn(move || finding.discover(socket, discovery));
    let watching = service.clone();
    std::thread::spawn(move || watching.watch());
    Ok(service)
}

/// Closes the listener and stops every job that uses this machine's sharing.
pub fn shutdown(paths: &AppPaths) {
    let removed = services().remove(&paths.home);
    if let Some(service) = removed {
        service.running.store(false, Ordering::SeqCst);
        let mut state = lock(&service.state);
        for job in &state.jobs {
            job.cancel.store(true, Ordering::SeqCst);
        }
        state.pending.clear();
        service.queue_changed.notify_all();
    }
}

pub fn shutdown_all() {
    let homes: Vec<PathBuf> = services().keys().cloned().collect();
    for home in homes {
        shutdown(&AppPaths::from_home(home));
    }
}

pub fn remote_id(machine: &str, model: &str) -> String {
    format!("{REMOTE}{machine}:{model}")
}

pub fn split_remote(id: &str) -> Option<(&str, &str)> {
    id.strip_prefix(REMOTE)?.split_once(':')
}

pub fn is_remote(id: &str) -> bool {
    split_remote(id).is_some()
}

/// Whether this install shares models or has allowed computers.
pub(crate) fn in_use(paths: &AppPaths) -> bool {
    let _guard = lock(&STORE);
    read_store(paths)
        .ok()
        .flatten()
        .is_some_and(|stored| stored.enabled || !stored.peers.is_empty())
}

/// The models of allowed machines that can do one model type's work.
pub(crate) fn shared_for(paths: &AppPaths, kind: &str) -> Vec<crate::providers::ChoiceModel> {
    let job = match kind {
        "conversation" => JobKind::Text,
        "image_recognition" => JobKind::Vision,
        "image_generation" => JobKind::Image,
        "audio" => JobKind::Audio,
        "embedding" => JobKind::Embedding,
        _ => return Vec::new(),
    };
    let Some(service) = service(paths) else {
        return Vec::new();
    };
    let stored = load(&service.paths).unwrap_or_default();
    stored
        .peers
        .iter()
        .flat_map(|peer| {
            peer.models
                .iter()
                .filter(|model| routes::suitable(job, model))
                .map(move |model| crate::providers::ChoiceModel {
                    id: remote_id(&peer.id, &model.id),
                    model: peer.name.clone(),
                    name: format!("{} ({})", model.name, peer.name),
                    vision: model.sees_images || model.format == ModelFormat::Vision,
                    context: model.context_limit,
                    kind: kind.to_string(),
                    price: None,
                    details: crate::providers::details::Details {
                        format: model.format.as_str().to_lowercase(),
                        size_bytes: model.size_bytes,
                        ..Default::default()
                    },
                })
        })
        .collect()
}

/// Models of allowed machines, labeled with the machine name.
pub fn remote_models(paths: &AppPaths) -> Vec<InstalledModel> {
    let Some(service) = service(paths) else {
        return Vec::new();
    };
    let Ok(stored) = load(&service.paths) else {
        return Vec::new();
    };
    stored
        .peers
        .iter()
        .flat_map(|peer| {
            peer.models.iter().map(move |model| InstalledModel {
                id: remote_id(&peer.id, &model.id),
                name: format!("{} ({})", model.name, peer.name),
                format: model.format,
                path: PathBuf::from(&peer.name),
                size_bytes: model.size_bytes,
            })
        })
        .collect()
}

/// Whether a model on an allowed machine can read images.
pub fn remote_sees_images(paths: &AppPaths, id: &str) -> bool {
    let Some((machine, model)) = split_remote(id) else {
        return false;
    };
    load(paths).is_ok_and(|stored| {
        stored
            .peers
            .iter()
            .filter(|peer| peer.id == machine)
            .flat_map(|peer| &peer.models)
            .any(|item| {
                item.id == model && (item.sees_images || item.format == ModelFormat::Vision)
            })
    })
}

pub fn remote_statuses(paths: &AppPaths) -> Vec<ModelStatus> {
    let models = remote_models(paths);
    if models.is_empty() {
        return Vec::new();
    }
    let seeing: Vec<String> = load(paths)
        .map(|stored| {
            stored
                .peers
                .iter()
                .flat_map(|peer| {
                    peer.models
                        .iter()
                        .filter(|model| model.sees_images || model.format == ModelFormat::Vision)
                        .map(|model| remote_id(&peer.id, &model.id))
                })
                .collect()
        })
        .unwrap_or_default();
    models
        .into_iter()
        .map(|model| ModelStatus {
            sees_images: Some(seeing.contains(&model.id)),
            provider_type: None,
            spec: ModelSpec {
                filename: model.path.to_string_lossy().into(),
                id: model.id,
                name: model.name,
                format: model.format,
                url: String::new(),
                files: Vec::new(),
                size_bytes: model.size_bytes,
                smoke: false,
            },
            installed: true,
            missing: false,
            path: None,
            supported: true,
        })
        .collect()
}

pub fn remote_model(paths: &AppPaths, id: &str) -> Result<InstalledModel> {
    remote_models(paths)
        .into_iter()
        .find(|model| model.id == id)
        .ok_or_else(|| Error::msg("that model is not available on an allowed machine"))
}

pub fn remote_thinking(paths: &AppPaths, id: &str) -> Option<crate::thinking::ThinkingKey> {
    let (machine, model) = split_remote(id)?;
    load(paths)
        .ok()?
        .peers
        .into_iter()
        .find(|peer| peer.id == machine)?
        .models
        .into_iter()
        .find(|item| item.id == model)?
        .thinking
}

pub fn remote_limit(paths: &AppPaths, id: &str) -> Result<crate::context_limit::ModelContextLimit> {
    let (machine, model) = split_remote(id).ok_or_else(|| Error::msg("not a remote model"))?;
    let stored = load(paths)?;
    let shared = stored
        .peers
        .iter()
        .find(|peer| peer.id == machine)
        .and_then(|peer| peer.models.iter().find(|item| item.id == model))
        .ok_or_else(|| Error::msg("that model is not available on an allowed machine"))?;
    Ok(crate::context_limit::ModelContextLimit {
        model_id: id.into(),
        context_limit: shared.context_limit,
        recommended_context: shared.recommended_context,
    })
}

/// False once the machine that holds a remote model has been seen offline.
pub fn remote_online(paths: &AppPaths, id: &str) -> bool {
    let (Some((machine, _)), Some(service)) = (split_remote(id), service(paths)) else {
        return false;
    };
    service.peer(machine).is_ok()
        && lock(&service.state)
            .online
            .get(machine)
            .copied()
            .unwrap_or(true)
}

#[cfg(test)]
fn speech_machine(paths: &AppPaths) -> Option<String> {
    service(paths)?;
    let stored = load(paths).ok()?;
    stored
        .peers
        .iter()
        .any(|peer| peer.id == stored.speech_machine)
        .then_some(stored.speech_machine)
}

pub fn view(paths: &AppPaths) -> Result<NetworkView> {
    let stored = {
        let _guard = lock(&STORE);
        read_store(paths)?.unwrap_or_default()
    };
    let service = service(paths);
    let mut view = NetworkView {
        enabled: service.is_some(),
        id: String::new(),
        name: stored.name.clone(),
        address: String::new(),
        discovered: Vec::new(),
        allowed: stored
            .peers
            .iter()
            .map(|peer| MachineView {
                id: peer.id.clone(),
                name: peer.name.clone(),
                address: peer.address.clone(),
                online: false,
                models: peer.models.len(),
            })
            .collect(),
        pending: Vec::new(),
        jobs: Vec::new(),
        last_job: None,
        speech_machine: stored.speech_machine.clone(),
        discovery_problems: resume_failures()
            .get(&paths.home)
            .cloned()
            .into_iter()
            .collect(),
        routes: routes::views(paths, &stored, &|_| false),
        fallback: None,
    };
    let Some(service) = service else {
        return Ok(view);
    };
    view.id = service.id.clone();
    view.address = SocketAddr::new(channel::own_ip().into(), service.port).to_string();
    let state = lock(&service.state);
    for machine in &mut view.allowed {
        machine.online = state.online.get(&machine.id).copied().unwrap_or(false);
    }
    view.discovered = state
        .seen
        .iter()
        .filter(|(id, seen)| {
            seen.at.elapsed() < SEEN_FOR
                && !stored.peers.iter().any(|peer| &peer.id == *id)
                && !state.pending.contains_key(*id)
        })
        .map(|(id, seen)| MachineView {
            id: id.clone(),
            name: seen.name.clone(),
            address: seen.address.to_string(),
            online: true,
            models: 0,
        })
        .collect();
    view.discovered.sort_by(|a, b| a.name.cmp(&b.name));
    view.pending = state
        .pending
        .iter()
        .map(|(id, pending)| PendingView {
            id: id.clone(),
            name: pending.name.clone(),
            code: pending.code.clone(),
            confirmed: pending.confirmed,
        })
        .collect();
    view.pending.sort_by(|a, b| a.id.cmp(&b.id));
    view.jobs = state.jobs.iter().map(|job| job.view.clone()).collect();
    view.last_job = state.last_job.clone();
    view.discovery_problems = state.problems.clone();
    let online: std::collections::BTreeSet<String> = state
        .online
        .iter()
        .filter(|(_, on)| **on)
        .map(|(id, _)| id.clone())
        .collect();
    view.fallback = state
        .fallback
        .as_ref()
        .map(|(_, fallback)| fallback.clone());
    drop(state);
    view.routes = routes::views(paths, &stored, &|id| online.contains(id));
    Ok(view)
}

fn running(paths: &AppPaths) -> Result<Arc<Service>> {
    service(paths).ok_or_else(|| Error::msg("turn on model sharing first"))
}

pub fn act(paths: &AppPaths, action: NetworkAction) -> Result<NetworkView> {
    if matches!(action, NetworkAction::Enable { .. }) {
        resume_failures().remove(&paths.home);
    }
    match action {
        NetworkAction::Read => {}
        NetworkAction::Enable { enabled: true } => {
            start(paths, default_factory(paths), DISCOVERY_PORT, SERVICE_PORT)?;
            crate::providers::registry::sharing_started(paths)?;
        }
        NetworkAction::Enable { enabled: false } => {
            shutdown(paths);
            if lock_store_exists(paths)? {
                update_store(paths, |stored| {
                    stored.enabled = false;
                    Ok(())
                })?;
            }
        }
        NetworkAction::Rename { name } => {
            let name = clean_name(&name);
            if name.is_empty() {
                return Err(Error::msg("the machine name is empty"));
            }
            update_store(paths, |stored| {
                stored.name = name;
                Ok(())
            })?;
        }
        NetworkAction::Allow { id } => {
            let service = running(paths)?;
            let address = lock(&service.state)
                .seen
                .get(&id)
                .map(|seen| seen.address)
                .ok_or_else(|| Error::msg("that machine was not found on the local network"))?;
            service.request_allow(address, Some(&id))?;
        }
        NetworkAction::AllowAddress { address } => {
            let service = running(paths)?;
            let address = channel::local_address(&address, SERVICE_PORT)?;
            service.request_allow(address, None)?;
        }
        NetworkAction::Confirm { id } => running(paths)?.decide(&id, true)?,
        NetworkAction::Reject { id } => running(paths)?.decide(&id, false)?,
        NetworkAction::Revoke { id } => revoke(paths, &id)?,
        NetworkAction::Refresh => running(paths)?.refresh_all(),
        NetworkAction::Speech { id } => {
            update_store(paths, |stored| {
                if !id.is_empty() && !stored.peers.iter().any(|peer| peer.id == id) {
                    return Err(Error::msg("that machine is not allowed"));
                }
                stored.speech_machine = id;
                Ok(())
            })?;
        }
        NetworkAction::Route { kind, id } => routes::choose(paths, kind, id)?,
        NetworkAction::Stop { job } => {
            let service = running(paths)?;
            let state = lock(&service.state);
            let found = state
                .jobs
                .iter()
                .find(|item| item.view.id == job)
                .ok_or_else(|| Error::msg("that job is no longer running"))?;
            found.cancel.store(true, Ordering::SeqCst);
        }
    }
    view(paths)
}

fn lock_store_exists(paths: &AppPaths) -> Result<bool> {
    let _guard = lock(&STORE);
    Ok(read_store(paths)?.is_some())
}

fn forget(paths: &AppPaths, id: &str) -> Result<Option<Peer>> {
    let removed = update_store(paths, |stored| {
        let index = stored.peers.iter().position(|peer| peer.id == id);
        if stored.speech_machine == id {
            stored.speech_machine.clear();
        }
        stored.routes.retain(|_, machine| machine != id);
        Ok(index.map(|index| stored.peers.remove(index)))
    })?;
    if let Some(service) = service(paths) {
        let mut state = lock(&service.state);
        state.online.remove(id);
        for job in state.jobs.iter().filter(|job| job.peer == id) {
            job.cancel.store(true, Ordering::SeqCst);
        }
    }
    Ok(removed)
}

fn revoke(paths: &AppPaths, id: &str) -> Result<()> {
    let peer = forget(paths, id)?.ok_or_else(|| Error::msg("that machine is not allowed"))?;
    if let Some(service) = service(paths) {
        std::thread::spawn(move || {
            if let Ok(mut channel) = service.connect(&peer) {
                if channel.writer.send(&Request::Revoke).is_ok() {
                    let _ = channel.reader.receive::<Reply>(CONTROL_LIMIT);
                }
            }
        });
    }
    Ok(())
}

fn pairing_code(handshake: &[u8], first: &[u8], second: &[u8]) -> String {
    let hash = channel::digest(&[handshake, first, second]);
    let number = u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 1_000_000;
    format!("{number:06}")
}

impl Service {
    fn alive(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn hello(&self) -> Result<Hello> {
        Ok(Hello {
            name: load(&self.paths)?.name,
            port: self.port,
        })
    }

    fn peer(&self, id: &str) -> Result<Peer> {
        load(&self.paths)?
            .peers
            .into_iter()
            .find(|peer| peer.id == id)
            .ok_or_else(|| Error::msg("that machine is not allowed"))
    }

    fn allowed_key(&self, key: &[u8]) -> Option<Peer> {
        let key = channel::encode(key);
        load(&self.paths)
            .ok()?
            .peers
            .into_iter()
            .find(|peer| peer.key == key)
    }

    fn dial(&self, address: SocketAddr) -> Result<Channel> {
        if !channel::is_local(address.ip()) {
            return Err(Error::msg("use an address on the local network"));
        }
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
        channel::handshake(stream, &self.private, true)
    }

    /// Connects to an allowed machine and checks that it holds the key the user allowed.
    fn connect(&self, peer: &Peer) -> Result<Channel> {
        let seen = lock(&self.state)
            .seen
            .get(&peer.id)
            .filter(|seen| seen.at.elapsed() < SEEN_FOR)
            .map(|seen| seen.address);
        let saved = peer.address.parse::<SocketAddr>().ok();
        let key = channel::decode(&peer.key)?;
        let mut candidates: Vec<SocketAddr> = seen.into_iter().collect();
        candidates.extend(saved.filter(|address| Some(*address) != seen));
        for address in candidates {
            if let Ok(channel) = self.dial(address) {
                if channel.remote_key == key {
                    return Ok(channel);
                }
                channel.writer.close();
            }
        }
        Err(unavailable(&peer.name))
    }

    fn accept(self: Arc<Self>, listener: TcpListener) {
        while self.alive() {
            match listener.accept() {
                Ok((stream, address)) => {
                    if !channel::is_local(address.ip())
                        || self.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS
                    {
                        continue;
                    }
                    self.connections.fetch_add(1, Ordering::SeqCst);
                    let service = self.clone();
                    std::thread::spawn(move || {
                        let _ = service.serve(stream, address);
                        service.connections.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    fn open_discovery(&self, port: u16) -> Option<UdpSocket> {
        let opened = discovery::open(port);
        let problem = opened
            .as_ref()
            .err()
            .map(|error| Problem::here(Stage::Start, error));
        lock(&self.state).report(Stage::Start, problem);
        opened.ok()
    }

    fn discover(self: Arc<Self>, mut socket: Option<UdpSocket>, port: u16) {
        let mut buffer = [0_u8; 1024];
        let mut next = Instant::now();
        let mut joined = None;
        while self.alive() {
            let Some(open) = socket.as_ref() else {
                std::thread::sleep(Duration::from_millis(200));
                if Instant::now() >= next {
                    socket = self.open_discovery(port);
                    next = Instant::now();
                    if socket.is_none() {
                        next += Duration::from_secs(2);
                    }
                }
                continue;
            };
            if Instant::now() >= next {
                let lan = channel::own_ip();
                if joined != Some(lan) {
                    joined = self.join_discovery(open, lan, joined);
                }
                self.announce(open, port, lan);
                next = Instant::now() + Duration::from_secs(2);
            }
            let received = open.recv_from(&mut buffer);
            self.received(&buffer, received);
        }
    }

    fn join_discovery(
        &self,
        socket: &UdpSocket,
        lan: Ipv4Addr,
        previous: Option<Ipv4Addr>,
    ) -> Option<Ipv4Addr> {
        if let Some(old) = previous.filter(|old| !old.is_loopback()) {
            let _ = socket.leave_multicast_v4(&discovery::GROUP, &old);
        }
        let joined = discovery::join(socket, lan);
        let problem = joined
            .as_ref()
            .err()
            .map(|error| Problem::here(Stage::Start, error));
        lock(&self.state).report(Stage::Start, problem);
        joined.ok().map(|()| lan)
    }

    fn announce(&self, socket: &UdpSocket, port: u16, lan: Ipv4Addr) {
        let Ok(hello) = self.hello() else { return };
        let beacon = Beacon {
            app: APP.into(),
            id: self.id.clone(),
            name: hello.name,
            port: hello.port,
        };
        let bytes = serde_json::to_vec(&beacon).unwrap_or_default();
        self.sent(discovery::announce(socket, &bytes, port, lan));
    }

    fn sent(&self, sent: std::io::Result<()>) {
        let problem = sent.err().map(|error| Problem::here(Stage::Send, &error));
        lock(&self.state).report(Stage::Send, problem);
    }

    fn received(&self, buffer: &[u8], result: std::io::Result<(usize, SocketAddr)>) {
        match result {
            Ok((size, from)) => {
                lock(&self.state).report(Stage::Receive, None);
                self.heard(&buffer[..size], from);
            }
            Err(error) if discovery::receive_failed(&error) => {
                let problem = Problem::here(Stage::Receive, &error);
                lock(&self.state).report(Stage::Receive, Some(problem));
                std::thread::sleep(Duration::from_millis(200));
            }
            Err(_) => lock(&self.state).report(Stage::Receive, None),
        }
    }

    fn heard(&self, bytes: &[u8], from: SocketAddr) {
        if !channel::is_local(from.ip()) {
            return;
        }
        let Ok(beacon) = serde_json::from_slice::<Beacon>(bytes) else {
            return;
        };
        if beacon.app != APP || beacon.id == self.id || beacon.port == 0 {
            return;
        }
        let mut state = lock(&self.state);
        state.seen.retain(|_, seen| seen.at.elapsed() < SEEN_FOR);
        if state.seen.len() >= 64 && !state.seen.contains_key(&beacon.id) {
            return;
        }
        if from.ip().is_loopback()
            && state
                .seen
                .get(&beacon.id)
                .is_some_and(|seen| !seen.address.ip().is_loopback())
        {
            return;
        }
        state.seen.insert(
            beacon.id.chars().take(32).collect(),
            Seen {
                name: clean_name(&beacon.name),
                address: SocketAddr::new(from.ip(), beacon.port),
                at: Instant::now(),
            },
        );
    }

    fn watch(self: Arc<Self>) {
        while self.alive() {
            self.refresh_all();
            for _ in 0..25 {
                if !self.alive() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }

    fn refresh_all(&self) {
        let Ok(stored) = load(&self.paths) else {
            return;
        };
        for peer in stored.peers {
            if !self.alive() {
                return;
            }
            self.refresh(&peer);
        }
    }

    fn refresh(&self, peer: &Peer) {
        if lock(&self.state).pending.contains_key(&peer.id) {
            return;
        }
        let reply = self.connect(peer).and_then(|mut channel| {
            // A beacon from before the other computer restarted can name an old port.
            if let Ok(answered) = channel.reader.peer_addr() {
                if let Some(seen) = lock(&self.state).seen.get_mut(&peer.id) {
                    seen.address = answered;
                }
            }
            channel.writer.send(&Request::Models)?;
            channel.reader.set_timeout(Some(Duration::from_secs(15)))?;
            channel.reader.receive::<Reply>(CONTROL_LIMIT)
        });
        let online = match reply {
            Ok(Reply::Models { models, speech }) => {
                let seen = lock(&self.state)
                    .seen
                    .get(&peer.id)
                    .map(|seen| (seen.name.clone(), seen.address.to_string()));
                let (name, address) = seen.unwrap_or((peer.name.clone(), peer.address.clone()));
                if models != peer.models
                    || name != peer.name
                    || address != peer.address
                    || speech != peer.speech
                {
                    let _ = update_store(&self.paths, |stored| {
                        if let Some(item) = stored.peers.iter_mut().find(|item| item.id == peer.id)
                        {
                            item.models = models;
                            item.speech = speech;
                            item.name = name;
                            item.address = address;
                        }
                        Ok(())
                    });
                }
                true
            }
            Ok(Reply::Refused { .. }) => {
                let _ = forget(&self.paths, &peer.id);
                return;
            }
            _ => false,
        };
        lock(&self.state).online.insert(peer.id.clone(), online);
    }

    fn serve(self: &Arc<Self>, stream: TcpStream, from: SocketAddr) -> Result<()> {
        let mut channel = channel::handshake(stream, &self.private, false)?;
        let peer = self.allowed_key(&channel.remote_key);
        let limit = if peer.is_some() {
            channel::MAX_MESSAGE
        } else {
            4096
        };
        let request: Request = channel.reader.receive(limit)?;
        match (request, peer) {
            (Request::Pair { hello, commitment }, _) => {
                let nonce = channel::random()?;
                channel.writer.send(&Reply::Nonce {
                    hello: self.hello()?,
                    nonce: channel::encode(&nonce),
                })?;
                let PairMessage::Reveal { nonce: theirs } = channel.reader.receive(4096)? else {
                    return Err(Error::msg("unexpected pairing message"));
                };
                let theirs = channel::decode(&theirs)?;
                if channel::encode(&channel::digest(&[&theirs])) != commitment {
                    return Err(Error::msg("the pairing code could not be checked"));
                }
                let code = pairing_code(&channel.handshake, &theirs, &nonce);
                let address = SocketAddr::new(from.ip(), hello.port);
                self.pair(channel, hello.name, address, code)
            }
            (Request::Models, Some(_)) => channel.writer.send(&Reply::Models {
                models: self.shared()?,
                speech: Some(crate::app::speech_ready(&self.paths)),
            }),
            (Request::Revoke, Some(peer)) => {
                forget(&self.paths, &peer.id)?;
                channel.writer.send(&Reply::Ok)
            }
            (Request::Job(job), Some(peer)) => self.execute(channel, &peer, *job),
            (_, _) => channel.writer.send(&Reply::Refused {
                message: "this machine is not allowed".into(),
            }),
        }
    }

    fn shared(&self) -> Result<Vec<SharedModel>> {
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap_or_default();
        let key = read(self.paths.installed_models_path())
            + &read(self.paths.installed_runners_path())
            + &crate::app::preferred_models(&self.paths).join("\n");
        if let Some((cached, at, models)) = &lock(&self.state).shared {
            if *cached == key && at.elapsed() < Duration::from_secs(60) {
                return Ok(models.clone());
            }
        }
        let models = (self.factory)().shared_models()?;
        lock(&self.state).shared = Some((key, Instant::now(), models.clone()));
        Ok(models)
    }

    fn request_allow(self: &Arc<Self>, address: SocketAddr, expected: Option<&str>) -> Result<()> {
        let mut channel = self
            .dial(address)
            .map_err(|_| Error::msg(format!("no sharing machine answered at {address}")))?;
        let id = channel::machine_id(&channel.remote_key);
        if id == self.id {
            return Err(Error::msg("that address is this machine"));
        }
        if expected.is_some_and(|expected| expected != id) {
            return Err(Error::msg("that machine's identity changed"));
        }
        if self.allowed_key(&channel.remote_key).is_some() {
            return Ok(());
        }
        let nonce = channel::random()?;
        channel.writer.send(&Request::Pair {
            hello: self.hello()?,
            commitment: channel::encode(&channel::digest(&[&nonce])),
        })?;
        let Reply::Nonce {
            hello,
            nonce: theirs,
        } = channel.reader.receive(4096)?
        else {
            return Err(Error::msg("unexpected pairing message"));
        };
        let theirs = channel::decode(&theirs)?;
        channel.writer.send(&PairMessage::Reveal {
            nonce: channel::encode(&nonce),
        })?;
        let code = pairing_code(&channel.handshake, &nonce, &theirs);
        let decision = self.add_pending(&id, &hello.name, &code)?;
        let service = self.clone();
        std::thread::spawn(move || {
            let _ = service.finish_pair(channel, id, hello.name, address, decision);
        });
        Ok(())
    }

    fn add_pending(&self, id: &str, name: &str, code: &str) -> Result<mpsc::Receiver<bool>> {
        let mut state = lock(&self.state);
        if state.pending.len() >= 4 || state.pending.contains_key(id) {
            return Err(Error::msg("another request is already waiting"));
        }
        let (decision, receiver) = mpsc::channel();
        state.pending.insert(
            id.into(),
            Pending {
                name: clean_name(name),
                code: code.into(),
                confirmed: false,
                decision,
            },
        );
        Ok(receiver)
    }

    fn pair(
        self: &Arc<Self>,
        channel: Channel,
        name: String,
        address: SocketAddr,
        code: String,
    ) -> Result<()> {
        let id = channel::machine_id(&channel.remote_key);
        let decision = self.add_pending(&id, &name, &code)?;
        self.finish_pair(channel, id, name, address, decision)
    }

    fn decide(&self, id: &str, allow: bool) -> Result<()> {
        let mut state = lock(&self.state);
        let pending = state
            .pending
            .get_mut(id)
            .ok_or_else(|| Error::msg("that request is no longer waiting"))?;
        pending.confirmed = allow;
        let _ = pending.decision.send(allow);
        if !allow {
            state.pending.remove(id);
        }
        Ok(())
    }

    fn finish_pair(
        &self,
        channel: Channel,
        id: String,
        name: String,
        address: SocketAddr,
        decision: mpsc::Receiver<bool>,
    ) -> Result<()> {
        let Channel {
            mut reader,
            writer,
            remote_key,
            ..
        } = channel;
        reader.set_timeout(None)?;
        let (remote, replies) = mpsc::channel();
        std::thread::spawn(move || {
            while let Ok(reply) = reader.receive::<PairMessage>(4096) {
                if remote.send(reply).is_err() {
                    break;
                }
            }
        });
        let started = Instant::now();
        let (mut mine, mut theirs) = (false, false);
        let accepted = loop {
            if mine && theirs {
                break true;
            }
            if !self.alive() || started.elapsed() > PAIR_FOR {
                let _ = writer.send(&PairMessage::Reject);
                break false;
            }
            if !mine {
                match decision.recv_timeout(Duration::from_millis(50)) {
                    Ok(true) => {
                        mine = writer.send(&PairMessage::Confirm).is_ok();
                        if !mine {
                            break false;
                        }
                    }
                    Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                        let _ = writer.send(&PairMessage::Reject);
                        break false;
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                }
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
            if !theirs {
                match replies.try_recv() {
                    Ok(PairMessage::Confirm) => theirs = true,
                    Ok(_) | Err(mpsc::TryRecvError::Disconnected) => break false,
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
        };
        if accepted {
            let peer = Peer {
                id: id.clone(),
                name: clean_name(&name),
                key: channel::encode(&remote_key),
                address: address.to_string(),
                models: Vec::new(),
                speech: None,
            };
            update_store(&self.paths, |stored| {
                stored.peers.retain(|item| item.id != peer.id);
                stored.peers.push(peer.clone());
                Ok(())
            })?;
            let _ = writer.send(&PairMessage::Saved);
            let _ = replies.recv_timeout(channel::HANDSHAKE_TIMEOUT);
            lock(&self.state).pending.remove(&id);
            writer.close();
            self.refresh(&peer);
        } else {
            lock(&self.state).pending.remove(&id);
            writer.close();
        }
        Ok(())
    }

    pub(crate) fn begin_job(
        &self,
        peer: &str,
        machine: &str,
        model: &str,
        kind: JobKind,
        incoming: bool,
    ) -> (u64, Arc<AtomicBool>) {
        let mut state = lock(&self.state);
        state.next_job += 1;
        let id = state.next_job;
        let cancel = Arc::new(AtomicBool::new(false));
        state.jobs.push(ActiveJob {
            view: JobView {
                id,
                machine: machine.into(),
                model: model.into(),
                kind,
                incoming,
                state: "running".into(),
                position: 0,
            },
            peer: peer.into(),
            cancel: cancel.clone(),
        });
        (id, cancel)
    }

    pub(crate) fn job_state(&self, id: u64, position: usize) {
        if let Some(job) = lock(&self.state)
            .jobs
            .iter_mut()
            .find(|job| job.view.id == id)
        {
            job.view.state = if position > 0 { "queued" } else { "running" }.into();
            job.view.position = position;
        }
    }

    pub(crate) fn end_job(&self, id: u64, outcome: &str) {
        let mut state = lock(&self.state);
        if let Some(index) = state.jobs.iter().position(|job| job.view.id == id) {
            let job = state.jobs.remove(index);
            if !job.view.incoming && job.view.kind != JobKind::Embedding {
                state.last_job = Some(JobView {
                    state: outcome.into(),
                    position: 0,
                    ..job.view
                });
            }
        }
    }

    /// Waits in arrival order until this machine is free to run a remote job.
    pub(crate) fn take_turn(
        self: &Arc<Self>,
        cancel: &AtomicBool,
        queued: &mut dyn FnMut(usize),
    ) -> Result<Turn> {
        let mut queue = lock(&self.queue);
        queue.next += 1;
        let ticket = queue.next;
        queue.waiting.push_back(ticket);
        let mut shown = None;
        loop {
            if cancel.load(Ordering::SeqCst) || !self.alive() {
                queue.waiting.retain(|item| *item != ticket);
                self.queue_changed.notify_all();
                return Err(Error::msg(crate::scheduler::STOPPED));
            }
            let ahead = queue
                .waiting
                .iter()
                .position(|item| *item == ticket)
                .unwrap_or(0);
            let busy = queue.running
                || crate::scheduler::foreground_busy()
                || crate::image_job::active(&self.paths);
            if ahead == 0 && !busy {
                queue.waiting.pop_front();
                queue.running = true;
                return Ok(Turn(self.clone()));
            }
            let position = ahead + 1;
            if shown != Some(position) {
                shown = Some(position);
                drop(queue);
                queued(position);
                queue = lock(&self.queue);
                continue;
            }
            queue = self
                .queue_changed
                .wait_timeout(queue, Duration::from_millis(100))
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }

    fn execute(self: &Arc<Self>, channel: Channel, peer: &Peer, job: JobRequest) -> Result<()> {
        let writer = channel.writer.clone();
        let result = jobs::execute(self, channel, &peer.id, &peer.name, job);
        writer.close();
        result
    }
}

pub(crate) struct Turn(Arc<Service>);

impl Drop for Turn {
    fn drop(&mut self) {
        lock(&self.0.queue).running = false;
        self.0.queue_changed.notify_all();
    }
}

pub fn unavailable(machine: &str) -> Error {
    Error::msg(format!("{machine} is unavailable"))
}

pub fn remote_unavailable(paths: &AppPaths, id: &str) -> Error {
    let machine = split_remote(id).map(|(machine, _)| machine).unwrap_or("");
    let name = load(paths)
        .ok()
        .and_then(|stored| stored.peers.into_iter().find(|peer| peer.id == machine))
        .map(|peer| peer.name)
        .unwrap_or_else(|| "the other machine".into());
    unavailable(&name)
}

/// Sends one job to an allowed machine and forwards its progress.
pub fn run_job(
    paths: &AppPaths,
    machine: &str,
    job: JobRequest,
    cancel: &dyn Fn() -> bool,
    event: &mut dyn FnMut(jobs::Event) -> Result<()>,
) -> Result<JobOutput> {
    let service = running(paths).map_err(|_| remote_unavailable(paths, &remote_id(machine, "")))?;
    let peer = service.peer(machine)?;
    let model = peer
        .models
        .iter()
        .find(|model| model.id == job.model_id)
        .map(|model| model.name.clone())
        .unwrap_or_else(|| job.model_id.clone());
    let channel = service.connect(&peer).inspect_err(|_| {
        lock(&service.state).online.insert(peer.id.clone(), false);
    })?;
    let (id, stop) = service.begin_job(&peer.id, &peer.name, &model, job.kind, false);
    let writer: Writer = channel.writer.clone();
    let result = jobs::follow(
        &service,
        id,
        channel,
        &peer.name,
        job,
        &|| cancel() || stop.load(Ordering::SeqCst),
        event,
    );
    writer.close();
    if result
        .as_ref()
        .is_err_and(|error| error.to_string() == routes::BUSY)
    {
        lock(&service.state).jobs.retain(|job| job.view.id != id);
        return result;
    }
    let outcome = match &result {
        Ok(output) if output.stopped => "stopped",
        Ok(_) => "done",
        Err(error) if error.to_string() == crate::scheduler::STOPPED => "stopped",
        Err(_) => "failed",
    };
    service.end_job(id, outcome);
    result
}

#[cfg(test)]
mod tests;
