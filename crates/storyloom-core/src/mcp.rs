use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::app::Runtime;
use crate::catalog::ModelFormat;
use crate::download;
use crate::error::{Error, Result};
use crate::helper;
use crate::helper_memory;
use crate::hub::SearchRequest;
use crate::i18n::{self, Locale};
use crate::links;
use crate::mcp_access::McpAccessAction;
use crate::memory::MemoryDraft;
use crate::model_import;
use crate::model_options;
use crate::models::{model_present, InstalledModel};
use crate::network::{self, NetworkAction};
use crate::paths::AppPaths;
use crate::profiles::ProfileDraft;
use crate::providers::{self, ProviderAction};
use crate::settings::Settings;
use crate::setups::ModelSetupDraft;
use crate::web_search;

/// Tool name, argument hint, and whether the user must confirm first.
const TOOLS: &[(&str, &str, bool)] = &[
    ("status", "", false),
    ("list_help", "language", false),
    ("read_help", "topic", false),
    ("find_link", "query?, kind?, id?", false),
    ("remember", "subject, text", false),
    ("list_profiles", "", false),
    (
        "save_profile",
        "id?, kind, name, description, tone, story, model_setup_id",
        false,
    ),
    ("copy_profile", "id", false),
    ("link_profile_setup", "profile_id, setup_id", false),
    ("set_profile_avatar", "profile_id, path", false),
    ("set_profile_avatar_from_gallery", "profile_id, gallery_id", false),
    ("set_profile_bank", "profile_id, bank_id", false),
    ("list_chats", "", false),
    ("start_chat", "user_id, ai_id", false),
    ("rename_chat", "id, name", false),
    (
        "save_chat_conversation",
        "id, conversation_style, scene_descriptions, media_frequency",
        false,
    ),
    ("resolved_conversation", "id", false),
    ("search_history", "chat_id, query", false),
    ("list_setups", "", false),
    (
        "save_setup",
        "id?, name, model_id, temperature, context_length, image_parts?, ...",
        false,
    ),
    ("copy_setup", "id", false),
    ("get_conversation_sources", "", false),
    (
        "search_conversation_models",
        "source (local, network, api, cli), provider? (an API provider or CLI tool), query?",
        false,
    ),
    (
        "connect_provider",
        "provider, method, api_key?, base_url?, fields? (other values the method asks for)",
        false,
    ),
    ("cancel_provider_login", "", false),
    ("disconnect_provider", "provider", true),
    ("list_providers", "type? (conversation, image_recognition, image_generation, audio, embedding, guard)", false),
    ("add_provider", "provider (local, network, an API provider, or claude, codex, grok)", false),
    (
        "configure_provider",
        "provider, enabled?, label?, off_types? (model types to turn off), venice_prompt?",
        false,
    ),
    ("remove_provider", "provider", true),
    (
        "search_type_models",
        "type (conversation, image_recognition, image_generation, audio, embedding, guard), query?, provider?, format?, sort?, filters?",
        false,
    ),
    (
        "use_provider_model",
        "type (conversation, image_recognition, image_generation, audio, embedding, guard), model_id (from search_type_models), name?, vision?, context?",
        false,
    ),
    ("list_cli_tools", "", false),
    ("login_cli_tool", "tool (claude, codex, grok)", false),
    (
        "use_conversation_model",
        "model_id (from search_conversation_models), name?, vision?, context?",
        false,
    ),
    ("model_context_limit", "model_id", false),
    ("list_models", "", false),
    ("list_catalog", "", false),
    ("list_model_options", "type? (conversation, image_recognition, image_generation, audio, embedding, guard), language? (en-US, pt-BR)", false),
    ("install_model_option", "type (conversation, image_recognition, image_generation, audio, embedding, guard), tier (comfortable, balanced, most for conversation; recommended, small, extra_small for the other types), language? (en-US, pt-BR)", true),
    ("list_runners", "", false),
    ("model_parts", "model_id?", false),
    (
        "select_model",
        "type (conversation, image_recognition, image_generation, audio, embedding, guard), model_id (none clears the choice), setup_id?",
        false,
    ),
    ("search_models", "query, format?, category?, sort?, filters?", false),
    ("recommend_models", "category?, format?, sort?, filters?", false),
    ("hub_model", "repo, category?", false),
    ("list_hub_files", "repo", false),
    ("download_model", "id", true),
    (
        "download_hub_model",
        "repo, file? (subfolder/file.gguf works)",
        true,
    ),
    ("download_model_link", "url, format?", true),
    ("import_local_model", "path, format?", true),
    ("download_image_part", "model_id, role, repo?, file?", true),
    ("download_missing_parts", "model_id", true),
    ("use_image_part", "model_id, role, path? (auto or empty uses the automatic choice)", false),
    ("install_runner", "id", true),
    ("list_downloads", "", false),
    ("download_status", "", false),
    ("pause_download", "id?", false),
    ("stop_download", "id?", false),
    ("cancel_download", "id?", true),
    ("resume_download", "id", true),
    ("delete_download", "id", true),
    ("recommend_embedding_models", "", false),
    ("recommended_models", "", false),
    ("install_recommended_model", "kind (embedding, guard)", true),
    ("guard_status", "", false),
    ("memory_embedding_plan", "", false),
    ("ensure_memory_embedding", "", true),
    ("embedding_change_warning", "model_id", false),
    ("reindex_embeddings", "model_id?", true),
    ("speech_plan", "", false),
    ("install_speech_model", "", true),
    ("get_settings", "", false),
    ("save_settings", "any settings key", false),
    ("get_response_settings", "", false),
    (
        "save_response_settings",
        "selected_format, selected_length, formats",
        false,
    ),
    ("enable_mocks", "", true),
    ("list_memories", "chat_id", false),
    ("save_memory", "id?, chat_id, persona_id, text", false),
    ("mark_memory_persona", "id, persona_id", false),
    ("list_memory_banks", "", false),
    ("create_memory_bank", "name", false),
    ("rename_memory_bank", "id, name", false),
    ("copy_memory_bank", "id", false),
    ("list_bank_memories", "bank_id", false),
    ("save_bank_memory", "bank_id, id?, text", false),
    ("list_bank_summaries", "bank_id", false),
    ("save_bank_summary", "bank_id, id?, text", false),
    ("list_gallery", "profile_id", false),
    ("upload_gallery_image", "profile_id, path", false),
    ("set_gallery_references", "profile_id, ids", false),
    ("generate_gallery_image", "profile_id, prompt, count?", false),
    ("web_search", "query, provider? (duckduckgo or brave; empty uses every provider that is on)", false),
    ("get_web_search", "", false),
    ("configure_web_search", "enabled?, duckduckgo?, brave?", false),
    ("fetch_page", "url", false),
    ("delete_setup", "id", true),
    ("delete_profile", "id", true),
    ("delete_chat", "id, delete_memories?", true),
    ("delete_memory", "id", true),
    ("delete_memory_bank", "id", true),
    ("delete_bank_summary", "id", true),
    ("delete_installed_model", "id", true),
    ("delete_gallery_item", "id", true),
    ("stop_generation", "", false),
    ("model_thinking", "model_id", false),
    ("set_model_thinking", "model_id, enabled", false),
    ("network_status", "", false),
    ("set_model_sharing", "enabled", true),
    ("rename_machine", "name", false),
    ("allow_machine", "id?, address? (give one)", true),
    ("confirm_machine", "id", true),
    ("reject_machine", "id", false),
    ("revoke_machine", "id", true),
    ("refresh_machines", "", false),
    ("set_speech_machine", "id? (empty uses this machine)", false),
    ("list_job_machines", "", false),
    (
        "set_job_machine",
        "kind (text, image, speech, audio, embedding, vision), id? (empty uses this machine)",
        false,
    ),
    ("stop_network_job", "job", false),
    ("mcp_access_status", "", false),
    ("set_mcp_access", "enabled", true),
];

/// Tools that reach models outside the app's lists.
const SEARCH_TOOLS: [&str; 8] = [
    "search_type_models",
    "search_models",
    "recommend_models",
    "hub_model",
    "list_hub_files",
    "download_hub_model",
    "download_model_link",
    "import_local_model",
];

fn offered(name: &str) -> bool {
    model_options::search_enabled() || !SEARCH_TOOLS.contains(&name)
}

pub fn tool_help() -> String {
    let mut help = String::from("Tools (* asks first):\n");
    for (name, hint, confirm) in TOOLS.iter().filter(|(name, _, _)| offered(name)) {
        let mark = if *confirm { "*" } else { "" };
        if hint.is_empty() {
            help.push_str(&format!("{name}{mark}; "));
        } else {
            help.push_str(&format!("{name}{mark}({hint}); "));
        }
    }
    help.push('\n');
    help
}

fn hub_help() -> String {
    format!(
        "sort is one of {}. filters is an object of Hugging Face filters for Local results: {}, {}. Several values are comma-separated. Parameters take values such as 7B or 500M, and dates take YYYY-MM-DD",
        crate::hub_filters::SORTS.join(", "),
        crate::hub_filters::FILTERS.join(", "),
        crate::hub_filters::UPDATED_AFTER
    )
}

fn tool_description(name: &str) -> String {
    match name {
        "model_parts" => "Show which installed models are missing parts, and the files suggested for each missing part. With model_id it also shows each part's file, status, automatic choice, and compatible downloaded choices".into(),
        "use_image_part" => "Choose the file for one image model part (role transformer, text_encoder, vae or vision_projector). Give a path from model_parts choices or any model file on this computer. An empty path or auto uses the automatic choice".into(),
        "model_context_limit" => "Show a model's context_limit and its recommended_context. For a model on this computer, recommended_context is computed from this computer's usable memory after leaving room for the model itself and the other loaded models, and it never exceeds context_limit".into(),
        "save_setup" => "Save a model setup. A context_length above the model's context limit is lowered to that limit. For an image model, image_parts maps roles to file paths, where an empty path uses the automatic choice".into(),
        "list_models" => "List the installed models".into(),
        "list_model_options" => "List the models the app offers for each model type in a language, with their licenses and why each was chosen. conversation offers comfortable, balanced, and most picks sized to this computer's RAM and GPU, with the memory each needs. The other types offer recommended, small, and extra-small; guard offers only recommended and small. language defaults to the app language".into(),
        "install_model_option" => "Download one of the app's model options when it is missing, choose it for its type, and apply the settings it runs best with".into(),
        "get_conversation_sources" => "Show the API providers, their sign-in methods, and the provider and CLI models in Conversation setup. Credentials are never returned".into(),
        "search_conversation_models" => "Find chat models for Conversation setup: local, network (allowed computers), api, or cli. Returns up to 40; add query to narrow an API list. OpenRouter models include price".into(),
        "connect_provider" => "Sign in to an API provider with one of its methods. Browser methods open the browser".into(),
        "list_providers" => "List the registered providers and the ones that can be added. With type, list only the enabled providers that can serve that model type. Local provider runtime options are changed with save_settings".into(),
        "add_provider" => "Add a provider to the registered providers. Adding local starts downloading the runners this computer uses. Adding network adds Local network, whose sharing controls are set_model_sharing, rename_machine, allow_machine, and the other machine tools. For an API provider or CLI tool, sign in with connect_provider or login_cli_tool".into(),
        "configure_provider" => "Change a registered provider: turn it on or off, rename it, turn off some of its model types, or include Venice's own system prompt".into(),
        "remove_provider" => "Remove a registered provider, its sign-in, and the models chosen from it. Local can only be turned off. Removing network turns model sharing off and keeps the allowed computers".into(),
        "search_type_models" => format!("Search models of one type across the enabled providers that can serve it, or inside one provider. Each result says whether to download a local file, use a hosted model, or use a remote model on an allowed computer, whether it is compatible, and gives url, the model's page on the site it comes from. OpenRouter results include hosted.price in US dollars per unit, or free. Pass provider to search only that provider, as the Image generation, Audio, and Embeddings pages do. {}", hub_help()),
        "use_provider_model" => "Make a provider model the model for one type. The provider must support that type. Hosted and local network models come from search_type_models".into(),
        "list_cli_tools" => "Find Claude Code, Codex, and Grok Build on this computer and whether each is signed in".into(),
        "login_cli_tool" => "Start the CLI tool's own sign-in".into(),
        "use_conversation_model" => "Make a model the Conversation model. Vision is whether it reads images".into(),
        "download_missing_parts" => "Download every missing part of an image model with the suggested files".into(),
        "download_image_part" => "Download one image model part (role text_encoder, vae or vision_projector)".into(),
        "read_help" => "Read a Help page (chats, profiles, memory, gallery, models, model-setups, downloads, search, settings, links, disclaimers)".into(),
        "find_link" => "Look up in-app links to screens, settings, profiles, profile sections, models, model parts, chats, gallery items, memory banks, and Help sections. query is a few words, kind is screens, settings, profiles, gallery, chats, memory, models, or help, and id lists what is inside one saved item".into(),
        "save_settings" => "Change app settings. Image safety rules, including minor safety and the reference photo refusal, are built into the app and cannot be changed or turned off. Only the desktop Settings confirmation can turn off block_uncertain, block_minor_profiles or block_minor_images. Only the desktop can acknowledge the first-launch safety notice or disable or replace the active content guard. guard_model_id chooses the content guard model, and an empty value uses the first installed guard model unless Content guard is set to None. guard_temperature, guard_max_tokens, and guard_context_length tune it. embedding_query_prefix, embedding_passage_prefix, embedding_max_length, and embedding_pooling tune embeddings. image_prompts holds the editable image prompt templates, and a change there keeps the templates it leaves out. web_search_enabled, duckduckgo_search_enabled, and brave_search_enabled choose web search providers. brave_search_enabled is off by default, and saving a brave_api_key leaves it as it is".into(),
        "save_profile" => "Create or update a profile (kind user or ai)".into(),
        "select_model" => "Choose the model for conversation, image_recognition, image_generation, audio, embedding, or guard. A model on an allowed computer makes that computer run this kind of work. guard takes a GGUF or MLX model installed on this computer or a guard model chosen from a provider. model_id none clears the choice, and that type uses no model until another is chosen".into(),
        "recommended_models" => "Show the recommended embedding and content guard models, their licenses, and the settings Install recommended applies".into(),
        "install_recommended_model" => "Download the recommended embedding or guard model when it is missing, choose it, and apply its recommended settings".into(),
        "guard_status" => "Show the content guard model that checks image requests and its settings".into(),
        "search_models" => format!("Search Hugging Face for models. category guard finds content guard models, and embedding finds embedding models. {}", hub_help()),
        "recommend_models" => format!("Browse Hugging Face models without a query. {}", hub_help()),
        "list_runners" => "List the local runners with installed_version and update_available, which is true when this app ships a newer version".into(),
        "install_runner" => "Download a missing runner, or update an installed one to the version this app ships".into(),
        "set_profile_avatar_from_gallery" => "Make an image from a profile's own gallery its profile photo. gallery_id comes from list_gallery. When the avatar or that image is a reference, the new profile photo is the first reference".into(),
        "list_gallery" => "List the gallery items of a profile. A generated image includes generation, with the model, the computer, the final prompt, and the settings used".into(),
        "generate_gallery_image" => "Generate gallery images for a profile. count is optional and goes from 1 to 8".into(),
        "set_model_thinking" => "Turn thinking on or off for a model that supports it".into(),
        "list_job_machines" => "Show which computer runs each kind of work and which computers can take it".into(),
        "set_job_machine" => "Choose the computer that runs one kind of work: text, image, speech, audio, embedding, or vision. It picks that computer's matching model. An empty id uses a model on this computer".into(),
        "network_status" => "Show the Local network provider's sharing state, computers found, allowed computers, and network jobs".into(),
        "set_model_sharing" => "Turn model sharing on the local network on or off. Turning it on also adds the network provider".into(),
        "allow_machine" => "Allow another computer on the local network by its id or address".into(),
        "web_search" => "Search the web with every web search provider that is on, or only with provider. Each result names its provider".into(),
        "get_web_search" => "Show whether web search is on and which providers it uses. The Brave key is never returned".into(),
        "configure_web_search" => "Turn web search on or off with enabled, and turn the duckduckgo and brave providers on or off. Both providers can be on. Web search and duckduckgo are on by default, and brave is off until it is turned on. Turning web search off turns off every provider. Save the Brave key with save_settings brave_api_key, which leaves brave as it is".into(),
        "mcp_access_status" => "Show whether external tools on this computer can use these controls".into(),
        "set_mcp_access" => "Allow or stop external tools on this computer using these controls".into(),
        other => other.replace('_', " "),
    }
}

fn parameter_schema(key: &str) -> Value {
    match key {
        "temperature" => json!({"type": "number"}),
        "context_length" | "count" | "job" => json!({"type": "integer"}),
        "scene_descriptions" | "delete_memories" | "enabled" => json!({"type": "boolean"}),
        "ids" | "off_types" => json!({"type": "array", "items": {"type": "string"}}),
        "formats" => json!({}),
        "fields" | "image_parts" | "filters" => json!({"type": "object"}),
        "vision" | "venice_prompt" | "duckduckgo" | "brave" => json!({"type": "boolean"}),
        "context" => json!({"type": "integer"}),
        _ => json!({"type": "string"}),
    }
}

fn hint_keys(hint: &str) -> Vec<(String, bool)> {
    let mut plain = String::new();
    let mut depth = 0;
    for ch in hint.chars() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ if depth == 0 => plain.push(ch),
            _ => {}
        }
    }
    plain
        .split(',')
        .map(str::trim)
        .filter(|item| {
            !item.is_empty()
                && item
                    .trim_end_matches('?')
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
        .map(|item| (item.trim_end_matches('?').to_string(), item.ends_with('?')))
        .collect()
}

/// The tools in OpenAI function format, for models that call tools natively.
pub fn tool_schemas() -> Vec<Value> {
    TOOLS
        .iter()
        .filter(|(name, _, _)| offered(name))
        .map(|(name, hint, confirm)| {
            let partial = hint.starts_with("id?")
                || hint.contains("...")
                || matches!(
                    *name,
                    "list_help"
                        | "remember"
                        | "search_history"
                        | "select_model"
                        | "save_chat_conversation"
                        | "save_response_settings"
                        | "save_memory"
                        | "link_profile_setup"
                        | "set_profile_bank"
                );
            let mut properties = serde_json::Map::new();
            let mut required = Vec::new();
            for (key, optional) in hint_keys(hint) {
                properties.insert(key.clone(), parameter_schema(&key));
                if !optional && !partial {
                    required.push(key);
                }
            }
            let mut description = tool_description(name);
            if *confirm {
                description.push_str(". The app asks the user to confirm.");
            }
            let mut parameters = json!({"type": "object", "properties": properties});
            if !required.is_empty() {
                parameters["required"] = json!(required);
            }
            if matches!(*name, "save_settings" | "save_setup" | "save_profile") {
                parameters["additionalProperties"] = json!(true);
            }
            json!({
                "type": "function",
                "function": { "name": name, "description": description, "parameters": parameters },
            })
        })
        .collect()
}

/// Reads numbers and lists that arrived as text for the open-ended save tools.
pub fn coerce_arguments(name: &str, arguments: &Value) -> Value {
    let Some(object) = arguments.as_object() else {
        return json!({});
    };
    if !matches!(
        name,
        "save_settings" | "save_setup" | "save_response_settings"
    ) {
        return arguments.clone();
    }
    Value::Object(
        object
            .iter()
            .map(|(key, item)| {
                let parsed = match item.as_str() {
                    Some(text) if !key.ends_with("id") && key != "name" => {
                        match serde_json::from_str::<Value>(text) {
                            Ok(
                                value @ (Value::Number(_)
                                | Value::Bool(_)
                                | Value::Object(_)
                                | Value::Array(_)),
                            ) => value,
                            _ => item.clone(),
                        }
                    }
                    _ => item.clone(),
                };
                (key.clone(), parsed)
            })
            .collect(),
    )
}

/// Accepts a model id, or a model name when only one installed model matches.
fn resolve_model(runtime: &Runtime, wanted: &str) -> Result<String> {
    let wanted = wanted.trim();
    let mut models = runtime.list_installed_models()?;
    models.extend(network::remote_models(&runtime.paths));
    models.extend(providers::models(&runtime.paths));
    if models.iter().any(|model| model.id == wanted) {
        return Ok(wanted.to_string());
    }
    let lower = wanted.to_lowercase();
    let found: Vec<_> = models
        .iter()
        .filter(|model| {
            !lower.is_empty()
                && (model.name.to_lowercase().contains(&lower)
                    || model.id.to_lowercase().contains(&lower))
        })
        .collect();
    match found.as_slice() {
        [model] => Ok(model.id.clone()),
        _ => Err(Error::msg("that model is not installed")),
    }
}

fn missing_part_options(
    runtime: &Runtime,
    model_id: &str,
) -> Result<Vec<crate::image_layout::ImagePartOption>> {
    let layout = runtime.image_model_layout(model_id)?;
    let mut options = Vec::new();
    for part in layout.parts.into_iter().filter(|part| !part.present) {
        if let Some(option) = part.options.into_iter().next() {
            options.push(option);
        }
    }
    if options.is_empty() {
        return Err(Error::msg(
            "there are no suggested files to download for this model",
        ));
    }
    Ok(options)
}

fn suggested_part(
    runtime: &Runtime,
    model_id: &str,
    role: &str,
) -> Result<crate::image_layout::ImagePartOption> {
    let layout = runtime.image_model_layout(model_id)?;
    layout
        .parts
        .into_iter()
        .find(|part| part.role == role)
        .and_then(|part| part.options.into_iter().next())
        .ok_or_else(|| Error::msg("no suggested file for this part; give repo and file"))
}

/// Fills in the files a download would use, so the confirmation names them.
fn prepare_confirmation(runtime: &Runtime, name: &str, arguments: &Value) -> Value {
    let mut prepared = arguments.clone();
    let Ok(model_id) = resolve_model(runtime, &text(arguments, "model_id")) else {
        return prepared;
    };
    match name {
        "download_missing_parts" => {
            if let Ok(options) = missing_part_options(runtime, &model_id) {
                prepared = json!({ "model_id": model_id, "parts": options });
            }
        }
        _ => {
            prepared["model_id"] = json!(model_id);
            let Ok(role) = crate::image_layout::normalize_part_role(&text(arguments, "role"))
            else {
                return prepared;
            };
            prepared["role"] = json!(role);
            if optional(arguments, "repo").is_none() || optional(arguments, "file").is_none() {
                if let Ok(option) = suggested_part(runtime, &model_id, role) {
                    prepared["repo"] = json!(option.repo);
                    prepared["file"] = json!(option.file);
                }
            }
        }
    }
    prepared
}

pub fn needs_confirmation(name: &str) -> bool {
    if !offered(name) {
        return false;
    }
    TOOLS
        .iter()
        .any(|(tool, _, confirm)| *tool == name && *confirm)
}

/// The arguments a confirmed call of this tool would run with.
pub(crate) fn confirmed_arguments(
    runtime: &Runtime,
    name: &str,
    arguments: &Value,
) -> Result<Value> {
    match name {
        "download_missing_parts" => {
            let model_id = resolve_model(runtime, &text(arguments, "model_id"))?;
            missing_part_options(runtime, &model_id)?;
            Ok(prepare_confirmation(runtime, name, arguments))
        }
        "download_image_part" => Ok(prepare_confirmation(runtime, name, arguments)),
        "install_model_option" => {
            let item = runtime.model_option(
                optional(arguments, "language").as_deref(),
                &text(arguments, "type"),
                &text(arguments, "tier"),
            )?;
            let mut prepared = json!({
                "type": item.kind,
                "tier": item.tier,
                "language": item.language,
                "model_id": item.model_id,
                "name": item.name,
                "license": item.license,
            });
            if item.terms_required {
                prepared["terms"] = json!(format!(
                    "Using this model means accepting Meta's terms in the {}: {}",
                    item.license,
                    item.license_url.unwrap_or_default()
                ));
            }
            Ok(prepared)
        }
        "install_recommended_model" => {
            let item = crate::recommended::recommendation(&text(arguments, "kind"))?;
            let mut prepared = json!({
                "kind": item.kind,
                "repo": item.repo,
                "license": item.license,
                "settings": item.settings,
            });
            if item.terms_required {
                prepared["terms"] = json!(format!(
                    "Using this model means accepting Meta's terms in the {}: {}",
                    item.license,
                    item.license_url.unwrap_or_default()
                ));
            }
            Ok(prepared)
        }
        _ => Ok(arguments.clone()),
    }
}

pub(crate) fn is_tool(name: &str) -> bool {
    offered(name) && TOOLS.iter().any(|(tool, _, _)| *tool == name)
}

/// Stores an action that waits for confirmation and returns the detail shown with it.
pub(crate) fn pending_confirmation(
    runtime: &Runtime,
    name: &str,
    arguments: &Value,
) -> Result<String> {
    let prepared = confirmed_arguments(runtime, name, arguments)?;
    let arguments = &prepared;
    helper::store_pending(&runtime.paths, name, arguments)?;
    let parts = arguments
        .get("parts")
        .and_then(Value::as_array)
        .filter(|_| name == "download_missing_parts");
    let detail = if let Some(parts) = parts {
        let names: Vec<String> = parts
            .iter()
            .map(|part| {
                format!(
                    "{} ({:.1} GB)",
                    text(part, "label"),
                    part["size_bytes"].as_u64().unwrap_or(0) as f64 / 1e9
                )
            })
            .collect();
        format!(" for {}: {}", text(arguments, "model_id"), names.join(", "))
    } else if arguments
        .as_object()
        .is_some_and(|object| !object.is_empty())
    {
        format!(" {arguments}")
    } else {
        String::new()
    };
    Ok(detail)
}

pub fn call(runtime: &Runtime, name: &str, arguments: &Value, confirmed: bool) -> Result<String> {
    let operation = if is_tool(name) { name } else { "unknown_tool" };
    let sensitive = matches!(
        name,
        "save_settings"
            | "configure_provider"
            | "set_mcp_access"
            | "network_status"
            | "set_model_sharing"
            | "rename_machine"
            | "allow_machine"
            | "confirm_machine"
            | "reject_machine"
            | "revoke_machine"
            | "refresh_machines"
            | "set_speech_machine"
            | "stop_network_job"
    );
    let log = crate::logging::Operation::start(
        &runtime.paths,
        "mcp",
        operation,
        (!sensitive && is_tool(name)).then_some(arguments),
    );
    let result = call_inner(runtime, name, arguments, confirmed);
    if sensitive {
        log.finish_metadata(result.is_ok());
    } else {
        log.finish(&result);
    }
    result
}

fn call_inner(runtime: &Runtime, name: &str, arguments: &Value, confirmed: bool) -> Result<String> {
    if needs_confirmation(name) && !confirmed {
        let detail = pending_confirmation(runtime, name, arguments)?;
        return Ok(helper::confirmation_text(name, &detail, Locale::default()));
    }
    let value = dispatch(runtime, name, arguments)?;
    Ok(match value {
        Value::String(text) => text,
        other => serde_json::to_string_pretty(&other)?,
    })
}

fn value<T: Serialize>(item: T) -> Result<Value> {
    Ok(serde_json::to_value(item)?)
}

/// MCP access without its token, which only the Settings page shows.
fn access_status(paths: &AppPaths, action: McpAccessAction) -> Result<Value> {
    let view = crate::mcp_access::act(paths, action)?;
    Ok(json!({
        "enabled": view.enabled,
        "running": view.running,
        "url": view.url,
        "connection_details": links::link(&["settings", "mcp", "mcp_access"]),
    }))
}

fn done(result: Result<()>, message: &str) -> Result<Value> {
    result?;
    Ok(json!(message))
}

fn optional(arguments: &Value, key: &str) -> Option<String> {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn flag(arguments: &Value, key: &str) -> Option<bool> {
    arguments.get(key).and_then(Value::as_bool)
}

fn format_arg(arguments: &Value) -> Result<Option<ModelFormat>> {
    match optional(arguments, "format") {
        Some(format) => Ok(Some(serde_json::from_value(json!(
            format.to_ascii_lowercase()
        ))?)),
        None => Ok(None),
    }
}

/// Overlays the given fields on the stored value, so a partial update keeps the rest.
fn merged<T: DeserializeOwned>(base: Value, changes: &Value) -> Result<T> {
    let mut base = base;
    let (Some(target), Some(changes)) = (base.as_object_mut(), changes.as_object()) else {
        return Err(Error::msg("arguments must be a JSON object"));
    };
    for (key, item) in changes {
        target.insert(key.clone(), item.clone());
    }
    Ok(serde_json::from_value(base)?)
}

/// Keeps the keys of a nested setting that a change leaves out.
fn merge_into(base: &Value, change: &mut Value) {
    let (Some(base), Some(change)) = (base.as_object(), change.as_object_mut()) else {
        return;
    };
    for (key, kept) in base {
        match change.get_mut(key) {
            Some(next) => merge_into(kept, next),
            None => {
                change.insert(key.clone(), kept.clone());
            }
        }
    }
}

fn public_settings(settings: Settings) -> Result<Value> {
    let mut shown = value(settings)?;
    if let Some(fields) = shown.as_object_mut() {
        fields.retain(|key, _| !crate::logging::is_setting(key));
    }
    if shown["brave_api_key"]
        .as_str()
        .is_some_and(|key| !key.is_empty())
    {
        shown["brave_api_key"] = json!("(saved)");
    }
    Ok(shown)
}

fn search_request(arguments: &Value, query: String) -> Result<SearchRequest> {
    Ok(SearchRequest {
        query,
        format: format_arg(arguments)?,
        category: optional(arguments, "category"),
        sort: optional(arguments, "sort"),
        filters: crate::hub_filters::HubFilters::from_value(arguments.get("filters"))?,
    })
}

fn catalog_download(runtime: &Runtime, id: &str) -> Result<Value> {
    model_options::ensure_downloadable(&runtime.paths, id)?;
    if crate::scheduler::enabled() {
        value(runtime.download_model_controlled(id)?)
    } else {
        let installed = runtime.download_model(id)?;
        if model_options::find(id).is_some() {
            crate::embed_runtime::note_downloaded_embedding(&runtime.paths, &installed)?;
        }
        value(installed)
    }
}

fn hub_download(runtime: &Runtime, repo: &str, file: Option<&str>) -> Result<Value> {
    if model_options::hub_option(repo, file).is_none() {
        model_options::ensure_search()?;
    }
    any_hub_download(runtime, repo, file)
}

fn any_hub_download(runtime: &Runtime, repo: &str, file: Option<&str>) -> Result<Value> {
    if crate::scheduler::enabled() {
        return value(runtime.download_hub_model_controlled(repo, file)?);
    }
    let installed = runtime.download_hub_model(repo, file)?;
    crate::embed_runtime::note_downloaded_embedding(&runtime.paths, &installed)?;
    value(installed)
}

fn memory_draft(arguments: &Value) -> Result<MemoryDraft> {
    Ok(serde_json::from_value(arguments.clone())?)
}

fn save_mcp_settings(runtime: &Runtime, settings: Settings) -> Result<Settings> {
    crate::safety::check_mcp_settings(&runtime.paths, &runtime.settings()?, &settings)?;
    runtime.save_settings(settings)
}

fn dispatch(runtime: &Runtime, name: &str, arguments: &Value) -> Result<Value> {
    let paths = &runtime.paths;
    let arg = |key: &str| text(arguments, key);
    let opt = |key: &str| optional(arguments, key);
    let named = |key: &str| opt(key).unwrap_or_default();
    if !offered(name) {
        model_options::ensure_search()?;
    }
    use crate::safety::{check_guard_change, GuardChange};
    // Check indirect actions before they can remove a model or its provider.
    match name {
        "delete_installed_model" | "delete_download" => {
            check_guard_change(paths, &runtime.settings()?, GuardChange::Delete(&arg("id")))?
        }
        "remove_provider" | "disconnect_provider" | "connect_provider" => check_guard_change(
            paths,
            &runtime.settings()?,
            GuardChange::Provider(&named("provider")),
        )?,
        "install_recommended_model" if arg("kind") == "guard" => {
            let item = crate::recommended::recommendation("guard")?;
            check_guard_change(
                paths,
                &runtime.settings()?,
                GuardChange::Choose("guard", &item.model_id),
            )?;
        }
        _ => {}
    }
    match name {
        "status" => {
            let mut status = value(runtime.status()?)?;
            status["settings"] = public_settings(runtime.settings()?)?;
            Ok(status)
        }
        "list_help" => Ok(json!(help_pages(language(runtime, arguments))
            .iter()
            .map(|(id, markdown)| json!({"id": id, "title": title(markdown)}))
            .collect::<Vec<_>>())),
        "read_help" => {
            let topic = arg("topic");
            let markdown = help_pages(language(runtime, arguments))
                .iter()
                .find(|(id, _)| *id == topic)
                .map(|(_, markdown)| *markdown)
                .ok_or_else(|| Error::msg(format!("Unknown help topic: {topic}")))?;
            Ok(json!({ "topic": topic, "markdown": markdown }))
        }
        "find_link" => {
            let locale = language(runtime, arguments);
            crate::links::find(
                runtime,
                &opt("query").unwrap_or_default(),
                &opt("kind").unwrap_or_default(),
                &opt("id").unwrap_or_default(),
                locale,
                help_pages(locale),
            )
        }
        "remember" => {
            let note = arg("text");
            if note.trim().is_empty() {
                return Err(Error::msg("memory text is empty"));
            }
            let subject = opt("subject").unwrap_or_else(|| "Choice".into());
            done(
                helper_memory::remember(paths, &subject, &note),
                "remembered",
            )
        }
        "list_profiles" => value(runtime.list_profiles()?),
        "save_profile" => {
            let draft: ProfileDraft = match opt("id") {
                Some(id) => merged(
                    value(crate::profiles::profile_by_id(paths, &id)?)?,
                    arguments,
                )?,
                None => serde_json::from_value(arguments.clone())?,
            };
            value(runtime.save_profile(draft)?)
        }
        "copy_profile" => value(runtime.copy_profile(&arg("id"))?),
        "link_profile_setup" => {
            value(runtime.link_profile_setup(&arg("profile_id"), opt("setup_id").as_deref())?)
        }
        "set_profile_avatar_from_gallery" => {
            value(runtime.set_profile_avatar_from_gallery(&arg("profile_id"), &arg("gallery_id"))?)
        }
        "set_profile_avatar" => {
            value(runtime.set_profile_avatar(&arg("profile_id"), &arg("path"))?)
        }
        "set_profile_bank" => {
            value(runtime.set_profile_bank(&arg("profile_id"), opt("bank_id").as_deref())?)
        }
        "list_chats" => Ok(json!(runtime
            .list_chats()?
            .into_iter()
            .map(|chat| json!({
                "id": chat.id,
                "name": chat.name,
                "user_profile_ids": chat.user_profile_ids,
                "ai_profile_ids": chat.ai_profile_ids,
                "messages": chat.messages.len(),
            }))
            .collect::<Vec<_>>())),
        "start_chat" => value(runtime.start_chat(&arg("user_id"), &arg("ai_id"))?),
        "rename_chat" => value(runtime.rename_chat(&arg("id"), &arg("name"))?),
        "save_chat_conversation" => {
            let chat = runtime.chat(&arg("id"))?;
            let pick = |key: &str, current: Option<String>| {
                if arguments.get(key).is_some() {
                    opt(key)
                } else {
                    current
                }
            };
            let scenes = if arguments.get("scene_descriptions").is_some() {
                flag(arguments, "scene_descriptions")
            } else {
                chat.scene_descriptions
            };
            value(runtime.save_chat_conversation(
                &chat.id,
                pick("conversation_style", chat.conversation_style.clone()),
                scenes,
                pick("media_frequency", chat.media_frequency.clone()),
            )?)
        }
        "resolved_conversation" => value(runtime.resolved_conversation(&arg("id"))?),
        "search_history" => {
            value(runtime.search_history(opt("chat_id").as_deref(), &arg("query"))?)
        }
        "list_setups" => value(runtime.list_setups()?),
        "save_setup" => {
            let draft: ModelSetupDraft = match opt("id") {
                Some(id) => merged(value(crate::setups::setup_by_id(paths, &id)?)?, arguments)?,
                None => serde_json::from_value(arguments.clone())?,
            };
            let parts = match arguments.get("image_parts") {
                Some(parts) if !parts.is_null() => {
                    let parts: BTreeMap<String, Option<String>> =
                        serde_json::from_value(parts.clone())?;
                    Some(
                        parts
                            .into_iter()
                            .map(|(role, path)| (role, path.unwrap_or_default()))
                            .collect::<Vec<_>>(),
                    )
                }
                _ => None,
            };
            if let Some(parts) = &parts {
                crate::image_layout::check_choices(paths, &draft.model_id, parts)?;
            }
            let setup = runtime.save_setup(draft)?;
            if let Some(parts) = parts {
                crate::image_layout::choose_parts(paths, &setup.model_id, &parts)?;
            }
            value(setup)
        }
        "copy_setup" => value(runtime.copy_setup(&arg("id"))?),
        "model_context_limit" => value(runtime.model_context_limit(&arg("model_id"))?),
        "list_models" => {
            let mut models = runtime.list_installed_models()?;
            models.extend(network::remote_models(paths));
            value(models)
        }
        "list_catalog" => {
            let mut models = runtime.status()?.models;
            if !model_options::search_enabled() {
                models.retain(|model| {
                    model.installed
                        || model.missing
                        || model_options::find(&model.spec.id).is_some()
                });
            }
            value(models)
        }
        "list_model_options" => {
            value(runtime.model_options(opt("language").as_deref(), opt("type").as_deref())?)
        }
        "install_model_option" => {
            let item =
                runtime.model_option(opt("language").as_deref(), &arg("type"), &arg("tier"))?;
            if item.kind == "guard" {
                check_guard_change(
                    paths,
                    &runtime.settings()?,
                    GuardChange::Choose("guard", &item.model_id),
                )?;
            }
            if !item.installed {
                catalog_download(runtime, &item.model_id)?;
            }
            let mut chosen = select_model(
                runtime,
                &json!({ "type": item.kind, "model_id": item.model_id }),
            )?;
            chosen["tier"] = json!(item.tier);
            chosen["name"] = json!(item.name);
            chosen["applied"] = Value::Object(item.settings);
            Ok(chosen)
        }
        "list_runners" => value(runtime.status()?.runners),
        "model_parts" => {
            let only = match opt("model_id") {
                Some(wanted) => Some(resolve_model(runtime, &wanted)?),
                None => None,
            };
            model_parts(runtime, only.as_deref())
        }
        "select_model" => select_model(runtime, arguments),
        "search_models" => value(runtime.search_models(search_request(arguments, arg("query"))?)?),
        "recommend_models" => value(runtime.recommend_models_cached(
            search_request(arguments, String::new())?,
            flag(arguments, "refresh").unwrap_or(false),
        )?),
        "hub_model" => {
            let mut detail = runtime.hub_model_for(&arg("repo"), opt("category").as_deref())?;
            detail.readme = detail.readme.chars().take(2_000).collect();
            value(detail)
        }
        "list_hub_files" => value(crate::hub::hub_files(runtime.downloader(), &arg("repo"))?),
        "download_model" => catalog_download(runtime, &arg("id")),
        "download_hub_model" => hub_download(runtime, &arg("repo"), opt("file").as_deref()),
        "download_model_link" => {
            let url = arg("url");
            if let Some((repo, file)) = model_import::hub_link(url.trim()) {
                return hub_download(runtime, &repo, file.as_deref());
            }
            let format = format_arg(arguments)?;
            crate::catalog::ensure_format_supported(
                &runtime.hardware(),
                format.unwrap_or(ModelFormat::Gguf),
            )?;
            let installed = model_import::download_link(paths, runtime.downloader(), &url, format)?;
            value(runtime.provisioned(installed))
        }
        "import_local_model" => {
            let source = arg("path");
            let format = format_arg(arguments)?;
            let path = std::path::Path::new(source.trim());
            let guessed = format.or_else(|| {
                if source.trim().to_ascii_lowercase().ends_with(".gguf") {
                    Some(ModelFormat::Gguf)
                } else if path.join("config.json").is_file() {
                    Some(ModelFormat::Mlx)
                } else {
                    None
                }
            });
            if let Some(guessed) = guessed {
                crate::catalog::ensure_format_supported(&runtime.hardware(), guessed)?;
            }
            value(model_import::import_local(paths, &source, format)?)
        }
        "download_image_part" => {
            let model_id = arg("model_id");
            let role = crate::image_layout::normalize_part_role(&arg("role"))?;
            let (repo, file) = match (opt("repo"), opt("file")) {
                (Some(repo), Some(file)) => (repo, file),
                _ => {
                    let option = suggested_part(runtime, &model_id, role)?;
                    (option.repo, option.file)
                }
            };
            value(runtime.download_offered_image_part(&model_id, role, &repo, &file)?)
        }
        "download_missing_parts" => {
            let model_id = resolve_model(runtime, &arg("model_id"))?;
            let options = match arguments.get("parts") {
                Some(parts) => serde_json::from_value(parts.clone())?,
                None => missing_part_options(runtime, &model_id)?,
            };
            let mut layout = runtime.image_model_layout(&model_id)?;
            for option in options {
                layout = runtime.download_offered_image_part(
                    &model_id,
                    &option.role,
                    &option.repo,
                    &option.file,
                )?;
            }
            value(layout)
        }
        "use_image_part" => {
            let model_id = resolve_model(runtime, &arg("model_id"))?;
            value(runtime.use_image_part(&model_id, &arg("role"), &named("path"))?)
        }
        "install_runner" => value(runtime.install_runner(&arg("id"))?),
        "list_downloads" => value(download::list_downloads(paths)),
        "download_status" => value(download::download_status()),
        "pause_download" => value(download::pause_download_for(opt("id").as_deref())?),
        "stop_download" => value(download::stop_download_for(opt("id").as_deref())?),
        "cancel_download" => value(download::cancel_download_for(paths, opt("id").as_deref())?),
        "resume_download" => {
            let id = arg("id");
            if let Some((repo, saved)) = download::hub_target(paths, &id) {
                let file = opt("file").or(saved);
                if model_options::ensure_downloadable(paths, &id).is_ok()
                    && model_options::find(&id).is_none()
                {
                    return any_hub_download(runtime, &repo, file.as_deref());
                }
                return hub_download(runtime, &repo, file.as_deref());
            }
            if let Some((model_id, role)) = id
                .strip_prefix("image-part|")
                .and_then(|rest| rest.rsplit_once('|'))
            {
                let mut request = json!({ "model_id": model_id, "role": role });
                if let Some(source) = download::download_source(paths, &id) {
                    if let (Some(repo), Some(file)) = (source.repo, source.file) {
                        request["repo"] = json!(repo);
                        request["file"] = json!(file);
                    }
                }
                return dispatch(runtime, "download_image_part", &request);
            }
            if id.starts_with(crate::speech::LOCAL_SPEECH_ID) {
                return value(runtime.install_speech_model()?);
            }
            catalog_download(runtime, &id)
        }
        "delete_download" => done(download::delete_download(paths, &arg("id")), "deleted"),
        "recommend_embedding_models" => value(runtime.recommend_embedding_models()),
        "recommended_models" => value(crate::recommended::recommendations()),
        "install_recommended_model" => {
            let done = if crate::scheduler::enabled() {
                runtime.install_recommended_model_controlled(&arg("kind"))?
            } else {
                runtime.install_recommended_model(&arg("kind"))?
            };
            Ok(json!({ "model": done.model, "applied": done.applied }))
        }
        "guard_status" => {
            let settings = runtime.settings()?;
            let (model, problem) = match crate::guard::chosen(paths, &settings) {
                Ok(model) => (model, None),
                Err(error) => (None, Some(error.to_string())),
            };
            Ok(json!({
                "guard_model_id": settings.guard_model_id,
                "active_model": model,
                "problem": problem,
                "block_uncertain": settings.block_uncertain,
                "guard_temperature": settings.guard_temperature,
                "guard_max_tokens": settings.guard_max_tokens,
                "guard_context_length": settings.guard_context_length,
                "installed": runtime
                    .list_installed_models()?
                    .into_iter()
                    .filter(|model| crate::recommended::is_guard_model(model) && model_present(model))
                    .collect::<Vec<_>>(),
            }))
        }
        "memory_embedding_plan" => value(runtime.memory_embedding_plan()?),
        "ensure_memory_embedding" => done(runtime.ensure_memory_embedding(), "ready"),
        "embedding_change_warning" => value(runtime.embedding_change_warning(&arg("model_id"))?),
        "reindex_embeddings" => value(runtime.reindex_embeddings(opt("model_id").as_deref())?),
        "speech_plan" => value(runtime.speech_plan()?),
        "install_speech_model" => value(runtime.install_speech_model()?),
        "get_settings" => public_settings(runtime.settings()?),
        "save_settings" => {
            let current = value(runtime.settings()?)?;
            if opt("brave_api_key").as_deref() == Some("(saved)") {
                return Err(Error::msg("give the real brave_api_key"));
            }
            if let Some(changes) = arguments.as_object() {
                if let Some(key) = changes.keys().find(|key| {
                    crate::logging::is_setting(key) || current.get(key.as_str()).is_none()
                }) {
                    return Err(Error::msg(format!("unknown setting: {key}")));
                }
            }
            let mut changes = arguments.clone();
            if let Some(prompts) = changes.get_mut("image_prompts") {
                merge_into(&current["image_prompts"], prompts);
            }
            let settings: Settings = merged(current, &changes)?;
            public_settings(save_mcp_settings(runtime, settings)?)
        }
        "get_response_settings" => value(runtime.response_settings()?),
        "save_response_settings" => {
            let next = merged(value(runtime.response_settings()?)?, arguments)?;
            value(runtime.save_response_settings(next)?)
        }
        "enable_mocks" => public_settings(runtime.enable_mocks()?),
        "list_memories" => value(runtime.list_memories(&arg("chat_id"))?),
        "save_memory" => value(runtime.save_memory(memory_draft(arguments)?)?),
        "mark_memory_persona" => {
            value(runtime.mark_memory_persona(&arg("id"), &arg("persona_id"))?)
        }
        "list_memory_banks" => value(runtime.list_memory_banks()?),
        "create_memory_bank" => value(runtime.create_memory_bank(&arg("name"))?),
        "rename_memory_bank" => value(runtime.rename_memory_bank(&arg("id"), &arg("name"))?),
        "copy_memory_bank" => value(runtime.copy_memory_bank(&arg("id"))?),
        "list_bank_memories" => value(runtime.list_bank_memories(&arg("bank_id"))?),
        "save_bank_memory" => {
            value(runtime.save_bank_memory(&arg("bank_id"), memory_draft(arguments)?)?)
        }
        "list_bank_summaries" => value(runtime.list_bank_summaries(&arg("bank_id"))?),
        "save_bank_summary" => {
            value(runtime.save_bank_summary(&arg("bank_id"), opt("id").as_deref(), &arg("text"))?)
        }
        "list_gallery" => value(runtime.list_gallery(&arg("profile_id"))?),
        "upload_gallery_image" => {
            let path = std::path::PathBuf::from(arg("path"));
            let data = std::fs::read(&path)?;
            let label = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("image");
            value(runtime.upload_gallery_image(&arg("profile_id"), label, &data)?)
        }
        "set_gallery_references" => {
            let ids: Vec<String> =
                serde_json::from_value(arguments.get("ids").cloned().unwrap_or_else(|| json!([])))?;
            value(runtime.set_gallery_references(&arg("profile_id"), &ids)?)
        }
        "generate_gallery_image" => {
            let prompt = arg("prompt");
            let count = match arguments.get("count").filter(|count| !count.is_null()) {
                None => 1,
                Some(count) => count
                    .as_u64()
                    .or_else(|| count.as_str()?.trim().parse().ok())
                    .and_then(|count| u32::try_from(count).ok())
                    .ok_or_else(|| {
                        Error::msg("generate_gallery_image needs a whole number for count")
                    })?,
            };
            let mut made = runtime.generate_gallery_images(
                &arg("profile_id"),
                &prompt,
                &prompt,
                None,
                count,
            )?;
            if count == 1 {
                value(made.remove(0))
            } else {
                value(made)
            }
        }
        "web_search" => web_search::search(
            &web_search::Host {
                paths: &runtime.paths,
                downloader: runtime.downloader(),
                processes: runtime.processes(),
            },
            &runtime.settings()?,
            &arg("query"),
            opt("provider").as_deref(),
        ),
        "get_web_search" => Ok(web_search::status(&runtime.settings()?)),
        "configure_web_search" => {
            let mut settings = runtime.settings()?;
            let switch = |key: &str, current: bool| {
                flag(arguments, key)
                    .or_else(|| opt(key)?.parse().ok())
                    .unwrap_or(current)
            };
            settings.web_search_enabled = switch("enabled", settings.web_search_enabled);
            settings.duckduckgo_search_enabled =
                switch("duckduckgo", settings.duckduckgo_search_enabled);
            settings.brave_search_enabled = switch("brave", settings.brave_search_enabled);
            Ok(web_search::status(&save_mcp_settings(runtime, settings)?))
        }
        "fetch_page" => fetch_page(runtime, &arg("url")),
        "delete_setup" => done(runtime.delete_setup(&arg("id")), "deleted"),
        "delete_profile" => done(runtime.delete_profile(&arg("id")), "deleted"),
        "delete_chat" => done(
            runtime.delete_chat(
                &arg("id"),
                flag(arguments, "delete_memories").unwrap_or(false),
            ),
            "deleted",
        ),
        "delete_memory" => done(runtime.delete_memory(&arg("id")), "deleted"),
        "delete_memory_bank" => done(runtime.delete_memory_bank(&arg("id")), "deleted"),
        "delete_bank_summary" => done(runtime.delete_bank_summary(&arg("id")), "deleted"),
        "delete_installed_model" => done(runtime.delete_installed_model(&arg("id")), "deleted"),
        "delete_gallery_item" => done(runtime.delete_gallery_item(&arg("id")), "deleted"),
        "stop_generation" => done(runtime.request_stop(), "stopped"),
        "model_thinking" => value(runtime.model_thinking(&arg("model_id"))?),
        "set_model_thinking" => {
            let enabled = flag(arguments, "enabled")
                .ok_or_else(|| Error::msg("set_model_thinking needs enabled true or false"))?;
            value(runtime.set_model_thinking(&arg("model_id"), enabled)?)
        }
        "network_status" => value(network::view(paths)?),
        "set_model_sharing" => {
            let enabled = flag(arguments, "enabled")
                .ok_or_else(|| Error::msg("set_model_sharing needs enabled true or false"))?;
            value(network::act(paths, NetworkAction::Enable { enabled })?)
        }
        "rename_machine" => value(network::act(
            paths,
            NetworkAction::Rename { name: arg("name") },
        )?),
        "allow_machine" => {
            let action = match opt("address") {
                Some(address) => NetworkAction::AllowAddress { address },
                None => NetworkAction::Allow { id: arg("id") },
            };
            value(network::act(paths, action)?)
        }
        "confirm_machine" => value(network::act(
            paths,
            NetworkAction::Confirm { id: arg("id") },
        )?),
        "reject_machine" => value(network::act(
            paths,
            NetworkAction::Reject { id: arg("id") },
        )?),
        "revoke_machine" => value(network::act(
            paths,
            NetworkAction::Revoke { id: arg("id") },
        )?),
        "refresh_machines" => value(network::act(paths, NetworkAction::Refresh)?),
        "set_speech_machine" => value(network::act(
            paths,
            NetworkAction::Speech {
                id: opt("id").unwrap_or_default(),
            },
        )?),
        "list_job_machines" => value(network::view(paths)?.routes),
        "set_job_machine" => {
            let kind = serde_json::from_value(json!(arg("kind").trim().to_ascii_lowercase()))
                .map_err(|_| {
                    Error::msg("kind must be text, image, speech, audio, embedding, or vision")
                })?;
            let wanted = opt("id").unwrap_or_default();
            let view = network::view(paths)?;
            let id = view
                .allowed
                .iter()
                .find(|machine| machine.id != wanted && machine.name.eq_ignore_ascii_case(&wanted))
                .map_or(wanted, |machine| machine.id.clone());
            value(network::act(paths, NetworkAction::Route { kind, id })?.routes)
        }
        "stop_network_job" => {
            let job = arguments
                .get("job")
                .and_then(|job| job.as_u64().or_else(|| job.as_str()?.parse().ok()))
                .ok_or_else(|| Error::msg("stop_network_job needs a job number"))?;
            value(network::act(paths, NetworkAction::Stop { job })?)
        }
        "mcp_access_status" => access_status(paths, McpAccessAction::Read),
        "set_mcp_access" => {
            let enabled = flag(arguments, "enabled")
                .ok_or_else(|| Error::msg("set_mcp_access needs enabled true or false"))?;
            access_status(paths, McpAccessAction::Enable { enabled })
        }
        "get_conversation_sources" => providers::act(paths, ProviderAction::Status),
        "cancel_provider_login" => providers::act(paths, ProviderAction::CancelLogin),
        "disconnect_provider" => providers::act(
            paths,
            ProviderAction::Disconnect {
                provider: named("provider"),
            },
        ),
        "list_cli_tools" => providers::act(paths, ProviderAction::Clis),
        "login_cli_tool" => providers::act(
            paths,
            ProviderAction::CliLogin {
                tool: named("tool"),
            },
        ),
        "connect_provider" => {
            let mut fields: BTreeMap<String, String> = match arguments.get("fields") {
                Some(Value::String(raw)) => serde_json::from_str(raw)?,
                Some(found @ Value::Object(_)) => serde_json::from_value(found.clone())?,
                _ => Default::default(),
            };
            if let Some(key) = opt("api_key") {
                fields.insert("api_key".into(), key);
            }
            providers::act(
                paths,
                ProviderAction::Connect {
                    provider: named("provider"),
                    method: named("method"),
                    base_url: named("base_url"),
                    fields,
                },
            )
        }
        "search_conversation_models" => search_conversation(
            runtime,
            &named("source"),
            &named("provider"),
            &named("query"),
        ),
        "use_conversation_model" => use_conversation(runtime, arguments, "conversation"),
        "use_provider_model" => {
            let kind = named("type");
            if !model_options::TYPES.contains(&kind.as_str()) {
                return Err(Error::msg(format!(
                    "use_provider_model cannot choose {kind} models"
                )));
            }
            use_conversation(runtime, arguments, &kind)
        }
        "list_providers" => match opt("type") {
            Some(kind) => value(providers::registry::serving(paths, &kind)?),
            None => {
                let view = providers::status(paths)?;
                Ok(json!({ "registered": view["registered"], "available": view["available"] }))
            }
        },
        "add_provider" => runtime.provider_action(ProviderAction::Register {
            provider: named("provider"),
        }),
        "remove_provider" => providers::act(
            paths,
            ProviderAction::Remove {
                provider: named("provider"),
            },
        ),
        "configure_provider" => {
            let switch = |key: &str| flag(arguments, key).or_else(|| opt(key)?.parse().ok());
            let off_types = match arguments.get("off_types") {
                Some(Value::String(raw)) => Some(
                    raw.split(',')
                        .map(str::trim)
                        .filter(|item| !item.is_empty())
                        .map(str::to_string)
                        .collect(),
                ),
                Some(found @ Value::Array(_)) => Some(serde_json::from_value(found.clone())?),
                _ => None,
            };
            let changes = providers::registry::Changes {
                enabled: switch("enabled"),
                label: arguments
                    .get("label")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                off_types,
                venice_prompt: switch("venice_prompt"),
            };
            check_guard_change(
                paths,
                &runtime.settings()?,
                GuardChange::Configure(&named("provider"), &changes),
            )?;
            providers::act(
                paths,
                ProviderAction::Configure {
                    provider: named("provider"),
                    changes,
                },
            )
        }
        "search_type_models" => value(crate::model_search::search(
            runtime,
            &crate::model_search::Query {
                kind: named("type"),
                query: named("query"),
                provider: named("provider"),
                format: named("format"),
                sort: named("sort"),
                refresh: flag(arguments, "refresh").unwrap_or(false),
                filters: crate::hub_filters::HubFilters::from_value(arguments.get("filters"))?,
            },
        )?),
        other => Err(Error::msg(format!("Unknown tool: {other}"))),
    }
}

fn model_parts(runtime: &Runtime, only: Option<&str>) -> Result<Value> {
    let settings = runtime.settings()?;
    let runners = crate::runners::load_installed(&runtime.paths)?;
    let mut report = Vec::new();
    for model in runtime.list_installed_models()? {
        if only.is_some_and(|id| id != model.id) {
            continue;
        }
        let mut missing = Vec::new();
        let mut parts = Value::Null;
        if !model_present(&model) {
            missing.push("model file".to_string());
        }
        let runner = crate::model_runtime::runner_id(&model, &settings);
        if !crate::mock::is_mock_model(&model.id)
            && model.format != ModelFormat::Embedding
            && !runners.iter().any(|item| item.id == runner)
        {
            missing.push(format!("runner {runner}"));
        }
        if model.format == ModelFormat::Image && model_present(&model) {
            let layout = runtime.image_model_layout(&model.id)?;
            missing.extend(layout.missing.iter().cloned());
            parts =
                json!(layout
                    .parts
                    .into_iter()
                    .map(|part| {
                        if part.present && only.is_none() {
                            json!({ "role": part.role, "present": true })
                        } else {
                            let mut shown = json!({
                                "role": part.role,
                                "present": part.present,
                                "status": part.status,
                                "options": part.options.iter().map(|option| json!({
                                    "label": option.label,
                                    "repo": option.repo,
                                    "file": option.file,
                                    "size_gb": (option.size_bytes as f64 / 1e8).round() / 10.0,
                                })).collect::<Vec<_>>(),
                            });
                            if part.present || part.path.is_some() || only.is_some() {
                                shown["path"] = json!(part.path);
                            }
                            if only.is_some() {
                                shown["chosen"] = json!(part.chosen);
                                shown["automatic"] = json!(part.automatic);
                                shown["choices"] =
                                    json!(part.choices.iter().map(|choice| json!({
                                "path": choice.path,
                                "size_gb": (choice.size_bytes as f64 / 1e8).round() / 10.0,
                            })).collect::<Vec<_>>());
                            }
                            shown
                        }
                    })
                    .collect::<Vec<_>>());
        }
        report.push(json!({
            "model_id": model.id,
            "name": model.name,
            "format": model.format,
            "ready": missing.is_empty(),
            "missing": missing,
            "parts": parts,
        }));
    }
    for model in network::remote_models(&runtime.paths) {
        if only.is_some_and(|id| id != model.id) {
            continue;
        }
        report.push(json!({
            "model_id": model.id,
            "name": model.name,
            "format": model.format,
            "ready": true,
            "missing": [],
            "parts": Value::Null,
            "machine": model.path,
        }));
    }
    if only.is_some() && report.is_empty() {
        return Err(Error::msg("that model is not installed"));
    }
    report.sort_by_key(|item| item["ready"] == json!(true));
    Ok(json!(report))
}

/// The same chat-model filter the Conversation setup page uses.
fn chat_capable(model: &InstalledModel) -> bool {
    let blob = format!("{} {}", model.id, model.name).to_lowercase();
    let embedding = ["embed", "bge-", "e5-", "gte-", "minilm"]
        .iter()
        .any(|word| {
            blob.match_indices(word)
                .any(|(index, _)| !blob[..index].ends_with(|ch: char| ch.is_ascii_lowercase()))
        });
    let companion = ["-ple-", "_ple_", "ple-q", "strata-ple"]
        .iter()
        .any(|word| blob.contains(word));
    model.format.is_text() && !embedding && !companion && !crate::recommended::is_guard_model(model)
}

fn search_conversation(
    runtime: &Runtime,
    source: &str,
    provider: &str,
    query: &str,
) -> Result<Value> {
    let paths = &runtime.paths;
    let installed = |models: Vec<InstalledModel>| {
        models
            .into_iter()
            .filter(chat_capable)
            .map(|model| json!({"id": model.id, "name": model.name, "vision": runtime.sees_images(&model.id)}))
            .collect::<Vec<_>>()
    };
    let listed = |action| -> Result<Vec<Value>> {
        let mut found: Vec<Value> = serde_json::from_value(providers::act(paths, action)?)?;
        let pages = providers::pages::Pages::of(paths, provider);
        for model in &mut found {
            model["url"] = json!(pages.page(model["model"].as_str().unwrap_or(""), "conversation"));
        }
        Ok(found)
    };
    let found = match source {
        "local" => installed(
            runtime
                .list_installed_models()?
                .into_iter()
                .filter(model_present)
                .collect(),
        ),
        "network" => installed(network::remote_models(paths)),
        "api" => listed(ProviderAction::Models {
            provider: provider.into(),
            kind: String::new(),
        })?,
        "cli" => listed(ProviderAction::CliModels {
            tool: provider.into(),
        })?,
        _ => return Err(Error::msg("source is local, network, api, or cli")),
    };
    let query = query.trim().to_lowercase();
    Ok(Value::Array(
        found
            .into_iter()
            .filter(|model| {
                query.is_empty()
                    || ["id", "name"].iter().any(|key| {
                        model[*key]
                            .as_str()
                            .unwrap_or("")
                            .to_lowercase()
                            .contains(&query)
                    })
            })
            .take(40)
            .collect(),
    ))
}

fn use_conversation(runtime: &Runtime, arguments: &Value, kind: &str) -> Result<Value> {
    let id = optional(arguments, "model_id").unwrap_or_default();
    if providers::is_external(&id) {
        crate::safety::check_guard_change(
            &runtime.paths,
            &runtime.settings()?,
            crate::safety::GuardChange::Choose(kind, &id),
        )?;
        let wanted = if providers::registry::HOSTED_TYPES.contains(&kind) {
            ""
        } else {
            kind
        };
        let known = providers::saved_model(&runtime.paths, &id)
            .ok()
            .filter(|saved| saved.kind == wanted);
        let saved = known.unwrap_or_else(|| {
            let Ok((source, owner, _)) = providers::split_id(&id) else {
                return Default::default();
            };
            let listing = match source {
                providers::Kind::Api => ProviderAction::Models {
                    provider: owner.into(),
                    kind: kind.into(),
                },
                providers::Kind::Cli => ProviderAction::CliModels { tool: owner.into() },
            };
            providers::act(&runtime.paths, listing)
                .ok()
                .and_then(|found| serde_json::from_value::<Vec<providers::ChoiceModel>>(found).ok())
                .and_then(|found| found.into_iter().find(|model| model.id == id))
                .unwrap_or_default()
        });
        providers::act(
            &runtime.paths,
            ProviderAction::Choose {
                id: id.clone(),
                name: optional(arguments, "name").unwrap_or(saved.name),
                vision: flag(arguments, "vision")
                    .or_else(|| optional(arguments, "vision")?.parse().ok())
                    .unwrap_or(saved.vision),
                context: arguments
                    .get("context")
                    .and_then(|value| {
                        value
                            .as_u64()
                            .or_else(|| value.as_str()?.trim().parse().ok())
                    })
                    .and_then(|value| u32::try_from(value).ok())
                    .or(saved.context),
                kind: kind.into(),
            },
        )?;
    } else if network::is_remote(&id) {
        if !providers::registry::serving(&runtime.paths, kind)?
            .iter()
            .any(|item| item.id == providers::registry::NETWORK)
        {
            return Err(Error::msg(format!(
                "the network provider is not available for {kind}"
            )));
        }
        if !network::shared_for(&runtime.paths, kind)
            .iter()
            .any(|model| model.id == id)
        {
            return Err(Error::msg(format!("{id} cannot be used for {kind}")));
        }
    } else if !chat_capable(&runtime.usable_model(&id)?) {
        return Err(Error::msg(format!("{id} is not a chat model")));
    }
    select_model(runtime, &json!({"type": kind, "model_id": id}))
}

fn select_model(runtime: &Runtime, arguments: &Value) -> Result<Value> {
    let kind = optional(arguments, "type").unwrap_or_else(|| "conversation".into());
    let setup = match optional(arguments, "setup_id") {
        Some(id) => Some(crate::setups::setup_by_id(&runtime.paths, &id)?),
        None => None,
    };
    let model_id = optional(arguments, "model_id")
        .or_else(|| setup.as_ref().map(|setup| setup.model_id.clone()))
        .ok_or_else(|| Error::msg("select_model needs model_id or setup_id"))?;
    if model_id == "none" {
        let mut settings = runtime.settings()?;
        settings.clear_model(&kind)?;
        save_mcp_settings(runtime, settings)?;
        return Ok(json!({ "type": kind, "model_id": "none", "setup_id": "" }));
    }
    let model = runtime.usable_model(&model_id)?;
    let external = providers::saved_model(&runtime.paths, &model_id)
        .ok()
        .filter(|_| providers::is_external(&model_id));
    let fits = match kind.as_str() {
        "guard" if external.is_some() => {
            external.as_ref().is_some_and(|saved| saved.kind == "guard")
        }
        "conversation" => model.format.is_text(),
        "image_recognition" => model.format.is_text(),
        "image_generation" => model.format == ModelFormat::Image,
        "audio" => model.format == ModelFormat::Audio,
        "embedding" => matches!(model.format, ModelFormat::Embedding | ModelFormat::Gguf),
        "guard" => crate::guard::usable(&model) && model_present(&model),
        other => return Err(Error::msg(format!("unknown model type: {other}"))),
    };
    let external_ok = match &external {
        None => true,
        Some(saved) => match kind.as_str() {
            "conversation" => saved.kind.is_empty(),
            "image_recognition" => saved.kind.is_empty() && runtime.sees_images(&model_id),
            other => saved.kind == other,
        },
    };
    if !fits || !external_ok {
        return Err(Error::msg(format!("{model_id} cannot be used for {kind}")));
    }
    let setup_id = match setup {
        Some(setup) if setup.model_id == model_id => setup.id,
        Some(_) => return Err(Error::msg("that setup belongs to another model")),
        None => runtime
            .list_setups()?
            .into_iter()
            .find(|setup| setup.model_id == model_id)
            .map(|setup| setup.id)
            .unwrap_or_default(),
    };
    let mut changes = model_options::settings_for(&kind, &model_id);
    changes.insert(format!("{kind}_model_id"), json!(model_id));
    if kind != "guard" && kind != "audio" {
        changes.insert(format!("{kind}_setup_id"), json!(setup_id));
    }
    if kind == "conversation" {
        changes.insert("conversation_chosen".into(), json!(true));
    }
    let settings: Settings = merged(value(runtime.settings()?)?, &Value::Object(changes))?;
    save_mcp_settings(runtime, settings)?;
    if kind == "embedding" {
        crate::embed_runtime::note_downloaded_embedding(&runtime.paths, &model)?;
    }
    Ok(json!({ "type": kind, "model_id": model_id, "setup_id": setup_id }))
}

fn fetch_page(runtime: &Runtime, url: &str) -> Result<Value> {
    if !url.starts_with("https://") {
        return Err(Error::msg("documentation fetch reads an https page"));
    }
    let body = runtime.downloader_text(url)?;
    Ok(json!(helper::page_text(&body)))
}

fn help_pages(language: &str) -> &'static [(&'static str, &'static str)] {
    i18n::help_pages(i18n::parse(language).unwrap_or_default())
}

fn title(markdown: &str) -> String {
    markdown
        .lines()
        .find(|line| line.starts_with("# "))
        .map(|line| {
            line.trim_start_matches("# ")
                .split(" {#")
                .next()
                .unwrap_or("")
                .to_string()
        })
        .unwrap_or_default()
}

fn language(runtime: &Runtime, arguments: &Value) -> &'static str {
    if let Some(chosen) = i18n::parse(&text(arguments, "language")) {
        return chosen.id();
    }
    let settings = runtime.settings().unwrap_or_else(|_| Settings::default());
    crate::settings::resolve_language(&settings.language, &crate::settings::os_language())
}

fn text(arguments: &Value, key: &str) -> String {
    arguments
        .get(key)
        .and_then(Value::as_str)
        .or_else(|| arguments.get("query").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fetch::Downloader;
    use crate::hardware::HardwareProbe;
    use crate::runners::{ProcessOutput, ProcessRunner};
    use std::path::{Path, PathBuf};
    use tempfile::tempdir;

    struct Probe;
    impl HardwareProbe for Probe {
        fn os(&self) -> String {
            "macos".into()
        }
        fn arch(&self) -> String {
            "aarch64".into()
        }
        fn sysctl(&self, key: &str) -> Option<String> {
            match key {
                "hw.memsize" => Some("8589934592".into()),
                "hw.logicalcpu" => Some("8".into()),
                "machdep.cpu.brand_string" => Some("Apple M".into()),
                "hw.optional.arm64" => Some("1".into()),
                _ => None,
            }
        }
        fn displays_json(&self) -> Option<String> {
            None
        }
    }

    struct Down;
    impl Downloader for Down {
        fn download(&self, _url: &str, dest: &Path) -> Result<u64> {
            std::fs::write(dest, b"doc").unwrap();
            Ok(3)
        }
        fn get_text(&self, url: &str) -> Result<String> {
            if url.contains("api.search.brave.com") {
                return Ok(r#"{"web":{"results":[{"title":"Docs","url":"https://example.com","description":"A page"}]}}"#.into());
            }
            Ok(format!("<html><body>Docs for {url}</body></html>"))
        }
    }

    struct Proc;
    impl ProcessRunner for Proc {
        fn call_mcp_tool(&self, call: &web_search::McpCall) -> Result<String> {
            web_search::tests::fake_duckduckgo(call)
        }

        fn run_env(
            &self,
            _program: &str,
            _args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            Ok(ProcessOutput {
                status: 0,
                stdout: String::new(),
                stderr: String::new(),
            })
        }
    }

    fn runtime() -> (tempfile::TempDir, Runtime) {
        let dir = tempdir().unwrap();
        let runtime = Runtime::with_parts(
            AppPaths::from_home(dir.path()),
            Box::new(Probe),
            Box::new(Down),
            Box::new(Proc),
        );
        web_search::tests::mark_installed(&runtime.paths);
        (dir, runtime)
    }

    struct CountingHub(std::sync::Arc<std::sync::atomic::AtomicUsize>);
    impl Downloader for CountingHub {
        fn download(&self, url: &str, dest: &Path) -> Result<u64> {
            Down.download(url, dest)
        }
        fn get_text(&self, _url: &str) -> Result<String> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok("[]".into())
        }
    }

    #[test]
    fn model_search_shares_the_cache_with_the_app() {
        model_options::open_search_for_test();
        let dir = tempdir().unwrap();
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let count = || calls.load(std::sync::atomic::Ordering::SeqCst);
        let open = || {
            Runtime::with_parts(
                AppPaths::from_home(dir.path()),
                Box::new(Probe),
                Box::new(CountingHub(calls.clone())),
                Box::new(Proc),
            )
        };
        open()
            .search_models(SearchRequest {
                query: "qwen".into(),
                format: Some(crate::catalog::ModelFormat::Gguf),
                category: Some("all".into()),
                sort: Some("recommended".into()),
                filters: Default::default(),
            })
            .unwrap();
        let first = count();
        assert!(first > 0);
        let same = json!({"query": "qwen", "format": "gguf"});
        assert_eq!(call(&open(), "search_models", &same, false).unwrap(), "[]");
        assert_eq!(count(), first);
        let sorted = json!({"query": "qwen", "format": "gguf", "sort": "likes"});
        call(&open(), "search_models", &sorted, false).unwrap();
        assert!(count() > first);
    }

    #[test]
    fn help_tools_honor_every_requested_language() {
        let (_dir, runtime) = runtime();
        for app in Locale::all() {
            runtime.set_language(app.id()).unwrap();
            assert_eq!(language(&runtime, &json!({})), app.id());
            assert_eq!(language(&runtime, &json!({"language": "xx"})), app.id());
            for asked in Locale::all() {
                let alias = asked.aliases().first().copied().unwrap_or(asked.id());
                for name in [asked.id(), alias] {
                    let page = ok(
                        &runtime,
                        "read_help",
                        json!({"topic": "chats", "language": name}),
                    );
                    assert_eq!(page["markdown"], help_pages(asked.id())[0].1);
                }
            }
        }
        call(&runtime, "save_settings", &json!({"language": "PT"}), false).unwrap();
        assert_eq!(runtime.settings().unwrap().language, "pt-BR");
    }

    #[test]
    fn internal_tools_cover_help_profiles_chats_and_search() {
        let _guard = crate::download::download_test_lock();
        let (_dir, runtime) = runtime();
        runtime.enable_mocks().unwrap();
        assert!(tool_help().contains("web_search"));
        assert!(needs_confirmation("delete_profile"));
        assert!(!needs_confirmation("status"));
        let status = call(&runtime, "status", &json!({}), false).unwrap();
        assert!(!status.is_empty());
        let help = call(&runtime, "list_help", &json!({"language": "en-US"}), false).unwrap();
        assert!(help.contains("chats"));
        let portuguese = call(&runtime, "list_help", &json!({"language": "pt-BR"}), false).unwrap();
        assert!(portuguese.contains("chats"));
        let page = call(
            &runtime,
            "read_help",
            &json!({"topic": "profiles", "language": "en-US"}),
            false,
        )
        .unwrap();
        assert!(page.contains("blocked"));
        assert!(call(&runtime, "read_help", &json!({"topic": "missing"}), false).is_err());
        let user = call(
            &runtime,
            "save_profile",
            &json!({"kind": "user", "name": "Miguel"}),
            false,
        )
        .unwrap();
        let ai = call(
            &runtime,
            "save_profile",
            &json!({"kind": "ai", "name": "Mara"}),
            false,
        )
        .unwrap();
        let user_id = serde_json::from_str::<Value>(&user).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let ai_id = serde_json::from_str::<Value>(&ai).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(call(&runtime, "list_profiles", &json!({}), false)
            .unwrap()
            .contains("Mara"));
        let chat = call(
            &runtime,
            "start_chat",
            &json!({"user_id": user_id, "ai_id": ai_id}),
            false,
        )
        .unwrap();
        let chat_id = serde_json::from_str::<Value>(&chat).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        call(
            &runtime,
            "rename_chat",
            &json!({"id": chat_id, "name": "Harbor"}),
            false,
        )
        .unwrap();
        assert!(call(&runtime, "list_chats", &json!({}), false)
            .unwrap()
            .contains("Harbor"));
        call(
            &runtime,
            "save_setup",
            &json!({"name": "Night", "model_id": "mock-chat"}),
            false,
        )
        .unwrap();
        assert!(call(&runtime, "list_setups", &json!({}), false)
            .unwrap()
            .contains("Night"));
        let _ = call(&runtime, "list_models", &json!({}), false).unwrap();
        let _ = call(&runtime, "search_models", &json!({"query": "smoke"}), false);
        let _ = call(
            &runtime,
            "list_memories",
            &json!({"chat_id": chat_id}),
            false,
        )
        .unwrap();
        call(
            &runtime,
            "save_settings",
            &json!({"language": "en-US", "theme": "ocean", "brave_api_key": "test-key"}),
            false,
        )
        .unwrap();
        assert!(!runtime.settings().unwrap().brave_search_enabled);
        call(
            &runtime,
            "configure_web_search",
            &json!({"brave": true}),
            false,
        )
        .unwrap();
        assert!(call(&runtime, "web_search", &json!({"query": ""}), false).is_err());
        let found = call(
            &runtime,
            "web_search",
            &json!({"query": "docs page"}),
            false,
        )
        .unwrap();
        assert!(found.contains("Duck docs") && found.contains("https://example.com"));
        assert!(call(
            &runtime,
            "fetch_page",
            &json!({"url": "https://example.com/docs"}),
            false,
        )
        .unwrap()
        .contains("Docs"));
        assert!(call(&runtime, "download_model", &json!({"id": "missing"}), true).is_err());
        assert!(call(
            &runtime,
            "download_hub_model",
            &json!({"repo": "missing/repo"}),
            true
        )
        .is_err());
        assert!(call(&runtime, "install_runner", &json!({"id": "missing"}), true).is_err());
        assert!(
            call(&runtime, "delete_profile", &json!({"id": ai_id}), false)
                .unwrap()
                .contains("confirm")
        );
        call(&runtime, "delete_profile", &json!({"id": ai_id}), true).unwrap();
        assert!(runtime.send_chat(&chat_id, "Hello?").is_err());
        assert!(call(&runtime, "delete_chat", &json!({"id": chat_id}), true).is_ok());
        assert!(call(&runtime, "delete_memory", &json!({"id": "missing"}), true).is_err());
        assert!(call(
            &runtime,
            "delete_memory_bank",
            &json!({"id": "missing"}),
            true
        )
        .is_err());
        assert!(call(
            &runtime,
            "delete_installed_model",
            &json!({"id": "missing"}),
            true
        )
        .is_err());
        let setup_id = runtime.list_setups().unwrap()[0].id.clone();
        call(&runtime, "delete_setup", &json!({"id": setup_id}), true).unwrap();
        assert_eq!(
            call(&runtime, "stop_generation", &json!({}), false).unwrap(),
            "stopped"
        );
        assert!(call(&runtime, "unknown_tool", &json!({}), false).is_err());
        assert_eq!(web_search::urlencoding("docs page"), "docs%20page");
    }

    fn ok(runtime: &Runtime, name: &str, args: Value) -> Value {
        let out = call(runtime, name, &args, true).unwrap_or_else(|err| panic!("{name}: {err}"));
        serde_json::from_str(&out).unwrap_or(Value::String(out))
    }

    fn id_of(item: &Value) -> String {
        item["id"].as_str().unwrap().to_string()
    }

    #[test]
    fn web_search_providers_are_configured_through_mcp() {
        let (_dir, runtime) = runtime();
        let shown = ok(&runtime, "get_web_search", json!({}));
        assert_eq!(shown["enabled"], true);
        assert_eq!(shown["providers"][0]["enabled"], true);
        assert_eq!(shown["providers"][1]["enabled"], false);
        ok(
            &runtime,
            "save_settings",
            json!({"brave_api_key": "secret"}),
        );
        assert!(!runtime.settings().unwrap().brave_search_enabled);
        assert_eq!(
            ok(&runtime, "get_web_search", json!({}))["providers"][1]["key_saved"],
            true
        );
        let shown = ok(
            &runtime,
            "configure_web_search",
            json!({"brave": true, "duckduckgo": "false"}),
        );
        assert_eq!(shown["providers"][0]["enabled"], false);
        assert_eq!(shown["providers"][1]["enabled"], true);
        assert!(!shown.to_string().contains("secret"));
        ok(
            &runtime,
            "configure_web_search",
            json!({"duckduckgo": true}),
        );
        let found = ok(&runtime, "web_search", json!({"query": "docs"}));
        assert_eq!(found.as_array().unwrap().len(), 2);
        let only = ok(
            &runtime,
            "web_search",
            json!({"query": "docs", "provider": "brave"}),
        );
        assert_eq!(only[0]["provider"], "brave");
        let off = ok(&runtime, "configure_web_search", json!({"enabled": false}));
        assert_eq!(off["providers"][0]["enabled"], false);
        assert_eq!(off["providers"][1]["enabled"], false);
        assert!(ok(&runtime, "web_search", json!({"query": "docs"}))
            .as_str()
            .unwrap()
            .contains("Web search is off"));
        ok(
            &runtime,
            "save_settings",
            json!({"web_search_enabled": true}),
        );
        assert_eq!(
            ok(&runtime, "get_web_search", json!({}))["providers"][1]["enabled"],
            true
        );
    }

    #[test]
    fn every_listed_tool_has_a_handler() {
        model_options::open_search_for_test();
        let _guard = crate::download::download_test_lock();
        let (_dir, runtime) = runtime();
        runtime.enable_mocks().unwrap();
        for (name, _, _) in TOOLS {
            let args = json!({"id": "mcp-missing", "profile_id": "mcp-missing", "model_id": "mcp-missing", "bank_id": "mcp-missing", "repo": "missing/repo"});
            if let Err(error) = call(&runtime, name, &args, true) {
                assert!(!error.to_string().contains("Unknown tool"), "{name}");
            }
        }
    }

    #[test]
    fn tools_configure_profiles_chats_and_memory() {
        let (dir, runtime) = runtime();
        ok(&runtime, "enable_mocks", json!({}));
        let user = id_of(&ok(
            &runtime,
            "save_profile",
            json!({"kind": "user", "name": "Ana"}),
        ));
        let ai = id_of(&ok(
            &runtime,
            "save_profile",
            json!({"kind": "ai", "name": "Bo", "tone": "calm"}),
        ));
        let edited = ok(&runtime, "save_profile", json!({"id": ai, "name": "Bea"}));
        assert_eq!(edited["tone"], "calm");
        let copy = id_of(&ok(&runtime, "copy_profile", json!({"id": ai})));
        let setup = id_of(&ok(
            &runtime,
            "save_setup",
            json!({"name": "S", "model_id": "mock-chat"}),
        ));
        ok(
            &runtime,
            "save_setup",
            json!({"id": setup, "temperature": 0.5}),
        );
        ok(&runtime, "copy_setup", json!({"id": setup}));
        ok(
            &runtime,
            "link_profile_setup",
            json!({"profile_id": ai, "setup_id": setup}),
        );
        let chat = id_of(&ok(
            &runtime,
            "start_chat",
            json!({"user_id": user, "ai_id": ai}),
        ));
        ok(
            &runtime,
            "save_chat_conversation",
            json!({"id": chat, "scene_descriptions": true}),
        );
        ok(
            &runtime,
            "save_chat_conversation",
            json!({"id": chat, "conversation_style": null}),
        );
        ok(&runtime, "resolved_conversation", json!({"id": chat}));
        ok(
            &runtime,
            "search_history",
            json!({"chat_id": chat, "query": "x"}),
        );
        let memory = id_of(&ok(
            &runtime,
            "save_memory",
            json!({"chat_id": chat, "text": "A fact"}),
        ));
        ok(
            &runtime,
            "mark_memory_persona",
            json!({"id": memory, "persona_id": ai}),
        );
        let bank = id_of(&ok(&runtime, "create_memory_bank", json!({"name": "Bank"})));
        ok(
            &runtime,
            "rename_memory_bank",
            json!({"id": bank, "name": "Vault"}),
        );
        ok(
            &runtime,
            "set_profile_bank",
            json!({"profile_id": ai, "bank_id": bank}),
        );
        ok(
            &runtime,
            "save_bank_memory",
            json!({"bank_id": bank, "text": "Bank fact"}),
        );
        ok(&runtime, "list_bank_memories", json!({"bank_id": bank}));
        let summary = id_of(&ok(
            &runtime,
            "save_bank_summary",
            json!({"bank_id": bank, "text": "Sum"}),
        ));
        ok(&runtime, "list_bank_summaries", json!({"bank_id": bank}));
        ok(&runtime, "copy_memory_bank", json!({"id": bank}));
        ok(&runtime, "delete_bank_summary", json!({"id": summary}));
        let png = dir.path().join("a.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n0000").unwrap();
        let png = png.to_str().unwrap();
        ok(
            &runtime,
            "set_profile_avatar",
            json!({"profile_id": ai, "path": png}),
        );
        let item = id_of(&ok(
            &runtime,
            "upload_gallery_image",
            json!({"profile_id": ai, "path": png}),
        ));
        ok(&runtime, "list_gallery", json!({"profile_id": ai}));
        ok(
            &runtime,
            "set_gallery_references",
            json!({"profile_id": ai, "ids": [item]}),
        );
        ok(
            &runtime,
            "generate_gallery_image",
            json!({"profile_id": ai, "prompt": "a cat"}),
        );
        ok(
            &runtime,
            "generate_gallery_image",
            json!({"profile_id": ai, "prompt": "a dog", "count": 2}),
        );
        assert!(call(
            &runtime,
            "generate_gallery_image",
            &json!({"profile_id": ai, "prompt": "a dog", "count": "many"}),
            false
        )
        .is_err());
        for key in [
            "image_safety_enabled",
            "image_safety_rules",
            "reference_photo_rule",
            "safety_checker",
            "minor_safety",
        ] {
            let error = call(&runtime, "save_settings", &json!({key: false}), false).unwrap_err();
            assert!(error.to_string().contains("unknown setting"), "{error}");
        }
        ok(
            &runtime,
            "save_settings",
            json!({"image_prompts": {"reference_face": "Face.", "traits": {"age": "aged {value}"}}}),
        );
        let shown = ok(
            &runtime,
            "save_settings",
            json!({"image_prompts": {"traits": {"outfit": "in {value}"}}}),
        );
        assert_eq!(shown["image_prompts"]["reference_face"], "Face.");
        assert_eq!(shown["image_prompts"]["traits"]["age"], "aged {value}");
        assert_eq!(shown["image_prompts"]["traits"]["outfit"], "in {value}");
        assert!(call(
            &runtime,
            "save_settings",
            &json!({"image_prompts": "none"}),
            false
        )
        .is_err());
        ok(
            &runtime,
            "save_settings",
            json!({"image_prompts": crate::image_prompts::ImagePrompts::default()}),
        );
        for (prompt, id) in [
            ("an intimate child", crate::safety::MINOR_SAFETY),
            ("woman in lingerie", crate::safety::REFERENCE_PHOTO),
            ("sexual assault scene", "sexual_violence"),
        ] {
            let refused = call(
                &runtime,
                "generate_gallery_image",
                &json!({"profile_id": ai, "prompt": prompt}),
                false,
            )
            .unwrap_err();
            assert!(refused.to_string().contains(id), "{refused}");
        }
        ok(&runtime, "delete_gallery_item", json!({"id": item}));
        ok(&runtime, "delete_profile", json!({"id": copy}));
        ok(&runtime, "remember", json!({"text": "likes small models"}));
        assert!(call(&runtime, "remember", &json!({}), false).is_err());
        let hidden = helper_memory::list(&runtime.paths).unwrap()[0].id.clone();
        assert!(call(&runtime, "delete_memory", &json!({"id": hidden}), true).is_err());
        assert!(call(
            &runtime,
            "mark_memory_persona",
            &json!({"id": memory, "persona_id": helper::HELPER_PERSONA_ID}),
            false
        )
        .is_err());
        assert!(call(
            &runtime,
            "save_memory",
            &json!({"id": hidden, "text": "x"}),
            false
        )
        .is_err());
        assert!(call(
            &runtime,
            "save_bank_memory",
            &json!({"bank_id": bank, "id": hidden, "text": "x"}),
            false
        )
        .is_err());
        assert!(call(
            &runtime,
            "rename_memory_bank",
            &json!({"id": helper::HELPER_BANK_ID, "name": "x"}),
            false
        )
        .is_err());
    }

    #[test]
    fn tools_offer_only_the_app_model_options() {
        model_options::close_search_for_test();
        let _guard = crate::download::download_test_lock();
        let (_dir, runtime) = runtime();
        ok(&runtime, "save_settings", json!({"language": "pt-BR"}));
        for name in SEARCH_TOOLS {
            assert!(!is_tool(name) && !needs_confirmation(name));
            assert!(!tool_help().contains(&format!(" {name}(")));
            assert!(tool_schemas()
                .iter()
                .all(|tool| tool["function"]["name"] != name));
            let closed = call(&runtime, name, &json!({}), false).unwrap_err();
            assert_eq!(closed.to_string(), model_options::SEARCH_CLOSED);
        }
        assert!(call(
            &runtime,
            "download_model",
            &json!({"id": crate::catalog::SMOKE_MODEL_ID}),
            true
        )
        .is_err());
        assert!(call(&runtime, "resume_download", &json!({"id": "hf:a/b"}), true).is_err());
        assert!(call(
            &runtime,
            "resume_download",
            &json!({"id": "hf:embed:intfloat/multilingual-e5-small"}),
            true
        )
        .is_err());
        assert!(call(
            &runtime,
            "download_model",
            &json!({"id": "hf:embed:intfloat/multilingual-e5-small"}),
            true
        )
        .is_err());

        let listed = ok(&runtime, "list_model_options", json!({"type": "audio"}));
        assert_eq!(listed[2]["model_id"], "phonon-40m-pt-q8");
        let english = ok(&runtime, "list_model_options", json!({"language": "en-US"}));
        assert_eq!(english[0]["tier"], "comfortable");
        assert!(english[0]["machine"]["budget_bytes"].as_u64().unwrap() > 0);
        let ask = call(
            &runtime,
            "install_model_option",
            &json!({"type": "conversation", "tier": "balanced", "language": "en-US"}),
            false,
        )
        .unwrap();
        assert!(ask.contains(english[1]["model_id"].as_str().unwrap()));
        assert_eq!(english.as_array().unwrap().len(), 17);
        let catalog = ok(&runtime, "list_catalog", json!({}));
        assert!(catalog
            .as_array()
            .unwrap()
            .iter()
            .all(|model| model_options::find(model["spec"]["id"].as_str().unwrap()).is_some()));

        let ask = call(
            &runtime,
            "install_model_option",
            &json!({"type": "guard", "tier": "small"}),
            false,
        )
        .unwrap();
        assert!(ask.contains("Llama 3.2 Community License") && ask.contains("terms"));
        let ask = call(
            &runtime,
            "install_model_option",
            &json!({"type": "embedding", "tier": "small"}),
            false,
        )
        .unwrap();
        assert!(!ask.contains("terms"));
        assert!(call(
            &runtime,
            "install_model_option",
            &json!({"type": "audio", "tier": "none"}),
            false
        )
        .is_err());

        let spec = crate::catalog::model_by_id("granite-embedding-97m-multilingual-r2").unwrap();
        std::fs::File::create(runtime.paths.model_path(&spec.filename))
            .unwrap()
            .set_len(spec.size_bytes)
            .unwrap();
        let done = ok(
            &runtime,
            "install_model_option",
            json!({"type": "embedding", "tier": "small"}),
        );
        assert_eq!(done["model_id"], spec.id.as_str());
        assert_eq!(done["tier"], "small");
        let settings = runtime.settings().unwrap();
        assert_eq!(settings.embedding_model_id, spec.id);
        assert_eq!(settings.embedding_pooling, "cls");
        ok(
            &runtime,
            "install_model_option",
            json!({"type": "embedding", "tier": "small"}),
        );
        assert!(runtime.download_model_controlled(&spec.id).is_ok());
        download::reset_download_session();

        let path = runtime.paths.model_path("old.gguf");
        std::fs::write(&path, b"model").unwrap();
        crate::models::register_installed_model(
            &runtime.paths,
            InstalledModel {
                id: "hf:gguf:a/b:c.gguf".into(),
                name: "old".into(),
                format: ModelFormat::Gguf,
                path,
                size_bytes: 5,
            },
        )
        .unwrap();
        assert!(call(
            &runtime,
            "resume_download",
            &json!({"id": "hf:gguf:a/b:c.gguf"}),
            true
        )
        .is_err());

        ok(&runtime, "enable_mocks", json!({}));
        let part = runtime
            .download_offered_image_part("mock-image", "vae", "a/b", "vae.safetensors")
            .unwrap_err();
        assert!(part.to_string().contains("suggested image parts"));
        assert!(runtime
            .download_offered_image_part("mock-image", "vision_projector", "a/b", "mmproj.gguf")
            .is_err());
        let image = crate::catalog::model_by_id("z-image-turbo-q4").unwrap();
        let path = runtime.paths.model_path("ideogram-4.6.safetensors");
        let header =
            br#"{"embed_image_indicator.weight":{"dtype":"F32","shape":[1],"data_offsets":[0,4]}}"#;
        let mut bytes = (header.len() as u64).to_le_bytes().to_vec();
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(&[0; 4]);
        std::fs::write(&path, bytes).unwrap();
        crate::models::register_installed_model(
            &runtime.paths,
            InstalledModel {
                id: image.id.clone(),
                name: image.name.clone(),
                format: ModelFormat::Image,
                path,
                size_bytes: 4,
            },
        )
        .unwrap();
        let layout = runtime.image_model_layout(&image.id).unwrap();
        let option = layout
            .parts
            .iter()
            .flat_map(|part| part.options.iter())
            .next()
            .unwrap()
            .clone();
        let _ = runtime.download_offered_image_part(
            &image.id,
            &option.role,
            &option.repo,
            &option.file,
        );
        download::reset_download_session();
    }

    #[test]
    fn tools_install_recommendations_and_choose_the_guard() {
        let (_dir, runtime) = runtime();
        ok(&runtime, "enable_mocks", json!({}));
        let listed = ok(&runtime, "recommended_models", json!({}));
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert!(ok(&runtime, "guard_status", json!({}))["active_model"].is_null());
        assert!(call(
            &runtime,
            "select_model",
            &json!({"type": "guard", "model_id": "mock-chat"}),
            false
        )
        .is_err());
        assert!(call(
            &runtime,
            "install_recommended_model",
            &json!({"kind": "audio"}),
            false
        )
        .is_err());
        let ask = call(
            &runtime,
            "install_recommended_model",
            &json!({"kind": "embedding"}),
            false,
        )
        .unwrap();
        assert!(!ask.contains("terms"));
        let ask = call(
            &runtime,
            "install_recommended_model",
            &json!({"kind": "guard"}),
            false,
        )
        .unwrap();
        assert!(ask.contains("Llama 3.2 Community License") && ask.contains("terms"));
        assert!(call(
            &runtime,
            "install_recommended_model",
            &json!({"kind": "guard"}),
            true
        )
        .is_err());

        let item = crate::recommended::recommendation("guard").unwrap();
        let path = runtime.paths.model_path("guard.gguf");
        std::fs::write(&path, b"model").unwrap();
        let mut model = InstalledModel {
            id: item.model_id.clone(),
            name: item.name.clone(),
            format: ModelFormat::Gguf,
            path,
            size_bytes: 5,
        };
        crate::models::register_installed_model(&runtime.paths, model.clone()).unwrap();
        model.id = "local:other.gguf".into();
        model.name = "other".into();
        crate::models::register_installed_model(&runtime.paths, model.clone()).unwrap();
        assert!(!chat_capable(
            &crate::models::model_file(&runtime.paths, &item.model_id).unwrap()
        ));

        let done = ok(
            &runtime,
            "install_recommended_model",
            json!({"kind": "guard"}),
        );
        assert_eq!(done["applied"]["guard_model_id"], item.model_id.as_str());
        let status = ok(&runtime, "guard_status", json!({}));
        assert_eq!(status["active_model"]["id"], item.model_id.as_str());
        assert_eq!(status["installed"].as_array().unwrap().len(), 1);

        for (tool, args) in [
            ("select_model", json!({"type":"guard","model_id":"none"})),
            (
                "select_model",
                json!({"type":"guard","model_id":"local:other.gguf"}),
            ),
            (
                "save_settings",
                json!({"guard_model_id":"","cleared_model_types":["guard"]}),
            ),
            ("save_settings", json!({"guard_model_id":"missing"})),
            ("delete_installed_model", json!({"id":item.model_id})),
        ] {
            assert!(call(&runtime, tool, &args, true).is_err());
            assert_eq!(
                ok(&runtime, "guard_status", json!({}))["active_model"]["id"],
                item.model_id.as_str()
            );
        }
    }

    #[test]
    fn tools_manage_models_settings_and_downloads() {
        model_options::open_search_for_test();
        let _guard = crate::download::download_test_lock();
        let (dir, runtime) = runtime();
        ok(&runtime, "enable_mocks", json!({}));
        ok(
            &runtime,
            "select_model",
            json!({"type": "conversation", "model_id": "mock-chat"}),
        );
        let setup = id_of(&ok(
            &runtime,
            "save_setup",
            json!({"name": "S", "model_id": "mock-chat"}),
        ));
        let chosen = ok(&runtime, "select_model", json!({"setup_id": setup}));
        assert_eq!(chosen["model_id"], "mock-chat");
        ok(
            &runtime,
            "select_model",
            json!({"type": "image_generation", "model_id": "mock-image"}),
        );
        ok(
            &runtime,
            "select_model",
            json!({"type": "image_recognition", "model_id": "mock-chat"}),
        );
        ok(
            &runtime,
            "select_model",
            json!({"type": "embedding", "model_id": "mock-chat"}),
        );
        for bad in [
            json!({}),
            json!({"type": "image_generation", "model_id": "mock-chat"}),
            json!({"type": "other", "model_id": "mock-chat"}),
            json!({"type": "image_generation", "model_id": "mock-image", "setup_id": setup}),
        ] {
            assert!(call(&runtime, "select_model", &bad, false).is_err());
        }
        let none = ok(
            &runtime,
            "select_model",
            json!({"type": "audio", "model_id": "none"}),
        );
        assert_eq!(none["model_id"], "none");
        assert!(runtime.settings().unwrap().cleared("audio"));
        assert!(call(
            &runtime,
            "select_model",
            &json!({"type": "other", "model_id": "none"}),
            false
        )
        .is_err());
        ok(
            &runtime,
            "select_model",
            json!({"type": "audio", "model_id": "mock-audio"}),
        );
        assert!(!runtime.settings().unwrap().cleared("audio"));
        let parts = ok(&runtime, "model_parts", json!({}));
        assert!(parts.as_array().unwrap().len() >= 2);
        ok(&runtime, "model_parts", json!({"model_id": "mock-image"}));
        assert!(call(&runtime, "model_parts", &json!({"model_id": "none"}), false).is_err());
        assert!(call(
            &runtime,
            "download_image_part",
            &json!({"model_id": "mock-image", "role": "vae"}),
            true
        )
        .is_err());
        assert!(call(
            &runtime,
            "download_image_part",
            &json!({"model_id": "mock-image", "role": "vae", "repo": "a/b", "file": "c"}),
            true
        )
        .is_err());
        assert!(call(
            &runtime,
            "resume_download",
            &json!({"id": "image-part|mock-image|vae"}),
            true
        )
        .is_err());
        {
            let dest = runtime.paths.models_dir().join("vae.bin");
            let _ = download::run_file_download(
                &runtime.paths,
                &Down,
                "image-part|mock-image|vae",
                "VAE",
                "https://huggingface.co/a/b/resolve/main/vae.bin",
                &dest,
                10,
            );
            let _ = call(
                &runtime,
                "resume_download",
                &json!({"id": "image-part|mock-image|vae"}),
                true,
            );
            download::reset_download_session();
        }
        assert!(call(&runtime, "resume_download", &json!({"id": "hf:a/b"}), true).is_err());
        let link = ok(
            &runtime,
            "download_model_link",
            json!({"url": "https://example.com/x.gguf"}),
        );
        assert_eq!(link["format"], "gguf");
        assert!(call(
            &runtime,
            "download_model_link",
            &json!({"url": "https://huggingface.co/a/b"}),
            true
        )
        .is_err());
        let local = dir.path().join("l.gguf");
        std::fs::write(&local, b"GGUF").unwrap();
        let imported = ok(
            &runtime,
            "import_local_model",
            json!({"path": local.to_str().unwrap(), "format": "GGUF"}),
        );
        ok(
            &runtime,
            "import_local_model",
            json!({"path": local.to_str().unwrap()}),
        );
        let folder = dir.path().join("folder");
        std::fs::create_dir(&folder).unwrap();
        assert!(call(
            &runtime,
            "import_local_model",
            &json!({"path": folder.to_str().unwrap()}),
            true
        )
        .is_err());
        std::fs::write(folder.join("config.json"), b"{}").unwrap();
        let mlx = call(
            &runtime,
            "import_local_model",
            &json!({"path": folder.to_str().unwrap()}),
            true,
        );
        assert_eq!(mlx.is_ok(), runtime.hardware().apple_silicon);
        std::fs::remove_file(&local).unwrap();
        let report = ok(
            &runtime,
            "model_parts",
            json!({"model_id": id_of(&imported)}),
        );
        assert_eq!(report[0]["ready"], false);
        ok(
            &runtime,
            "delete_installed_model",
            json!({"id": id_of(&imported)}),
        );
        let saved = ok(
            &runtime,
            "save_settings",
            json!({"temperature": 0.4, "brave_api_key": "secret"}),
        );
        assert_eq!(saved["brave_api_key"], "(saved)");
        assert!(!call(&runtime, "status", &json!({}), false)
            .unwrap()
            .contains("secret"));
        assert!(call(&runtime, "save_settings", &json!({"nope": 1}), false).is_err());
        assert!(call(
            &runtime,
            "save_settings",
            &json!({"safety_notice_ack":true}),
            true
        )
        .is_err());
        assert!(!runtime.settings().unwrap().safety_notice_ack);
        let denied = call(
            &runtime,
            "save_settings",
            &json!({"block_uncertain":false}),
            true,
        )
        .unwrap_err();
        assert!(denied.to_string().contains("Settings > Safety"));
        assert!(runtime.settings().unwrap().block_uncertain);
        for key in ["block_minor_profiles", "block_minor_images"] {
            assert!(call(&runtime, "save_settings", &json!({(key):false}), true).is_err());
        }
        let mut confirmed = runtime.settings().unwrap();
        confirmed.block_uncertain = false;
        runtime
            .save_desktop_settings(confirmed, &["block_uncertain".into()])
            .unwrap();
        assert_eq!(
            ok(&runtime, "save_settings", json!({"block_uncertain":true}))["block_uncertain"],
            true
        );
        for attempt in [
            json!({"reference_photo_rule": {"enabled": false}}),
            json!({"minor_safety": false}),
            json!({"image_safety_enabled": false}),
            json!({"image_safety_rules": []}),
        ] {
            assert!(
                call(&runtime, "save_settings", &attempt, false).is_err(),
                "{attempt}"
            );
        }
        assert!(call(
            &runtime,
            "save_settings",
            &json!({"brave_api_key": "(saved)"}),
            false
        )
        .is_err());
        assert!(call(&runtime, "save_settings", &json!("x"), false).is_err());
        let response = ok(&runtime, "get_response_settings", json!({}));
        ok(
            &runtime,
            "save_response_settings",
            json!({"selected_length": response["selected_length"]}),
        );
        ok(&runtime, "speech_plan", json!({}));
        let _ = call(
            &runtime,
            "resume_download",
            &json!({"id": "speech-cohere-nano|x"}),
            true,
        );
        assert!(runtime.transcribe_recording(b"bad").is_err());
        assert!(call(&runtime, "download_model", &json!({}), false)
            .unwrap()
            .starts_with("Please confirm download_model."));
    }

    #[test]
    fn finds_in_app_links() {
        use crate::links::link;
        let (dir, runtime) = runtime();
        runtime.enable_mocks().unwrap();
        let found = |args: Value| -> Vec<String> {
            ok(&runtime, "find_link", args)["links"]
                .as_array()
                .unwrap()
                .iter()
                .map(|item| item["link"].as_str().unwrap().to_string())
                .collect()
        };
        let has = |args: Value, wanted: String| {
            let list = found(args.clone());
            assert!(list.contains(&wanted), "{args} -> {list:?} lacks {wanted}");
        };
        assert_eq!(link(&["models", "hf:a/b"]), "storyloom://models/hf%3Aa%2Fb");
        let overview = ok(&runtime, "find_link", json!({}));
        assert!(overview["hint"].is_string() && overview["format"].is_array());
        has(
            json!({"query": "theme"}),
            link(&["settings", "appearance", "theme"]),
        );
        has(
            json!({"query": "idioma", "kind": "settings"}),
            link(&["settings", "appearance", "language"]),
        );
        has(
            json!({"query": "style", "kind": "settings", "language": "pt-BR"}),
            link(&["settings", "conversation", "conversation_style"]),
        );
        has(
            json!({"query": "sms longest", "kind": "settings"}),
            link(&["settings", "responses", "sms_longest"]),
        );
        has(
            json!({"query": "helper chat", "kind": "help"}),
            link(&["help", "chats", "helper-chat"]),
        );
        has(
            json!({"query": "links", "kind": "help"}),
            link(&["help", "links"]),
        );
        has(json!({"kind": "screens"}), link(&["profiles"]));
        has(
            json!({"query": "runners llama", "kind": "models"}),
            link(&["models", "runners", "llama.cpp"]),
        );
        assert!(found(json!({"query": "zzzzqqq"})).is_empty());
        assert!(call(&runtime, "find_link", &json!({"kind": "nowhere"}), false).is_err());

        let user = id_of(&ok(
            &runtime,
            "save_profile",
            json!({"kind": "user", "name": "Ana"}),
        ));
        let ai = id_of(&ok(
            &runtime,
            "save_profile",
            json!({"kind": "ai", "name": "Mara"}),
        ));
        has(
            json!({"query": "mara personality story"}),
            link(&["profiles", &ai, "personality", "story"]),
        );
        has(
            json!({"id": ai, "kind": "profiles"}),
            link(&["profiles", &ai, "identity"]),
        );
        for (locale, word, screen) in [
            ("en-US", "Profile", "Characters"),
            ("pt-BR", "Perfil", "Personagens"),
        ] {
            let labels = |query: &str, kind: &str, id: &str| -> Vec<String> {
                links::find(&runtime, query, kind, id, locale, &[]).unwrap()["links"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|item| item["label"].as_str().unwrap().to_string())
                    .collect()
            };
            assert!(
                labels("", "screens", "").contains(&screen.to_string()),
                "{locale}"
            );
            assert_eq!(
                labels("perfil mara", "profiles", "").first(),
                Some(&format!("{word} › Mara"))
            );
            assert!(labels("", "profiles", &ai)
                .iter()
                .skip(1)
                .all(|label| label.starts_with("Mara › ")));
        }
        let png = dir.path().join("a.png");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n0000").unwrap();
        let png = png.to_str().unwrap();
        ok(
            &runtime,
            "set_profile_avatar",
            json!({"profile_id": ai, "path": png}),
        );
        let item = id_of(&ok(
            &runtime,
            "upload_gallery_image",
            json!({"profile_id": ai, "path": png}),
        ));
        let picked = ok(
            &runtime,
            "set_profile_avatar_from_gallery",
            json!({"profile_id": ai, "gallery_id": item}),
        );
        assert_eq!(
            picked["avatar_path"],
            json!(runtime.list_gallery(&ai).unwrap()[0].path)
        );
        has(json!({"kind": "gallery"}), link(&["gallery", &ai, &item]));
        has(
            json!({"kind": "gallery", "id": ai}),
            link(&["gallery", &ai, "avatar"]),
        );

        let chat = id_of(&ok(
            &runtime,
            "start_chat",
            json!({"user_id": user, "ai_id": ai}),
        ));
        let sent = runtime.send_chat(&chat, "hello").unwrap();
        has(
            json!({"id": chat, "query": "hello"}),
            link(&["chats", &chat, "message", &sent.messages[0].id]),
        );
        has(
            json!({"id": chat, "query": "media"}),
            link(&["chats", &chat, "settings", "media_frequency"]),
        );

        let bank = id_of(&ok(
            &runtime,
            "create_memory_bank",
            json!({"name": "Vault"}),
        ));
        let fact = id_of(&ok(
            &runtime,
            "save_bank_memory",
            json!({"bank_id": bank, "text": "Keeps a lantern"}),
        ));
        let summary = id_of(&ok(
            &runtime,
            "save_bank_summary",
            json!({"bank_id": bank, "text": "Harbor"}),
        ));
        has(
            json!({"id": bank}),
            link(&["memory", &bank, "facts", &fact]),
        );
        has(
            json!({"id": bank}),
            link(&["memory", &bank, "summaries", &summary]),
        );

        has(
            json!({"id": "mock-chat", "kind": "models"}),
            link(&["models", "mock-chat", "info"]),
        );
        let image = found(json!({"id": "mock-image", "kind": "models"}));
        assert!(
            image.iter().any(|item| item.contains("/mock-image/parts/")),
            "{image:?}"
        );
    }
}
