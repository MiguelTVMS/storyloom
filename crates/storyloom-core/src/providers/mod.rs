//! Conversation models from API providers and the command-line tools on this computer.

pub mod api;
pub mod cli;
pub mod consent;
pub mod details;
pub mod media;
pub mod oauth;
pub mod pages;
pub mod pricing;
pub mod registry;
mod wallet;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::catalog::{ModelFormat, ModelSpec};
use crate::chats::ChatTurn;
use crate::context_limit::ModelContextLimit;
use crate::error::{Error, Result};
use crate::models::{InstalledModel, ModelStatus};
use crate::paths::AppPaths;
use crate::settings::Settings;
use crate::tool_chat::{ToolCall, ToolChat};

pub const APP_NAME: &str = "Storyloom";
const STORE_FILE: &str = "conversation-providers.json";
const API: &str = "api:";
const CLI: &str = "cli:";
pub(crate) const DEFAULT_CONTEXT: u32 = 32_768;
pub(crate) const DEFAULT_TOKENS: u32 = 1_024;

static STORE: Mutex<()> = Mutex::new(());

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0)
}

/// One way to sign in to a provider and the fields it asks for.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct AuthMethod {
    pub id: &'static str,
    /// True when the user approves in the browser.
    pub browser: bool,
    pub fields: &'static [AuthField],
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct AuthField {
    pub id: &'static str,
    pub secret: bool,
    pub optional: bool,
}

const fn field(id: &'static str) -> AuthField {
    AuthField {
        id,
        secret: false,
        optional: false,
    }
}
const fn secret(id: &'static str) -> AuthField {
    AuthField {
        id,
        secret: true,
        optional: false,
    }
}
const fn maybe(id: &'static str) -> AuthField {
    AuthField {
        id,
        secret: false,
        optional: true,
    }
}

const API_KEY: AuthMethod = AuthMethod {
    id: "api_key",
    browser: false,
    fields: &[secret("api_key")],
};
const ENVIRONMENT: AuthMethod = AuthMethod {
    id: "environment",
    browser: false,
    fields: &[],
};
const OAUTH: AuthMethod = AuthMethod {
    id: "oauth",
    browser: true,
    fields: &[],
};

#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub base_url: &'static str,
    pub env: &'static str,
    pub methods: &'static [AuthMethod],
    /// Whether the chat endpoint takes top_k.
    pub top_k: bool,
    pub tokens_field: &'static str,
}

pub const PRESETS: &[Preset] = &[
    Preset {
        id: "openai",
        name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        env: "OPENAI_API_KEY",
        methods: &[
            API_KEY,
            ENVIRONMENT,
            OAUTH,
            AuthMethod {
                id: "workload",
                browser: false,
                fields: &[
                    field("token_file"),
                    field("identity_provider_id"),
                    field("service_account_id"),
                ],
            },
            AuthMethod {
                id: "x509",
                browser: false,
                fields: &[
                    field("certificate_file"),
                    field("key_file"),
                    field("identity_provider_id"),
                    field("service_account_id"),
                ],
            },
            AuthMethod {
                id: "mtls",
                browser: false,
                fields: &[
                    secret("api_key"),
                    field("certificate_file"),
                    field("key_file"),
                ],
            },
        ],
        top_k: false,
        tokens_field: "max_completion_tokens",
    },
    Preset {
        id: "openrouter",
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        env: "OPENROUTER_API_KEY",
        methods: &[
            OAUTH,
            API_KEY,
            ENVIRONMENT,
            AuthMethod {
                id: "workload",
                browser: false,
                fields: &[field("token_file"), field("federation_policy_id")],
            },
        ],
        top_k: true,
        tokens_field: "max_tokens",
    },
    Preset {
        id: "groq",
        name: "Groq",
        base_url: "https://api.groq.com/openai/v1",
        env: "GROQ_API_KEY",
        methods: &[API_KEY, ENVIRONMENT],
        top_k: false,
        tokens_field: "max_completion_tokens",
    },
    Preset {
        id: "together",
        name: "Together",
        base_url: "https://api.together.ai/v1",
        env: "TOGETHER_API_KEY",
        methods: &[API_KEY, ENVIRONMENT],
        top_k: true,
        tokens_field: "max_tokens",
    },
    Preset {
        id: "venice",
        name: "Venice",
        base_url: "https://api.venice.ai/api/v1",
        env: "VENICE_API_KEY",
        methods: &[
            API_KEY,
            ENVIRONMENT,
            AuthMethod {
                id: "x402_base",
                browser: false,
                fields: &[secret("wallet_key")],
            },
            AuthMethod {
                id: "x402_solana",
                browser: false,
                fields: &[secret("wallet_key")],
            },
            AuthMethod {
                id: "staked_wallet",
                browser: false,
                fields: &[secret("wallet_key")],
            },
        ],
        top_k: true,
        tokens_field: "max_completion_tokens",
    },
    Preset {
        id: "nanogpt",
        name: "NanoGPT",
        base_url: "https://api.nano-gpt.com/api/v1",
        env: "NANOGPT_API_KEY",
        methods: &[
            OAUTH,
            AuthMethod {
                id: "device",
                browser: true,
                fields: &[],
            },
            API_KEY,
            ENVIRONMENT,
        ],
        top_k: true,
        tokens_field: "max_tokens",
    },
    Preset {
        id: "huggingface",
        name: "Hugging Face",
        base_url: "https://router.huggingface.co/v1",
        env: "HF_TOKEN",
        methods: &[
            API_KEY,
            ENVIRONMENT,
            AuthMethod {
                id: "hf_cli",
                browser: false,
                fields: &[],
            },
            AuthMethod {
                id: "oauth",
                browser: true,
                fields: &[field("client_id")],
            },
            AuthMethod {
                id: "device",
                browser: true,
                fields: &[field("client_id")],
            },
            AuthMethod {
                id: "token_exchange",
                browser: false,
                fields: &[
                    field("client_id"),
                    secret("client_secret"),
                    field("member_email"),
                ],
            },
        ],
        top_k: true,
        tokens_field: "max_tokens",
    },
    Preset {
        id: "custom",
        name: "Custom",
        base_url: "",
        env: "",
        methods: &[
            API_KEY,
            AuthMethod {
                id: "environment",
                browser: false,
                fields: &[field("variable")],
            },
            AuthMethod {
                id: "header",
                browser: false,
                fields: &[field("header_name"), secret("api_key")],
            },
            AuthMethod {
                id: "oauth",
                browser: true,
                fields: &[
                    field("authorize_url"),
                    field("token_url"),
                    field("client_id"),
                    maybe("scope"),
                ],
            },
            AuthMethod {
                id: "client_credentials",
                browser: false,
                fields: &[
                    field("token_url"),
                    field("client_id"),
                    secret("client_secret"),
                    maybe("scope"),
                ],
            },
            AuthMethod {
                id: "certificate",
                browser: false,
                fields: &[field("certificate_file"), field("key_file")],
            },
            AuthMethod {
                id: "none",
                browser: false,
                fields: &[],
            },
        ],
        top_k: true,
        tokens_field: "max_tokens",
    },
];

pub fn preset(id: &str) -> Result<&'static Preset> {
    PRESETS
        .iter()
        .find(|preset| preset.id == id)
        .ok_or_else(|| Error::msg(format!("unknown API provider: {id}")))
}

impl Preset {
    pub fn method(&self, id: &str) -> Result<&'static AuthMethod> {
        self.methods
            .iter()
            .find(|method| method.id == id)
            .ok_or_else(|| Error::msg(format!("{} does not support the {id} sign-in", self.name)))
    }

    fn variable(&self, connection: &Connection) -> String {
        if self.env.is_empty() {
            connection.get("variable").to_string()
        } else {
            self.env.to_string()
        }
    }
}

/// A saved sign-in. Its values never leave this module.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Connection {
    pub method: String,
    pub base_url: String,
    pub values: BTreeMap<String, String>,
    pub access_token: String,
    pub refresh_token: String,
    pub client_id: String,
    pub expires_at: u64,
    pub account: String,
}

impl Connection {
    pub fn get(&self, key: &str) -> &str {
        self.values.get(key).map(String::as_str).unwrap_or("")
    }

    fn ready(&self) -> bool {
        match self.method.as_str() {
            "" => false,
            "oauth" | "device" => !self.access_token.is_empty() || !self.refresh_token.is_empty(),
            _ => true,
        }
    }
}

/// A conversation model offered by a provider or a command-line tool.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChoiceModel {
    pub id: String,
    pub model: String,
    pub name: String,
    pub vision: bool,
    pub context: Option<u32>,
    /// The model type of an image, audio, embedding, or guard model. Empty for chat models.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// What OpenRouter charges for the model.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub price: Option<pricing::Price>,
    /// What the provider's model list says about the model.
    #[serde(skip_serializing_if = "details::Details::is_empty")]
    pub details: details::Details,
}

impl ChoiceModel {
    pub(crate) fn new(prefix: &str, owner: &str, model: &str, name: &str) -> Self {
        Self {
            id: format!("{prefix}{owner}:{model}"),
            model: model.to_string(),
            name: if name.trim().is_empty() { model } else { name }.to_string(),
            vision: false,
            context: None,
            kind: String::new(),
            price: None,
            details: details::Details::default(),
        }
    }

    fn owner_name(&self) -> &'static str {
        match split_id(&self.id) {
            Ok((Kind::Api, owner, _)) => preset(owner).map(|preset| preset.name).unwrap_or("API"),
            Ok((Kind::Cli, owner, _)) => cli::tool(owner).map(|tool| tool.name).unwrap_or("CLI"),
            Err(_) => "API",
        }
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Store {
    pub host_id: String,
    pub grants: Vec<consent::Grant>,
    pub connections: BTreeMap<String, Connection>,
    pub models: Vec<ChoiceModel>,
    pub registered: BTreeMap<String, registry::Registration>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub network_removed: bool,
}

fn store_path(paths: &AppPaths) -> PathBuf {
    paths.home.join(STORE_FILE)
}

pub(crate) fn load(paths: &AppPaths) -> Result<Store> {
    let mut store = match std::fs::read(store_path(paths)) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| Error::msg("the saved conversation providers cannot be read"))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Store::default(),
        Err(error) => return Err(error.into()),
    };
    registry::adopt_local(paths, &mut store);
    registry::adopt_network(paths, &mut store);
    Ok(store)
}

/// Saves an adopted Local provider so it stays registered after its files are removed.
fn keep_local(paths: &AppPaths) -> Result<()> {
    let saved = std::fs::read(store_path(paths))
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Store>(&bytes).ok())
        .unwrap_or_default();
    let local = !saved.registered.contains_key(registry::LOCAL) && registry::has_local_setup(paths);
    let network = !saved.network_removed
        && !saved.registered.contains_key(registry::NETWORK)
        && crate::network::in_use(paths);
    if local || network {
        update(paths, |_| Ok(()))?;
    }
    Ok(())
}

pub(crate) fn update<T>(
    paths: &AppPaths,
    change: impl FnOnce(&mut Store) -> Result<T>,
) -> Result<T> {
    let _guard = lock(&STORE);
    let mut store = load(paths)?;
    let out = change(&mut store)?;
    std::fs::create_dir_all(&paths.home)?;
    let partial = paths.home.join(format!("{STORE_FILE}.partial"));
    let _ = std::fs::remove_file(&partial);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&partial)?;
    file.write_all(&serde_json::to_vec_pretty(&store)?)?;
    drop(file);
    std::fs::rename(partial, store_path(paths))?;
    Ok(out)
}

pub(crate) fn save_connection(
    paths: &AppPaths,
    provider: &str,
    connection: Connection,
) -> Result<()> {
    update(paths, |store| {
        registry::remember(store, provider);
        if provider == "custom"
            && store
                .connections
                .get(provider)
                .is_some_and(|old| old.base_url != connection.base_url)
        {
            store.grants.retain(|grant| grant.provider != provider);
        }
        store.connections.insert(provider.to_string(), connection);
        Ok(())
    })
}

pub(crate) fn connection(paths: &AppPaths, provider: &str) -> Result<Connection> {
    let preset = preset(provider)?;
    load(paths)?
        .connections
        .remove(provider)
        .filter(Connection::ready)
        .ok_or_else(|| Error::msg(format!("sign in to {} first", preset.name)))
}

pub(crate) fn environment(paths: &AppPaths, name: &str) -> Option<String> {
    #[cfg(test)]
    let value = testing::sandboxes(paths).env.get(name).cloned();
    #[cfg(not(test))]
    let value = {
        let _ = paths;
        std::env::var(name).ok()
    };
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

pub(crate) fn saved_env(paths: &AppPaths, name: &str) -> Option<String> {
    environment(paths, name).or_else(|| {
        (name == "HF_TOKEN")
            .then(|| environment(paths, "HUGGING_FACE_HUB_TOKEN"))
            .flatten()
    })
}

/// The token saved by `hf auth login`.
pub(crate) fn cli_token(paths: &AppPaths) -> Result<String> {
    let file = environment(paths, "HF_TOKEN_PATH")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            environment(paths, "HF_HOME")
                .map(PathBuf::from)
                .or_else(|| {
                    environment(paths, "XDG_CACHE_HOME")
                        .map(|dir| PathBuf::from(dir).join("huggingface"))
                })
                .unwrap_or_else(|| {
                    let home = if cfg!(test) {
                        paths.home.clone()
                    } else {
                        dirs::home_dir().unwrap_or_default()
                    };
                    home.join(".cache").join("huggingface")
                })
                .join("token")
        });
    std::fs::read_to_string(file)
        .ok()
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
        .ok_or_else(|| Error::msg("run hf auth login first"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Api,
    Cli,
}

pub fn is_external(id: &str) -> bool {
    id.starts_with(API) || id.starts_with(CLI)
}

pub fn split_id(id: &str) -> Result<(Kind, &str, &str)> {
    let (kind, rest) = if let Some(rest) = id.strip_prefix(API) {
        (Kind::Api, rest)
    } else if let Some(rest) = id.strip_prefix(CLI) {
        (Kind::Cli, rest)
    } else {
        return Err(Error::msg("not a provider or command-line model"));
    };
    rest.split_once(':')
        .filter(|(owner, model)| !owner.is_empty() && !model.trim().is_empty())
        .map(|(owner, model)| (kind, owner, model))
        .ok_or_else(|| Error::msg("that model id is incomplete"))
}

pub fn saved_model(paths: &AppPaths, id: &str) -> Result<ChoiceModel> {
    load(paths)?
        .models
        .into_iter()
        .find(|model| model.id == id)
        .ok_or_else(|| Error::msg("choose that model in Conversation setup first"))
}

fn installed(model: &ChoiceModel) -> InstalledModel {
    InstalledModel {
        id: model.id.clone(),
        name: format!("{} ({})", model.name, model.owner_name()),
        format: match model.kind.as_str() {
            "image_generation" => ModelFormat::Image,
            "audio" => ModelFormat::Audio,
            "embedding" => ModelFormat::Embedding,
            "guard" => ModelFormat::Gguf,
            _ if model.vision => ModelFormat::Vision,
            _ => ModelFormat::Gguf,
        },
        path: PathBuf::from(model.owner_name()),
        size_bytes: 0,
    }
}

pub fn models(paths: &AppPaths) -> Vec<InstalledModel> {
    load(paths)
        .map(|store| store.models.iter().map(installed).collect())
        .unwrap_or_default()
}

pub fn model(paths: &AppPaths, id: &str) -> Result<InstalledModel> {
    saved_model(paths, id).map(|model| installed(&model))
}

pub fn statuses(paths: &AppPaths) -> Vec<ModelStatus> {
    load(paths)
        .map(|store| store.models)
        .unwrap_or_default()
        .iter()
        .map(|saved| {
            let model = installed(saved);
            ModelStatus {
                sees_images: Some(model.format == ModelFormat::Vision),
                provider_type: (saved.kind == "guard").then(|| saved.kind.clone()),
                spec: ModelSpec {
                    filename: model.path.to_string_lossy().into(),
                    id: model.id,
                    name: model.name,
                    format: model.format,
                    url: String::new(),
                    files: Vec::new(),
                    size_bytes: 0,
                    smoke: false,
                },
                installed: true,
                missing: false,
                path: None,
                supported: true,
            }
        })
        .collect()
}

/// Remembers a model chosen in Conversation setup.
fn choose(paths: &AppPaths, id: &str, draft: ChoiceModel) -> Result<ChoiceModel> {
    let (kind, owner, model_name) = split_id(id)?;
    match kind {
        Kind::Api => {
            connection(paths, owner)?;
        }
        Kind::Cli => {
            cli::tool(owner)?;
        }
    }
    let model_kind = match draft.kind.as_str() {
        "" | "conversation" | "image_recognition" => String::new(),
        other if registry::supported_by(paths, owner)?.contains(&other) => other.to_string(),
        other => return Err(Error::msg(format!("this provider cannot serve {other}"))),
    };
    if model_kind == "guard" && !media::readable_guard(model_name) {
        return Err(Error::msg(format!("{id} cannot be used as a guard model")));
    }
    let chosen = ChoiceModel {
        id: id.to_string(),
        model: model_name.to_string(),
        name: if draft.name.trim().is_empty() {
            model_name.to_string()
        } else {
            draft.name.trim().to_string()
        },
        vision: draft.vision && model_kind.is_empty(),
        context: draft.context.filter(|value| *value > 0),
        kind: model_kind,
        price: None,
        details: details::Details::default(),
    };
    update(paths, |store| {
        registry::remember(store, owner);
        store.models.retain(|item| item.id != chosen.id);
        store.models.push(chosen.clone());
        Ok(chosen)
    })
}

pub fn context_limit(paths: &AppPaths, id: &str) -> Result<ModelContextLimit> {
    let model = saved_model(paths, id)?;
    Ok(ModelContextLimit {
        model_id: id.to_string(),
        context_limit: model.context,
        recommended_context: Some(
            model
                .context
                .unwrap_or(DEFAULT_CONTEXT)
                .min(DEFAULT_CONTEXT),
        ),
    })
}

pub(crate) fn adapt(paths: &AppPaths, mut settings: Settings, id: &str) -> Settings {
    let limit = context_limit(paths, id).ok();
    if settings.context_length == 0 || (settings.adapt && settings.context_length == 2048) {
        settings.context_length = limit
            .as_ref()
            .and_then(|limit| limit.recommended_context)
            .unwrap_or(DEFAULT_CONTEXT);
    }
    if let Some(max) = limit.and_then(|limit| limit.context_limit) {
        settings.context_length = settings.context_length.min(max);
    }
    if settings.max_tokens == 0 || (settings.adapt && settings.max_tokens == 64) {
        settings.max_tokens = DEFAULT_TOKENS;
    }
    settings
}

/// The sampling controls a model takes.
fn sampling(
    kind: Kind,
    preset: Option<&Preset>,
    connection: Option<&Connection>,
) -> Vec<&'static str> {
    let Some(preset) = preset.filter(|_| kind == Kind::Api) else {
        return Vec::new();
    };
    if preset.id == "openai" && connection.is_some_and(|item| item.method == "oauth") {
        return Vec::new();
    }
    let mut out = vec!["temperature", "top_p"];
    if preset.top_k {
        out.push("top_k");
    }
    out.push("max_tokens");
    out
}

pub fn details(paths: &AppPaths) -> Result<Vec<Value>> {
    let store = load(paths)?;
    Ok(store
        .models
        .iter()
        .filter_map(|model| {
            let (kind, owner, _) = split_id(&model.id).ok()?;
            let owner_preset = if kind == Kind::Api { preset(owner).ok() } else { None };
            Some(json!({
                "id": model.id,
                "source": if kind == Kind::Api { "api" } else { "cli" },
                "provider": owner,
                "model": model.model,
                "name": model.name,
                "vision": model.vision,
                "context": model.context,
                "kind": model.kind,
                "sampling": sampling(kind, owner_preset, store.connections.get(owner)),
                "connected": kind == Kind::Cli || store.connections.get(owner).is_some_and(Connection::ready),
            }))
        })
        .collect())
}

/// What the page and the local MCP may see about the providers.
pub fn status(paths: &AppPaths) -> Result<Value> {
    let store = load(paths)?;
    keep_local(paths)?;
    let providers: Vec<Value> = PRESETS
        .iter()
        .map(|preset| {
            let saved = store.connections.get(preset.id);
            let ready = saved.is_some_and(Connection::ready);
            let mut shown = BTreeMap::new();
            if let Some(saved) = saved {
                for key in PUBLIC_FIELDS {
                    if let Some(value) = saved.values.get(*key) {
                        shown.insert(*key, value.clone());
                    }
                }
            }
            json!({
                "id": preset.id,
                "name": preset.name,
                "base_url": if preset.id == "custom" {
                    saved.map(|item| item.base_url.clone()).unwrap_or_default()
                } else {
                    preset.base_url.to_string()
                },
                "environment": preset.env,
                "environment_set": !preset.env.is_empty() && saved_env(paths, preset.env).is_some(),
                "methods": preset.methods,
                "connected": ready,
                "method": saved.map(|item| item.method.clone()).unwrap_or_default(),
                "account": saved.map(|item| item.account.clone()).unwrap_or_default(),
                "fields": shown,
                "sampling": sampling(Kind::Api, Some(preset), saved),
            })
        })
        .collect();
    Ok(json!({
        "providers": providers,
        "registered": registry::list(&store),
        "available": registry::available(&store),
        "models": details(paths)?,
        "login": oauth::pending(paths),
        "local_runners": crate::app::local_runners_state(paths),
    }))
}

/// Saved values that are safe to show again.
const PUBLIC_FIELDS: &[&str] = &[
    "variable",
    "header_name",
    "token_file",
    "certificate_file",
    "key_file",
    "identity_provider_id",
    "service_account_id",
    "federation_policy_id",
    "authorize_url",
    "token_url",
    "client_id",
    "scope",
    "member_email",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ProviderAction {
    Status,
    Connect {
        provider: String,
        method: String,
        #[serde(default)]
        base_url: String,
        #[serde(default)]
        fields: BTreeMap<String, String>,
    },
    Disconnect {
        provider: String,
    },
    CancelLogin,
    Models {
        provider: String,
        #[serde(default, rename = "type")]
        kind: String,
    },
    Clis,
    CliLogin {
        tool: String,
    },
    CliModels {
        tool: String,
    },
    Register {
        provider: String,
    },
    Configure {
        provider: String,
        #[serde(flatten)]
        changes: registry::Changes,
    },
    Remove {
        provider: String,
    },
    Choose {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        vision: bool,
        #[serde(default)]
        context: Option<u32>,
        #[serde(default, rename = "type")]
        kind: String,
    },
}

/// Runs one conversation setup action for the page or the local MCP.
pub fn act(paths: &AppPaths, action: ProviderAction) -> Result<Value> {
    match action {
        ProviderAction::Status => status(paths),
        ProviderAction::Connect {
            provider,
            method,
            base_url,
            fields,
        } => {
            connect(paths, &provider, &method, &base_url, fields)?;
            status(paths)
        }
        ProviderAction::Disconnect { provider } => {
            let confirmed = disconnect(paths, &provider)?;
            let mut view = status(paths)?;
            view["revoked"] = json!(confirmed);
            Ok(view)
        }
        ProviderAction::CancelLogin => {
            oauth::cancel(paths);
            status(paths)
        }
        ProviderAction::Models { provider, kind } => Ok(serde_json::to_value(media::list_models(
            paths, &provider, &kind,
        )?)?),
        ProviderAction::Clis => Ok(serde_json::to_value(cli::detect(paths))?),
        ProviderAction::CliLogin { tool } => {
            cli::login(paths, &tool)?;
            Ok(json!({ "tool": tool, "started": true }))
        }
        ProviderAction::CliModels { tool } => {
            Ok(serde_json::to_value(cli::list_models(paths, &tool)?)?)
        }
        ProviderAction::Register { provider } => {
            registry::register(paths, &provider)?;
            status(paths)
        }
        ProviderAction::Configure { provider, changes } => {
            registry::configure(paths, &provider, changes)?;
            status(paths)
        }
        ProviderAction::Remove { provider } => {
            let confirmed = registry::remove(paths, &provider)?;
            let mut view = status(paths)?;
            view["revoked"] = json!(confirmed);
            Ok(view)
        }
        ProviderAction::Choose {
            id,
            name,
            vision,
            context,
            kind,
        } => {
            choose(
                paths,
                &id,
                ChoiceModel {
                    name,
                    vision,
                    context,
                    kind,
                    ..ChoiceModel::default()
                },
            )?;
            status(paths)
        }
    }
}

fn checked_url(value: &str) -> Result<String> {
    let value = value.trim().trim_end_matches('/');
    let url =
        reqwest::Url::parse(value).map_err(|_| Error::msg("enter a full http or https address"))?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return Err(Error::msg("enter a full http or https address"));
    }
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(Error::msg(
            "leave credentials and query values out of the address",
        ));
    }
    Ok(value.to_string())
}

fn connect(
    paths: &AppPaths,
    provider: &str,
    method: &str,
    base_url: &str,
    mut fields: BTreeMap<String, String>,
) -> Result<()> {
    let preset = preset(provider)?;
    let spec = preset.method(method)?;
    let mut next = Connection {
        method: method.to_string(),
        ..Connection::default()
    };
    if preset.id == "custom" {
        next.base_url = checked_url(base_url)?;
    }
    for item in spec.fields {
        let value = fields
            .remove(item.id)
            .unwrap_or_default()
            .trim()
            .to_string();
        if value.is_empty() {
            if item.optional {
                continue;
            }
            return Err(Error::msg(format!(
                "{} is missing",
                item.id.replace('_', " ")
            )));
        }
        let value = if item.id.ends_with("_url") {
            checked_url(&value)?
        } else {
            value
        };
        next.values.insert(item.id.to_string(), value);
    }
    if spec.id == "environment" {
        let name = preset.variable(&next);
        if saved_env(paths, &name).is_none() {
            return Err(Error::msg(format!(
                "the {name} environment variable is not set"
            )));
        }
    }
    if spec.id == "header"
        && reqwest::header::HeaderName::from_bytes(next.get("header_name").as_bytes()).is_err()
    {
        return Err(Error::msg("that header name is not valid"));
    }
    if spec.id == "hf_cli" {
        cli_token(paths)?;
    }
    oauth::cancel(paths);
    if spec.browser {
        return oauth::start(paths, preset, next);
    }
    match spec.id {
        "workload" | "client_credentials" | "token_exchange" => {
            oauth::renew(paths, preset, &mut next)?
        }
        "x509" => oauth::renew(paths, preset, &mut next)?,
        "certificate" | "mtls" => {
            identity(&next)?;
        }
        "x402_base" | "x402_solana" => {
            next.account = wallet::Wallet::read(spec.id, next.get("wallet_key"))?.address();
        }
        "staked_wallet" => wallet::mint_venice_key(paths, &mut next)?,
        _ => {}
    }
    let previous = load(paths)?.connections.remove(provider);
    if let Some(previous) = previous {
        let _ = oauth::revoke(paths, preset, &previous);
    }
    save_connection(paths, provider, next)
}

/// Removes a sign-in. False means the provider did not confirm ending the session.
fn disconnect(paths: &AppPaths, provider: &str) -> Result<bool> {
    let preset = preset(provider)?;
    oauth::cancel(paths);
    let previous = update(paths, |store| {
        store.grants.retain(|grant| grant.provider != provider);
        let previous = store.connections.remove(provider);
        if previous.as_ref().is_some_and(Connection::ready) {
            registry::remember(store, provider);
        }
        if let Some(old) = previous
            .as_ref()
            .filter(|old| preset.id == "openai" && old.method == "oauth")
        {
            // Keep the registered ChatGPT client so the next sign-in reuses it.
            store.connections.insert(
                provider.to_string(),
                Connection {
                    method: "oauth".into(),
                    client_id: old.client_id.clone(),
                    account: old.account.clone(),
                    ..Connection::default()
                },
            );
        }
        Ok(previous)
    })?;
    Ok(previous.map_or(true, |old| oauth::revoke(paths, preset, &old).is_ok()))
}

/// Accepts an address only under test after pointing it at the test server.
pub(crate) fn endpoint(paths: &AppPaths, url: &str) -> Result<String> {
    #[cfg(test)]
    {
        testing::rewrite(paths, url)
    }
    #[cfg(not(test))]
    {
        let _ = paths;
        Ok(url.to_string())
    }
}

pub(crate) fn http_error(error: reqwest::Error) -> Error {
    Error::Http(error.without_url().to_string())
}

pub(crate) fn identity(connection: &Connection) -> Result<Option<reqwest::Identity>> {
    let certificate = connection.get("certificate_file");
    if certificate.is_empty() {
        return Ok(None);
    }
    let mut pem =
        std::fs::read(certificate).map_err(|_| Error::msg("cannot read the certificate file"))?;
    pem.push(b'\n');
    pem.extend(
        std::fs::read(connection.get("key_file"))
            .map_err(|_| Error::msg("cannot read the key file"))?,
    );
    reqwest::Identity::from_pem(&pem)
        .map(Some)
        .map_err(|_| Error::msg("the certificate or key file is not a PEM file"))
}

pub(crate) fn client(
    identity: Option<reqwest::Identity>,
    timeout: Option<u64>,
) -> Result<reqwest::blocking::Client> {
    let mut builder = reqwest::blocking::Client::builder()
        .user_agent("Storyloom")
        .connect_timeout(Duration::from_secs(20))
        .timeout(timeout.map(Duration::from_secs))
        .redirect(reqwest::redirect::Policy::none());
    if let Some(identity) = identity {
        builder = builder.identity(identity);
    }
    builder.build().map_err(http_error)
}

pub(crate) fn quick() -> Result<reqwest::blocking::Client> {
    client(None, Some(30))
}

pub(crate) fn open_browser(paths: &AppPaths, url: &str) -> Result<()> {
    #[cfg(test)]
    {
        testing::opened(paths, url);
        Ok(())
    }
    #[cfg(not(test))]
    {
        let _ = paths;
        let mut command = if cfg!(target_os = "macos") {
            let mut command = std::process::Command::new("open");
            command.arg(url);
            command
        } else if cfg!(windows) {
            let mut command = std::process::Command::new("rundll32");
            command.args(["url.dll,FileProtocolHandler", url]);
            command
        } else {
            let mut command = std::process::Command::new("xdg-open");
            command.arg(url);
            command
        };
        let mut child = command
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|_| Error::msg("could not open the browser"))?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

pub(crate) fn post_json(
    client: &reqwest::blocking::Client,
    url: &str,
    body: &Value,
) -> reqwest::blocking::RequestBuilder {
    client
        .post(url)
        .header("Content-Type", "application/json")
        .body(body.to_string())
}

/// Reads an error message from a provider body without echoing secrets.
pub(crate) fn failure(status: u16, body: &str, secrets: &[&str]) -> Error {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let detail = [
        "/error/message",
        "/error_description",
        "/error",
        "/message",
        "/detail",
    ]
    .iter()
    .find_map(|path| parsed.pointer(path).and_then(Value::as_str))
    .unwrap_or("");
    let mut detail: String = detail.chars().take(300).collect();
    for value in secrets.iter().filter(|value| value.len() > 3) {
        detail = detail.replace(*value, "***");
    }
    let hint = match status {
        401 | 403 => "sign in again if the credentials changed",
        402 => "add credit to the account",
        429 => "wait a moment and try again",
        _ => "the provider refused the request",
    };
    Error::msg(format!(
        "HTTP {status}: {}",
        if detail.is_empty() { hint } else { &detail }
    ))
}

pub(crate) fn read_json(
    request: reqwest::blocking::RequestBuilder,
    secrets: &[&str],
) -> Result<Value> {
    let response = request.send().map_err(http_error)?;
    let status = response.status().as_u16();
    let body = response.text().map_err(http_error)?;
    if !(200..300).contains(&status) {
        return Err(failure(status, &body, secrets));
    }
    if body.trim().is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_str(&body)
        .map_err(|_| Error::msg("the provider sent an answer that is not JSON"))
}

pub(crate) struct Image {
    pub path: PathBuf,
    pub mime: &'static str,
    pub data: String,
}

impl Image {
    fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path)?;
        let mime = match bytes.as_slice() {
            [0x89, b'P', b'N', b'G', ..] => "image/png",
            [0xff, 0xd8, ..] => "image/jpeg",
            [b'G', b'I', b'F', ..] => "image/gif",
            [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
            _ => return Err(Error::msg("send a PNG, JPEG, GIF, or WebP image")),
        };
        Ok(Self {
            path: path.to_path_buf(),
            mime,
            data: STANDARD.encode(bytes),
        })
    }

    pub fn data_url(&self) -> String {
        format!("data:{};base64,{}", self.mime, self.data)
    }
}

/// One reply to ask for.
pub(crate) struct Job<'a> {
    pub model: &'a str,
    pub turns: Vec<ChatTurn>,
    pub settings: &'a Settings,
    pub image: Option<Image>,
    pub tools: Option<&'a ToolChat>,
    pub cancel: &'a dyn Fn() -> bool,
}

#[derive(Debug, Default)]
pub struct Reply {
    pub text: String,
    pub calls: Option<Vec<ToolCall>>,
    pub stopped: bool,
}

impl<'a> Job<'a> {
    pub fn system(&self) -> String {
        self.turns
            .iter()
            .filter(|turn| turn.role == "system")
            .map(|turn| turn.content.as_str())
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    pub fn chat(&self) -> impl Iterator<Item = &ChatTurn> {
        self.turns.iter().filter(|turn| turn.role != "system")
    }

    /// The conversation as one prompt for tools that take a single message.
    pub fn transcript(&self) -> String {
        let turns: Vec<&ChatTurn> = self.chat().collect();
        if let [only] = turns.as_slice() {
            return only.content.clone();
        }
        let mut text =
            String::from("Continue this conversation with only the next assistant reply.\n\n");
        for turn in turns {
            text.push_str(&format!("[{}]\n{}\n\n", turn.role, turn.content));
        }
        text.push_str("[assistant]\n");
        text
    }
}

/// Asks an API provider or command-line tool for a reply.
pub fn generate(
    paths: &AppPaths,
    purpose: consent::Purpose,
    id: &str,
    prompt: &str,
    turns: &[ChatTurn],
    settings: &Settings,
    image: Option<&Path>,
    tools: Option<&ToolChat>,
    cancel: &dyn Fn() -> bool,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let chosen = saved_model(paths, id)?;
    use consent::Purpose;
    if !matches!(
        (purpose, image.is_some(), chosen.kind.as_str()),
        (Purpose::Guard, false, "guard")
            | (Purpose::Conversation, false, "")
            | (Purpose::ImageRecognition, true, "")
    ) {
        return Err(Error::msg(
            "Provider model does not match the requested purpose",
        ));
    }
    consent::require(paths, id, purpose)?;
    let (kind, owner, model) = split_id(id)?;
    if image.is_some() && !chosen.vision {
        return Err(Error::msg(
            "attach an image only when the selected model can see images",
        ));
    }
    let turns = if turns.is_empty() {
        vec![ChatTurn {
            role: "user".into(),
            content: prompt.to_string(),
        }]
    } else {
        turns.to_vec()
    };
    let job = Job {
        model,
        turns,
        settings,
        image: image.map(Image::read).transpose()?,
        tools,
        cancel,
    };
    let log = crate::logging::Operation::start(
        paths,
        "provider",
        "generate",
        Some((id, &job.turns, tools)),
    );
    let result = (|| match kind {
        Kind::Api => api::generate(paths, preset(owner)?, &job, on_chunk),
        Kind::Cli => cli::generate(paths, cli::tool(owner)?, &job, on_chunk),
    })();
    log.finish(
        &result
            .as_ref()
            .map(|reply| (&reply.text, &reply.calls, reply.stopped)),
    );
    let reply = result?;
    if !reply.stopped
        && reply.text.trim().is_empty()
        && reply.calls.as_ref().is_none_or(Vec::is_empty)
    {
        return Err(Error::msg("the model returned an empty reply"));
    }
    Ok(reply)
}

/// Moves output from a blocking reader so a stop is noticed while waiting.
pub(crate) struct Lines<T> {
    receiver: mpsc::Receiver<T>,
}

pub(crate) enum Next<T> {
    Item(T),
    End,
    Stopped,
}

impl<T> Lines<T> {
    pub fn new(receiver: mpsc::Receiver<T>) -> Self {
        Self { receiver }
    }

    pub fn next(&self, cancel: &dyn Fn() -> bool) -> Next<T> {
        loop {
            if cancel() {
                return Next::Stopped;
            }
            match self.receiver.recv_timeout(Duration::from_millis(50)) {
                Ok(item) => return Next::Item(item),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Next::End,
            }
        }
    }
}

pub(crate) fn query(url: &str, pairs: &[(&str, &str)]) -> Result<String> {
    let mut parsed = reqwest::Url::parse(url).map_err(|_| Error::msg("invalid sign-in address"))?;
    parsed.query_pairs_mut().extend_pairs(pairs.iter().copied());
    Ok(parsed.to_string())
}

pub(crate) fn text<'a>(value: &'a Value, path: &str) -> &'a str {
    value.pointer(path).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn count(value: &Value, path: &str) -> Option<u32> {
    value
        .pointer(path)
        .and_then(Value::as_u64)
        .filter(|value| *value > 0)
        .map(|value| u32::try_from(value).unwrap_or(u32::MAX))
}

pub(crate) fn has(value: &Value, path: &str, wanted: &str) -> Option<bool> {
    value
        .pointer(path)
        .and_then(Value::as_array)
        .map(|items| items.iter().any(|item| item.as_str() == Some(wanted)))
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;
    use std::collections::HashMap;
    use std::sync::OnceLock;

    #[derive(Clone, Default)]
    pub struct Sandbox {
        pub server: String,
        pub env: HashMap<String, String>,
        pub cli_dir: Option<PathBuf>,
        pub opened: Vec<String>,
    }

    fn all() -> &'static Mutex<HashMap<PathBuf, Sandbox>> {
        static ALL: OnceLock<Mutex<HashMap<PathBuf, Sandbox>>> = OnceLock::new();
        ALL.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub fn sandboxes(paths: &AppPaths) -> Sandbox {
        lock(all()).get(&paths.home).cloned().unwrap_or_default()
    }

    pub fn edit(paths: &AppPaths, change: impl FnOnce(&mut Sandbox)) {
        change(lock(all()).entry(paths.home.clone()).or_default());
    }

    pub fn rewrite(paths: &AppPaths, url: &str) -> Result<String> {
        let server = sandboxes(paths).server;
        let parsed = reqwest::Url::parse(url).map_err(|_| Error::msg("bad test address"))?;
        if parsed.host_str() == Some("127.0.0.1") {
            return Ok(url.to_string());
        }
        if server.is_empty() {
            return Err(Error::msg("no network in tests"));
        }
        let rest = url.splitn(4, '/').nth(3).unwrap_or("");
        Ok(format!(
            "{server}/{}/{rest}",
            parsed.host_str().unwrap_or("")
        ))
    }

    pub fn opened(paths: &AppPaths, url: &str) {
        edit(paths, |sandbox| sandbox.opened.push(url.to_string()));
    }
}
