//! Permission to send content is separate from authentication and model selection.
//! Only the desktop exposes these operations. Never accept grants in settings,
//! provider actions, model replies or MCP tool arguments.
use super::{cli, load, preset, split_id, update, AppPaths, Error, Kind, Result, Store};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Purpose {
    Conversation,
    ImageRecognition,
    ImageGeneration,
    Audio,
    Embedding,
    Guard,
}

// Each purpose has a fixed data disclosure in both UI locales. Introduce a new
// scope before sending a new data type (e.g. pixels to a future output guard).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Grant {
    pub provider: String,
    pub purpose: Purpose,
    pub name: String,
    endpoint: String,
}

fn scope(store: &Store, id: &str, purpose: Purpose) -> Result<Grant> {
    let (kind, owner, _) = split_id(id)?;
    let mut name = match kind {
        Kind::Api => preset(owner)?.name.to_owned(),
        Kind::Cli => cli::tool(owner)?.name.to_owned(),
    };
    let endpoint = if owner == "custom" {
        let base = store
            .connections
            .get(owner)
            .ok_or_else(|| Error::msg("Connect the custom provider first"))?;
        let url = reqwest::Url::parse(&base.base_url)
            .map_err(|_| Error::msg("Invalid provider address"))?;
        if url.query().is_some() || !url.username().is_empty() || url.password().is_some() {
            return Err(Error::msg(
                "Use a provider address without credentials or query parameters",
            ));
        }
        name = format!("{name} ({})", url.origin().ascii_serialization());
        base.base_url.clone()
    } else {
        String::new()
    };
    Ok(Grant {
        provider: owner.to_owned(),
        purpose,
        name,
        endpoint,
    })
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum DesktopAction {
    List,
    Review { id: String, purpose: Purpose },
    Allow { id: String, grant: Grant },
    Revoke { grant: Grant },
}

pub fn desktop(paths: &AppPaths, action: DesktopAction) -> Result<Vec<Grant>> {
    match action {
        DesktopAction::List => Ok(load(paths)?.grants),
        DesktopAction::Review { id, purpose } => {
            let store = load(paths)?;
            let grant = scope(&store, &id, purpose)?;
            Ok((!store.grants.contains(&grant))
                .then_some(grant)
                .into_iter()
                .collect())
        }
        DesktopAction::Allow { id, grant } => update(paths, |store| {
            if scope(store, &id, grant.purpose)? != grant {
                return Err(Error::msg("Provider changed. Review permissions again."));
            }
            if !store.grants.contains(&grant) {
                store.grants.push(grant);
            }
            Ok(store.grants.clone())
        }),
        DesktopAction::Revoke { grant } => update(paths, |store| {
            store.grants.retain(|item| item != &grant);
            Ok(store.grants.clone())
        }),
    }
}

// Read the saved decision on every dispatch, including background jobs and MCP.
// A configured key, an old setup or a previously loaded model is never consent.
pub(super) fn require(paths: &AppPaths, id: &str, purpose: Purpose) -> Result<()> {
    let store = load(paths)?;
    let grant = scope(&store, id, purpose)?;
    if !store.grants.contains(&grant) {
        return Err(Error::msg(format!(
            "Provider permission required for {}. Save the model setup in the desktop app.",
            grant.name
        )));
    }
    Ok(())
}
