//! Chooses which computer runs each kind of work.

use std::cell::Cell;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::{
    load, lock, remote_id, service, split_remote, update_store, JobKind, Peer, SharedModel, Stored,
};
use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::settings::Settings;

pub(crate) const BUSY: &str = "the other computer is busy";
const FALLBACK_QUIET: Duration = Duration::from_secs(5);

/// Every kind of work the app can send to another computer, in the order shown.
pub const KINDS: [JobKind; 6] = [
    JobKind::Text,
    JobKind::Image,
    JobKind::Speech,
    JobKind::Audio,
    JobKind::Embedding,
    JobKind::Vision,
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteView {
    pub kind: JobKind,
    /// The chosen computer. Empty means this computer.
    pub machine: String,
    /// False when the chosen computer is offline or has no suitable model.
    pub available: bool,
    /// Online allowed computers that have a suitable model for this kind.
    pub choices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FallbackView {
    pub id: u64,
    pub kind: JobKind,
    pub machine: String,
    pub busy: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Mode {
    #[default]
    Normal,
    /// Jobs on this thread must stay on this computer.
    Here,
    /// A routed job is being sent. `streamed` is true once it produced output.
    Routed { streamed: bool },
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Normal) };
}

pub(crate) struct Scope(Mode);

impl Scope {
    fn enter(mode: Mode) -> Self {
        Self(MODE.with(|current| current.replace(mode)))
    }

    /// Keeps work on this thread on this computer.
    pub(crate) fn here() -> Self {
        Self::enter(Mode::Here)
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        MODE.with(|current| current.set(self.0));
    }
}

/// Watches a routed job's events for signs that the other computer is busy.
pub(super) fn watch(event: &super::jobs::Event) -> Result<()> {
    use super::jobs::Event;
    let Mode::Routed { streamed } = MODE.with(Cell::get) else {
        return Ok(());
    };
    match event {
        Event::Queued { .. } if !streamed => Err(Error::msg(BUSY)),
        Event::Status { phase } if phase.starts_with("waiting") && !streamed => {
            Err(Error::msg(BUSY))
        }
        Event::Chunk { .. } | Event::Progress { .. } => {
            MODE.with(|current| current.set(Mode::Routed { streamed: true }));
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Where each kind of work keeps its chosen model.
fn slot(settings: &mut Settings, kind: JobKind) -> Option<(&mut String, Option<&mut String>)> {
    Some(match kind {
        JobKind::Text => (
            &mut settings.conversation_model_id,
            Some(&mut settings.conversation_setup_id),
        ),
        JobKind::Vision => (
            &mut settings.image_recognition_model_id,
            Some(&mut settings.image_recognition_setup_id),
        ),
        JobKind::Image => (
            &mut settings.image_generation_model_id,
            Some(&mut settings.image_generation_setup_id),
        ),
        JobKind::Embedding => (
            &mut settings.embedding_model_id,
            Some(&mut settings.embedding_setup_id),
        ),
        JobKind::Audio => (&mut settings.audio_model_id, None),
        JobKind::Speech => return None,
    })
}

fn saved_model(paths: &AppPaths, settings: &Settings, kind: JobKind) -> String {
    let mut copy = settings.clone();
    let Some((model, setup)) = slot(&mut copy, kind) else {
        return String::new();
    };
    // Conversation follows its saved setup first, as chats do.
    if kind == JobKind::Text {
        if let Some(found) = setup.and_then(|id| crate::setups::setup_by_id(paths, id.trim()).ok())
        {
            return found.model_id;
        }
    }
    model.trim().to_string()
}

/// The model chosen for a kind of work.
fn chosen_model(paths: &AppPaths, kind: JobKind) -> String {
    let settings = Settings::load(paths).unwrap_or_default();
    if kind == JobKind::Vision {
        // A Conversation model that reads images does the image recognition work.
        let talking = saved_model(paths, &settings, JobKind::Text);
        if sees_images(paths, &talking) {
            return talking;
        }
    }
    saved_model(paths, &settings, kind)
}

fn sees_images(paths: &AppPaths, id: &str) -> bool {
    if super::is_remote(id) {
        super::remote_sees_images(paths, id)
    } else if crate::providers::is_external(id) {
        crate::providers::saved_model(paths, id).is_ok_and(|model| model.vision)
    } else {
        !id.is_empty()
            && crate::models::model_file(paths, id)
                .is_ok_and(|model| crate::model_runtime::sees_images(&model))
    }
}

fn chosen(paths: &AppPaths, stored: &Stored, kind: JobKind) -> String {
    if kind == JobKind::Speech {
        return stored.speech_machine.clone();
    }
    if stored.peers.is_empty() {
        return String::new();
    }
    split_remote(&chosen_model(paths, kind))
        .map(|(machine, _)| machine)
        .filter(|machine| stored.peers.iter().any(|peer| peer.id == *machine))
        .unwrap_or_default()
        .to_string()
}

/// Saves a model as the one a kind of work uses. The new model keeps the setup values used before.
fn use_model(paths: &AppPaths, settings: &mut Settings, kind: JobKind, id: String) -> Result<()> {
    let before = saved_model(paths, settings, kind);
    if kind == JobKind::Text && !id.is_empty() {
        settings.conversation_chosen = true;
    }
    let Some((model, kept)) = slot(settings, kind) else {
        return Ok(());
    };
    *model = id.clone();
    let Some(kept) = kept else {
        return Ok(());
    };
    let setups = crate::setups::list_setups(paths)?;
    let previous = setups
        .iter()
        .find(|setup| !kept.trim().is_empty() && setup.id == kept.trim())
        .or_else(|| {
            setups
                .iter()
                .find(|setup| !before.is_empty() && setup.model_id == before)
        });
    let own = setups.iter().find(|setup| setup.model_id == id);
    *kept = match (own, previous) {
        (Some(own), _) => own.id.clone(),
        (None, Some(previous)) if !id.is_empty() => {
            let copy = crate::setups::copy_setup(paths, &previous.id)?;
            let draft = crate::setups::ModelSetupDraft {
                id: Some(copy.id),
                name: previous.name.clone(),
                model_id: id,
                ..Default::default()
            };
            crate::setups::save_setup(paths, draft)?.id
        }
        _ => String::new(),
    };
    Ok(())
}

/// Moves one kind of work to the matching model on another computer, or back to this one.
fn move_work(
    paths: &AppPaths,
    settings: &mut Settings,
    peer: Option<&Peer>,
    kind: JobKind,
) -> Result<()> {
    let before = saved_model(paths, settings, kind);
    let owner = owner_id(&before);
    match peer {
        Some(peer) => match pick(peer, kind, Some(owner)) {
            Some(model) => use_model(paths, settings, kind, remote_id(&peer.id, &model.id)),
            None => Ok(()),
        },
        None if super::is_remote(&before) => {
            let here = fallback_model(paths, kind, &before).unwrap_or_default();
            use_model(paths, settings, kind, here)
        }
        None => Ok(()),
    }
}

pub(super) fn choose(paths: &AppPaths, kind: JobKind, id: String) -> Result<()> {
    if kind == JobKind::Speech {
        return update_store(paths, |stored| {
            if !id.is_empty() {
                supporting(stored, kind, &id)?;
            }
            stored.speech_machine = id;
            Ok(())
        });
    }
    let peer = if id.is_empty() {
        None
    } else {
        Some(supporting(&load_or_empty(paths)?, kind, &id)?.clone())
    };
    let mut settings = Settings::load(paths)?;
    move_work(paths, &mut settings, peer.as_ref(), kind)?;
    settings.save(paths)
}

fn load_or_empty(paths: &AppPaths) -> Result<Stored> {
    let _guard = lock(&super::STORE);
    Ok(super::read_store(paths)?.unwrap_or_default())
}

fn supporting<'a>(stored: &'a Stored, kind: JobKind, id: &str) -> Result<&'a Peer> {
    let peer = stored
        .peers
        .iter()
        .find(|peer| peer.id == id)
        .ok_or_else(|| Error::msg("that machine is not allowed"))?;
    if !supports(peer, kind) {
        return Err(Error::msg(format!(
            "{} has no suitable model for this work",
            peer.name
        )));
    }
    Ok(peer)
}

/// Turns a computer saved by an older version into a model chosen on that computer.
pub(super) fn migrate(paths: &AppPaths) -> Result<()> {
    let stored = load_or_empty(paths)?;
    if stored.routes.is_empty() {
        return Ok(());
    }
    let mut settings = Settings::load(paths)?;
    for (&kind, machine) in &stored.routes {
        let before = saved_model(paths, &settings, kind);
        let peer = stored.peers.iter().find(|peer| peer.id == *machine);
        if peer.is_some() && !super::is_remote(&before) && !crate::providers::is_external(&before) {
            move_work(paths, &mut settings, peer, kind)?;
            let after = saved_model(paths, &settings, kind);
            if super::is_remote(&after) && crate::thinking::saved(paths, owner_id(&after)) {
                crate::thinking::save(paths, &after, true)?;
            }
        }
    }
    settings.save(paths)?;
    update_store(paths, |stored| {
        stored.routes.clear();
        Ok(())
    })
}

/// Whether `id` is the remote model chosen for this kind of work while sharing is on.
pub(crate) fn follows(paths: &AppPaths, kind: JobKind, id: &str) -> bool {
    super::is_remote(id)
        && MODE.with(Cell::get) == Mode::Normal
        && service(paths).is_some()
        && chosen_model(paths, kind) == id
}

fn useful_here(kind: JobKind, model: &crate::models::InstalledModel) -> bool {
    let embedding = crate::embed_runtime::usable_embedding(model);
    crate::models::model_present(model)
        && match kind {
            JobKind::Text => {
                model.format.is_text() && !embedding && !crate::recommended::is_guard_model(model)
            }
            JobKind::Vision => crate::model_runtime::sees_images(model),
            JobKind::Image => model.format == ModelFormat::Image,
            JobKind::Audio => model.format == ModelFormat::Audio,
            JobKind::Embedding => embedding,
            JobKind::Speech => false,
        }
}

/// The model this computer runs when the chosen remote model cannot take the work.
pub(crate) fn fallback_model(paths: &AppPaths, kind: JobKind, remote: &str) -> Option<String> {
    let models: Vec<_> = crate::models::list_installed_models(paths)
        .ok()?
        .into_iter()
        .filter(|model| useful_here(kind, model))
        .collect();
    let owner = owner_id(remote);
    models
        .iter()
        .find(|model| model.id == owner)
        .or_else(|| {
            models.iter().find(|model| {
                !crate::mock::is_mock_model(&model.id)
                    && (kind != JobKind::Text || model.format != ModelFormat::Vision)
            })
        })
        .or_else(|| {
            models
                .iter()
                .find(|model| kind != JobKind::Text || model.format != ModelFormat::Vision)
        })
        .or_else(|| models.first())
        .map(|model| model.id.clone())
}

pub fn suitable(kind: JobKind, model: &SharedModel) -> bool {
    let embedding = model.format == ModelFormat::Embedding
        || (model.format == ModelFormat::Gguf
            && crate::embed_runtime::looks_like_embedding(&model.id, &model.name));
    match kind {
        JobKind::Text => {
            model.format.is_text()
                && !embedding
                && !crate::recommended::looks_like_guard(&format!("{} {}", model.id, model.name))
        }
        JobKind::Vision => model.format == ModelFormat::Vision || model.sees_images,
        JobKind::Image => model.format == ModelFormat::Image,
        JobKind::Audio => model.format == ModelFormat::Audio,
        JobKind::Embedding => embedding,
        JobKind::Speech => false,
    }
}

fn supports(peer: &Peer, kind: JobKind) -> bool {
    match kind {
        JobKind::Speech => peer.speech.unwrap_or(true),
        _ => peer.models.iter().any(|model| suitable(kind, model)),
    }
}

/// Picks the matching model, then the other computer's own default, then its first real model.
fn pick<'a>(peer: &'a Peer, kind: JobKind, wanted: Option<&str>) -> Option<&'a SharedModel> {
    let models: Vec<&SharedModel> = peer
        .models
        .iter()
        .filter(|model| suitable(kind, model))
        .collect();
    let real = |model: &SharedModel| !crate::mock::is_mock_model(&model.id);
    let dedicated = |model: &SharedModel| match kind {
        JobKind::Text => model.format != ModelFormat::Vision,
        JobKind::Vision => model.format == ModelFormat::Vision,
        _ => true,
    };
    models
        .iter()
        .find(|model| Some(model.id.as_str()) == wanted && real(model))
        .or_else(|| models.iter().find(|model| model.preferred.contains(&kind)))
        .or_else(|| models.iter().find(|model| real(model) && dedicated(model)))
        .or_else(|| models.iter().find(|model| real(model)))
        .or_else(|| models.first())
        .copied()
}

pub(super) fn views(
    paths: &AppPaths,
    stored: &Stored,
    online: &dyn Fn(&str) -> bool,
) -> Vec<RouteView> {
    KINDS
        .iter()
        .map(|&kind| {
            let machine = chosen(paths, stored, kind);
            let choices: Vec<String> = stored
                .peers
                .iter()
                .filter(|peer| online(&peer.id) && supports(peer, kind))
                .map(|peer| peer.id.clone())
                .collect();
            RouteView {
                kind,
                available: machine.is_empty() || choices.contains(&machine),
                machine,
                choices,
            }
        })
        .collect()
}

/// The computer chosen for a kind of work and the model it would run.
struct Target {
    machine: String,
    name: String,
    model: Option<String>,
    online: bool,
}

fn target(paths: &AppPaths, kind: JobKind, wanted: Option<&str>) -> Option<Target> {
    if MODE.with(Cell::get) != Mode::Normal {
        return None;
    }
    let service = service(paths)?;
    let stored = load(paths).ok()?;
    if stored.peers.is_empty() {
        return None;
    }
    let (machine, model) = if kind == JobKind::Speech {
        let peer = stored
            .peers
            .iter()
            .find(|peer| peer.id == stored.speech_machine)?;
        (
            peer.id.clone(),
            supports(peer, kind).then(|| crate::app::SPEECH_JOB.to_string()),
        )
    } else {
        let chosen = chosen_model(paths, kind);
        if wanted.is_some_and(|id| super::is_remote(id) && id != chosen) {
            return None;
        }
        let (machine, model) = split_remote(&chosen)?;
        let peer = stored.peers.iter().find(|peer| peer.id == machine)?;
        let present = peer.models.iter().any(|item| item.id == model);
        (machine.to_string(), present.then(|| model.to_string()))
    };
    let peer = stored.peers.iter().find(|peer| peer.id == machine)?;
    let online = lock(&service.state)
        .online
        .get(&peer.id)
        .copied()
        .unwrap_or(true);
    Some(Target {
        machine: peer.id.clone(),
        name: peer.name.clone(),
        model,
        online,
    })
}

/// The remote model a kind of work would use right now, when its chosen computer can run it.
pub fn available_model(paths: &AppPaths, kind: JobKind, wanted: Option<&str>) -> Option<String> {
    let target = target(paths, kind, wanted)?;
    if !target.online {
        return None;
    }
    target.model.map(|model| remote_id(&target.machine, &model))
}

fn fell_back(paths: &AppPaths, kind: JobKind, machine: &str, busy: bool) {
    let Some(service) = service(paths) else {
        return;
    };
    let mut state = lock(&service.state);
    if let Some((at, last)) = &state.fallback {
        if last.machine == machine
            && last.kind == kind
            && last.busy == busy
            && at.elapsed() < FALLBACK_QUIET
        {
            return;
        }
    }
    state.next_fallback += 1;
    state.fallback = Some((
        Instant::now(),
        FallbackView {
            id: state.next_fallback,
            kind,
            machine: machine.into(),
            busy,
        },
    ));
    drop(state);
    crate::logging::event(
        paths,
        "network",
        "route_fallback",
        crate::logging::LogLevel::Warn,
        if busy { "busy" } else { "unavailable" },
        Some((kind, machine)),
    );
}

/// Records that a kind of work stays here because its chosen computer cannot take it.
pub(crate) fn note_unavailable(paths: &AppPaths, kind: JobKind) {
    if let Some(target) = target(paths, kind, None) {
        fell_back(paths, kind, &target.name, false);
    }
}

/// Runs work on the computer chosen for `kind`. `None` means this computer should run it.
pub(crate) fn run<T>(
    paths: &AppPaths,
    kind: JobKind,
    wanted: Option<&str>,
    job: impl FnOnce(&str) -> Result<T>,
) -> Option<Result<T>> {
    let target = target(paths, kind, wanted)?;
    let model = match target.model {
        Some(model) if target.online => model,
        _ => {
            fell_back(paths, kind, &target.name, false);
            return None;
        }
    };
    let id = remote_id(&target.machine, &model);
    let scope = Scope::enter(Mode::Routed { streamed: false });
    let result = job(&id);
    let streamed = MODE.with(Cell::get) == (Mode::Routed { streamed: true });
    drop(scope);
    match result {
        Err(error) if !streamed && error.to_string() == BUSY => {
            fell_back(paths, kind, &target.name, true);
            None
        }
        Err(error)
            if !streamed && error.to_string() == super::unavailable(&target.name).to_string() =>
        {
            fell_back(paths, kind, &target.name, false);
            None
        }
        other => Some(other),
    }
}

/// The id a model has on the computer that owns it.
pub(crate) fn owner_id(id: &str) -> &str {
    split_remote(id).map_or(id, |(_, model)| model)
}
