//! The providers a user registered. Each one keeps a single sign-in that every
//! kind of model call from that provider reuses.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{cli, disconnect, load, preset, split_id, update, Connection, Store, PRESETS};
use crate::error::{Error, Result};
use crate::model_options::TYPES;
use crate::paths::AppPaths;
use crate::settings::Settings;

pub const LOCAL: &str = "local";
/// The computers allowed on the local network.
pub const NETWORK: &str = "network";
const NETWORK_NAME: &str = "Local network";

/// The model types every hosted provider and command-line tool can serve.
pub const HOSTED_TYPES: [&str; 2] = ["conversation", "image_recognition"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Registration {
    pub enabled: bool,
    pub label: String,
    /// Supported model types the user turned off for this provider.
    pub off_types: Vec<String>,
    pub venice_prompt: bool,
}

impl Default for Registration {
    fn default() -> Self {
        Self {
            enabled: true,
            label: String::new(),
            off_types: Vec::new(),
            venice_prompt: false,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Changes {
    pub enabled: Option<bool>,
    pub label: Option<String>,
    pub off_types: Option<Vec<String>>,
    pub venice_prompt: Option<bool>,
}

/// One registered provider as the page and the local MCP see it.
#[derive(Debug, Clone, Serialize)]
pub struct Registered {
    pub id: &'static str,
    pub kind: &'static str,
    pub name: String,
    pub label: String,
    pub enabled: bool,
    pub connected: bool,
    pub supported: Vec<&'static str>,
    pub types: Vec<&'static str>,
    pub venice_prompt: bool,
}

fn known(id: &str) -> Result<(&'static str, &'static str, &'static str)> {
    if id == LOCAL {
        return Ok((LOCAL, "local", "Local"));
    }
    if id == NETWORK {
        return Ok((NETWORK, "network", NETWORK_NAME));
    }
    if let Ok(found) = preset(id) {
        return Ok((found.id, "api", found.name));
    }
    cli::tool(id)
        .map(|tool| (tool.id, "cli", tool.name))
        .map_err(|_| Error::msg(format!("unknown provider: {id}")))
}

/// The model types a provider can run with its saved sign-in.
pub(crate) fn supported(id: &str, connection: Option<&Connection>) -> Vec<&'static str> {
    let extra: &[&'static str] = match id {
        LOCAL | "openrouter" | "nanogpt" | "huggingface" | "custom" => return TYPES.to_vec(),
        // A ChatGPT plan sign-in only reaches the Responses API.
        "openai" if connection.is_some_and(|saved| saved.method == "oauth" && saved.ready()) => &[],
        "openai" => return TYPES.to_vec(),
        NETWORK => &["image_generation", "audio", "embedding"],
        "groq" => &["audio", "guard"],
        "together" => &["audio"],
        "venice" => &["image_generation", "audio", "embedding"],
        _ => &[],
    };
    HOSTED_TYPES.iter().chain(extra).copied().collect()
}

pub fn supported_by(paths: &AppPaths, id: &str) -> Result<Vec<&'static str>> {
    let (id, _, _) = known(id)?;
    Ok(supported(id, load(paths)?.connections.get(id)))
}

fn registered(store: &Store, id: &str) -> bool {
    store.registered.contains_key(id)
        || store.connections.get(id).is_some_and(Connection::ready)
        || store
            .models
            .iter()
            .any(|model| split_id(&model.id).is_ok_and(|(_, owner, _)| owner == id))
}

fn entry(store: &Store, id: &'static str, kind: &'static str, name: &'static str) -> Registered {
    let saved = store.registered.get(id).cloned().unwrap_or_default();
    let supported = supported(id, store.connections.get(id));
    let types = supported
        .iter()
        .copied()
        .filter(|kind| !saved.off_types.iter().any(|off| off == kind))
        .collect();
    Registered {
        id,
        kind,
        name: if saved.label.is_empty() {
            name.to_string()
        } else {
            saved.label.clone()
        },
        label: saved.label,
        enabled: saved.enabled,
        connected: kind != "api" || store.connections.get(id).is_some_and(Connection::ready),
        supported,
        types,
        venice_prompt: saved.venice_prompt,
    }
}

fn every() -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    [
        (LOCAL, "local", "Local"),
        (NETWORK, "network", NETWORK_NAME),
    ]
    .into_iter()
    .chain(PRESETS.iter().map(|item| (item.id, "api", item.name)))
    .chain(cli::TOOLS.iter().map(|tool| (tool.id, "cli", tool.name)))
}

pub(crate) fn list(store: &Store) -> Vec<Registered> {
    every()
        .filter(|(id, _, _)| registered(store, id))
        .map(|(id, kind, name)| entry(store, id, kind, name))
        .collect()
}

pub(crate) fn available(store: &Store) -> Vec<Value> {
    every()
        .filter(|(id, _, _)| !registered(store, id))
        .map(|(id, kind, name)| json!({ "id": id, "kind": kind, "name": name }))
        .collect()
}

/// Whether this install already has local runners or local models on disk.
pub(crate) fn has_local_setup(paths: &AppPaths) -> bool {
    crate::runners::load_installed(paths).is_ok_and(|runners| !runners.is_empty())
        || crate::models::load_installed(paths).is_ok_and(|models| !models.is_empty())
}

/// Keeps Local registered for installs that already use local runners or models.
pub(crate) fn adopt_local(paths: &AppPaths, store: &mut Store) {
    if !store.registered.contains_key(LOCAL) && has_local_setup(paths) {
        remember(store, LOCAL);
    }
}

/// Keeps Local network registered for installs that already share models.
pub(crate) fn adopt_network(paths: &AppPaths, store: &mut Store) {
    if !store.network_removed
        && !store.registered.contains_key(NETWORK)
        && crate::network::in_use(paths)
    {
        remember(store, NETWORK);
    }
}

/// Registers Local network when model sharing is turned on.
pub(crate) fn sharing_started(paths: &AppPaths) -> Result<()> {
    register(paths, NETWORK)
}

pub fn local_registered(paths: &AppPaths) -> bool {
    load(paths).is_ok_and(|store| registered(&store, LOCAL))
}

pub fn providers(paths: &AppPaths) -> Result<Vec<Registered>> {
    Ok(list(&load(paths)?))
}

/// The enabled providers that can serve one model type.
pub fn serving(paths: &AppPaths, kind: &str) -> Result<Vec<Registered>> {
    if !TYPES.contains(&kind) {
        return Err(Error::msg(format!("unknown model type: {kind}")));
    }
    Ok(providers(paths)?
        .into_iter()
        .filter(|item| item.enabled && item.types.contains(&kind))
        .collect())
}

pub(crate) fn remember(store: &mut Store, id: &str) {
    store.registered.entry(id.to_string()).or_default();
}

pub(crate) fn register(paths: &AppPaths, id: &str) -> Result<()> {
    let (id, _, _) = known(id)?;
    update(paths, |store| {
        remember(store, id);
        if id == NETWORK {
            store.network_removed = false;
        }
        Ok(())
    })
}

pub(crate) fn configure(paths: &AppPaths, id: &str, changes: Changes) -> Result<()> {
    let (id, _, _) = known(id)?;
    if let Some(off) = &changes.off_types {
        let allowed = supported_by(paths, id)?;
        if let Some(wrong) = off.iter().find(|kind| !allowed.contains(&kind.as_str())) {
            return Err(Error::msg(format!("this provider cannot serve {wrong}")));
        }
    }
    update(paths, |store| {
        if !registered(store, id) {
            return Err(Error::msg(format!("add the {id} provider first")));
        }
        let saved = store.registered.entry(id.to_string()).or_default();
        if let Some(enabled) = changes.enabled {
            saved.enabled = enabled;
        }
        if let Some(label) = changes.label {
            saved.label = label.trim().chars().take(60).collect();
        }
        if let Some(off) = changes.off_types {
            saved.off_types = off;
        }
        if let Some(on) = changes.venice_prompt {
            saved.venice_prompt = on && id == "venice";
        }
        Ok(())
    })
}

/// Removes a provider, its sign-in, and the models chosen from it.
pub(crate) fn remove(paths: &AppPaths, id: &str) -> Result<bool> {
    let (id, kind, _) = known(id)?;
    if id == LOCAL {
        return Err(Error::msg(
            "the Local provider cannot be removed. Turn it off instead",
        ));
    }
    let revoked = if kind == "api" {
        disconnect(paths, id)?
    } else {
        true
    };
    if id == NETWORK {
        crate::network::act(
            paths,
            crate::network::NetworkAction::Enable { enabled: false },
        )?;
    }
    update(paths, |store| {
        store.grants.retain(|grant| grant.provider != id);
        store.registered.remove(id);
        if id == NETWORK {
            store.network_removed = true;
        }
        store
            .models
            .retain(|model| !split_id(&model.id).is_ok_and(|(_, owner, _)| owner == id));
        Ok(())
    })?;
    release(paths, id)?;
    Ok(revoked)
}

/// Returns the image, audio, embedding, and guard choices of a removed provider to the defaults.
fn release(paths: &AppPaths, id: &str) -> Result<()> {
    let mut settings = Settings::load(paths)?;
    let owned = |model: &str| {
        if id == NETWORK {
            return crate::network::is_remote(model);
        }
        split_id(model).is_ok_and(|(_, owner, _)| owner == id)
    };
    let mut changed = false;
    if owned(&settings.embedding_model_id) {
        let defaults = Settings::default();
        settings.embedding_model_id.clear();
        settings.embedding_setup_id.clear();
        settings.embedding_query_prefix = defaults.embedding_query_prefix;
        settings.embedding_passage_prefix = defaults.embedding_passage_prefix;
        changed = true;
    }
    if owned(&settings.image_generation_model_id) {
        settings.image_generation_model_id.clear();
        settings.image_generation_setup_id.clear();
        changed = true;
    }
    for model in [&mut settings.audio_model_id, &mut settings.guard_model_id] {
        if owned(model) {
            model.clear();
            changed = true;
        }
    }
    if changed {
        settings.save(paths)?;
    }
    Ok(())
}

pub(crate) fn venice_prompt(paths: &AppPaths) -> bool {
    load(paths).is_ok_and(|store| {
        store
            .registered
            .get("venice")
            .is_some_and(|saved| saved.venice_prompt)
    })
}
