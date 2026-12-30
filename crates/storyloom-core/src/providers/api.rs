//! OpenAI-compatible chat requests to API providers.

use std::io::{BufRead, BufReader};
use std::sync::mpsc;

use reqwest::blocking::{Client, RequestBuilder};
use serde_json::{json, Value};

use super::wallet::Wallet;
use super::{
    cli_token, client, connection, count, endpoint, failure, has, http_error, identity, lock, now,
    oauth, post_json, preset, read_json, save_connection, saved_env, text, ChoiceModel, Connection,
    Job, Lines, Next, Preset, Reply, API,
};
use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::tool_chat::StreamCollector;

struct Session {
    preset: &'static Preset,
    connection: Connection,
    http: Client,
}

impl Session {
    fn open(
        paths: &AppPaths,
        preset: &'static Preset,
        timeout: Option<u64>,
        stale: Option<&str>,
    ) -> Result<Self> {
        let _renewing = lock(&oauth::RENEWING);
        let mut saved = connection(paths, preset.id)?;
        if oauth::renewable(&saved) {
            let refused = stale.is_some_and(|token| token == saved.access_token);
            let expiring = saved.access_token.is_empty()
                || (saved.expires_at > 0 && saved.expires_at <= now() + 60);
            if refused || expiring {
                oauth::renew(paths, preset, &mut saved)?;
                save_connection(paths, preset.id, saved.clone())?;
            }
        }
        let http = client(identity(&saved)?, timeout)?;
        Ok(Self {
            preset,
            connection: saved,
            http,
        })
    }

    fn base(&self) -> &str {
        match (self.preset.id, self.connection.method.as_str()) {
            ("custom", _) => &self.connection.base_url,
            ("openai", "x509" | "mtls") => "https://mtls.api.openai.com/v1",
            _ => self.preset.base_url,
        }
    }

    fn bearer(&self, paths: &AppPaths) -> Result<String> {
        let saved = &self.connection;
        match saved.method.as_str() {
            "api_key" | "mtls" => Ok(saved.get("api_key").to_string()),
            "environment" => {
                let name = self.preset.variable(saved);
                saved_env(paths, &name).ok_or_else(|| {
                    Error::msg(format!("the {name} environment variable is not set"))
                })
            }
            "hf_cli" => cli_token(paths),
            _ => Ok(saved.access_token.clone()),
        }
    }

    /// Builds a request and returns the secret to hide from its errors.
    fn authorize(
        &self,
        paths: &AppPaths,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(RequestBuilder, String)> {
        let address = if path.starts_with("https://") {
            path.to_string()
        } else {
            format!("{}{path}", self.base())
        };
        let url = endpoint(paths, &address)?;
        let request = match body {
            Some(body) => post_json(&self.http, &url, body),
            None => self.http.get(&url),
        };
        let saved = &self.connection;
        Ok(match saved.method.as_str() {
            "none" | "certificate" => (request, String::new()),
            "header" => {
                let value = saved.get("api_key").to_string();
                (request.header(saved.get("header_name"), &value), value)
            }
            method @ ("x402_base" | "x402_solana") => {
                let proof = Wallet::read(method, saved.get("wallet_key"))?.proof(&address)?;
                (request.header("SIGN-IN-WITH-X", &proof), proof)
            }
            _ => {
                let token = self.bearer(paths)?;
                (
                    request.header("Authorization", format!("Bearer {token}")),
                    token,
                )
            }
        })
    }

    fn plan(&self) -> bool {
        self.preset.id == "openai" && self.connection.method == "oauth"
    }
}

/// Sends one request with the provider's saved sign-in. Chat, image, and guard
/// calls can each use their own path and body while sharing these credentials.
pub fn call(paths: &AppPaths, provider: &str, path: &str, body: Option<&Value>) -> Result<Value> {
    signed(paths, preset(provider)?, path, body).map(|(answer, _)| answer)
}

fn signed(
    paths: &AppPaths,
    preset: &'static Preset,
    path: &str,
    body: Option<&Value>,
) -> Result<(Value, bool)> {
    let fetch = |session: &Session| {
        let (request, secret) = session.authorize(paths, path, body)?;
        read_json(request, &[&secret])
    };
    let mut session = Session::open(paths, preset, Some(30), None)?;
    let mut answer = fetch(&session);
    if let Err(error) = &answer {
        if oauth::renewable(&session.connection) && error.to_string().starts_with("HTTP 401") {
            session = Session::open(
                paths,
                preset,
                Some(30),
                Some(&session.connection.access_token),
            )?;
            answer = fetch(&session);
        }
    }
    Ok((answer?, session.plan()))
}

/// Sends one signed request and returns the raw answer, such as audio bytes.
pub(crate) fn fetch(
    paths: &AppPaths,
    preset: &'static Preset,
    path: &str,
    body: Option<&Value>,
    timeout: u64,
) -> Result<Vec<u8>> {
    let send = |session: &Session| {
        let (request, secret) = session.authorize(paths, path, body)?;
        read_bytes(request, &[&secret])
    };
    let mut session = Session::open(paths, preset, Some(timeout), None)?;
    let mut answer = send(&session);
    if let Err(error) = &answer {
        if oauth::renewable(&session.connection) && error.to_string().starts_with("HTTP 401") {
            session = Session::open(
                paths,
                preset,
                Some(timeout),
                Some(&session.connection.access_token),
            )?;
            answer = send(&session);
        }
    }
    answer
}

pub(crate) fn read_bytes(request: RequestBuilder, secrets: &[&str]) -> Result<Vec<u8>> {
    let response = request.send().map_err(http_error)?;
    let status = response.status().as_u16();
    let body = response.bytes().map_err(http_error)?.to_vec();
    if !(200..300).contains(&status) {
        return Err(failure(status, &String::from_utf8_lossy(&body), secrets));
    }
    Ok(body)
}

pub(crate) fn fetch_json(
    paths: &AppPaths,
    preset: &'static Preset,
    path: &str,
    body: Option<&Value>,
    timeout: u64,
) -> Result<Value> {
    let bytes = fetch(paths, preset, path, body, timeout)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| Error::msg("the provider sent an answer that is not JSON"))
}

/// Fetches several answers at once with one sign-in. A failed answer is left empty.
pub(crate) fn fetch_each(
    paths: &AppPaths,
    preset: &'static Preset,
    wanted: &[&str],
    timeout: u64,
) -> Vec<Option<Value>> {
    let Ok(session) = Session::open(paths, preset, Some(timeout), None) else {
        return Vec::new();
    };
    let session = &session;
    let size = wanted.len().div_ceil(12).max(1);
    std::thread::scope(|scope| {
        let running: Vec<_> = wanted
            .chunks(size)
            .map(|chunk| {
                scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|path| {
                            let (request, secret) = session.authorize(paths, path, None).ok()?;
                            read_json(request, &[&secret]).ok()
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        running
            .into_iter()
            .flat_map(|thread| thread.join().unwrap_or_default())
            .collect()
    })
}

pub(crate) fn listing(answer: &Value) -> Result<&Vec<Value>> {
    [answer, &answer["data"], &answer["models"]]
        .into_iter()
        .find_map(Value::as_array)
        .ok_or_else(|| Error::msg("the provider did not list any models"))
}

pub fn list_models(paths: &AppPaths, provider: &str) -> Result<Vec<ChoiceModel>> {
    let preset = preset(provider)?;
    let path = match preset.id {
        "venice" => "/models?type=text",
        "nanogpt" => "/models?detailed=true",
        _ => "/models",
    };
    let (answer, plan) = signed(paths, preset, path, None)?;
    let items = listing(&answer)?;
    let mut models: Vec<ChoiceModel> = items
        .iter()
        .filter_map(|item| choice(preset, item))
        .collect();
    super::details::drop_shared_date(&mut models);
    if !plan {
        models.sort_by_key(|model| model.name.to_lowercase());
    }
    Ok(models)
}

const NOT_CHAT: &[&str] = &[
    "embed",
    "whisper",
    "tts",
    "dall-e",
    "moderation",
    "transcribe",
    "realtime",
    "-audio",
    "gpt-image",
    "sora",
    "davinci",
    "babbage",
    "rerank",
    "guard",
    "stable-diffusion",
    "flux",
    "orpheus",
    "playai",
    "-image",
    "computer-use",
];

pub(crate) fn flag(item: &Value, path: &str) -> Option<bool> {
    item.pointer(path).and_then(Value::as_bool)
}

pub(crate) fn choice(preset: &Preset, item: &Value) -> Option<ChoiceModel> {
    if let Some(slug) = item.get("slug").and_then(Value::as_str) {
        let visibility = text(item, "/visibility");
        if !visibility.is_empty() && visibility != "list" {
            return None;
        }
        let mut model = ChoiceModel::new(API, preset.id, slug, text(item, "/display_name"));
        model.vision = has(item, "/input_modalities", "image").unwrap_or(true);
        model.context =
            count(item, "/context_window").or_else(|| count(item, "/max_context_window"));
        model.details = super::details::Details::listed(preset.id, slug, item);
        return Some(model);
    }
    let id = item
        .get("id")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())?;
    let kind = text(item, "/type");
    if !kind.is_empty() && !matches!(kind, "chat" | "text" | "language" | "model" | "code") {
        return None;
    }
    if flag(item, "/available") == Some(false)
        || flag(item, "/active") == Some(false)
        || flag(item, "/model_spec/offline") == Some(true)
        || flag(item, "/model_spec/capabilities/supportsE2EE") == Some(true)
        || has(item, "/architecture/output_modalities", "text") == Some(false)
    {
        return None;
    }
    let lower = id.to_lowercase();
    if matches!(preset.id, "openai" | "groq" | "together" | "custom")
        && item.get("architecture").is_none()
        && NOT_CHAT.iter().any(|word| lower.contains(word))
    {
        return None;
    }
    if preset.id == "openai" && (lower.contains("codex") || lower.contains("instruct")) {
        return None;
    }
    let name = ["/name", "/display_name", "/model_spec/name"]
        .iter()
        .map(|path| text(item, path))
        .find(|name| !name.is_empty())
        .unwrap_or(id);
    let mut model = ChoiceModel::new(API, preset.id, id, name);
    model.vision = has(item, "/architecture/input_modalities", "image")
        .or_else(|| has(item, "/input_modalities", "image"))
        .or_else(|| flag(item, "/capabilities/vision"))
        .or_else(|| flag(item, "/model_spec/capabilities/supportsVision"))
        .unwrap_or_else(|| guesses_vision(preset.id, &lower));
    model.context = [
        "/context_length",
        "/context_window",
        "/max_context_length",
        "/top_provider/context_length",
    ]
    .iter()
    .find_map(|path| count(item, path))
    .or_else(|| {
        item.get("providers")?
            .as_array()?
            .iter()
            .filter_map(|provider| count(provider, "/context_length"))
            .max()
    });
    if preset.id == "openrouter" {
        model.price = super::pricing::listed(item, "");
    }
    model.details = super::details::Details::listed(preset.id, id, item);
    Some(model)
}

/// Providers whose model lists leave out image support.
fn guesses_vision(provider: &str, id: &str) -> bool {
    let any = |words: &[&str]| words.iter().any(|word| id.contains(word));
    if any(&[
        "vision",
        "-vl",
        "vl-",
        "llava",
        "pixtral",
        "gemma-3",
        "gemma-4",
        "llama-4",
        "llama4",
        "multimodal",
    ]) {
        return true;
    }
    provider == "openai"
        && !any(&["gpt-3.5", "o1-mini", "o3-mini", "gpt-oss"])
        && (id.starts_with("gpt-")
            || id.starts_with("chatgpt-")
            || id.starts_with("o1")
            || id.starts_with("o3")
            || id.starts_with("o4"))
}

fn chat_messages(job: &Job) -> Vec<Value> {
    if let Some(chat) = job.tools {
        return chat
            .messages
            .iter()
            .cloned()
            .map(|mut message| {
                if text(&message, "/role") == "tool" {
                    if let Some(object) = message.as_object_mut() {
                        object.remove("name");
                    }
                }
                message
            })
            .collect();
    }
    let last = job.turns.len().saturating_sub(1);
    job.turns
        .iter()
        .enumerate()
        .map(|(index, turn)| match &job.image {
            Some(image) if index == last => json!({
                "role": "user",
                "content": [
                    { "type": "text", "text": turn.content },
                    { "type": "image_url", "image_url": { "url": image.data_url() } },
                ],
            }),
            _ => json!({ "role": turn.role, "content": turn.content }),
        })
        .collect()
}

pub(crate) fn chat_body(preset: &Preset, job: &Job) -> Value {
    let settings = job.settings;
    let mut body = json!({
        "model": job.model,
        "messages": chat_messages(job),
        "stream": true,
        "temperature": round(settings.temperature),
        "top_p": round(settings.top_p),
    });
    body[preset.tokens_field] = json!(settings.max_tokens);
    if preset.top_k && settings.top_k > 0 {
        body["top_k"] = json!(settings.top_k);
    }
    if preset.id == "venice" {
        body["venice_parameters"] = json!({ "include_venice_system_prompt": false });
    }
    if let Some(chat) = job.tools.filter(|chat| !chat.tools.is_empty()) {
        body["tools"] = json!(chat.tools);
        body["tool_choice"] = json!("auto");
    }
    body
}

fn round(value: f32) -> f64 {
    (f64::from(value) * 1000.0).round() / 1000.0
}

fn responses_body(job: &Job) -> Value {
    let turns: Vec<_> = job.chat().collect();
    let last = turns.len().saturating_sub(1);
    let input: Vec<Value> = turns
        .iter()
        .enumerate()
        .map(|(index, turn)| match &job.image {
            Some(image) if index == last => json!({
                "role": "user",
                "content": [
                    { "type": "input_text", "text": turn.content },
                    { "type": "input_image", "image_url": image.data_url() },
                ],
            }),
            _ => json!({ "role": turn.role, "content": turn.content }),
        })
        .collect();
    let mut body = json!({ "model": job.model, "input": input, "store": false, "stream": true });
    let system = job.system();
    if !system.is_empty() {
        body["instructions"] = json!(system);
    }
    body
}

enum Event {
    Refused(u16, String),
    Line(String),
    Failed(Error),
}

fn stream(request: RequestBuilder) -> Lines<Event> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let response = match request.send() {
            Ok(response) => response,
            Err(error) => {
                let _ = sender.send(Event::Failed(http_error(error)));
                return;
            }
        };
        let status = response.status().as_u16();
        if !(200..300).contains(&status) {
            let _ = sender.send(Event::Refused(status, response.text().unwrap_or_default()));
            return;
        }
        for line in BufReader::new(response).lines() {
            let event = line.map_or_else(|error| Event::Failed(error.into()), Event::Line);
            let failed = matches!(event, Event::Failed(_));
            if sender.send(event).is_err() || failed {
                return;
            }
        }
    });
    Lines::new(receiver)
}

pub(crate) fn generate(
    paths: &AppPaths,
    preset: &'static Preset,
    job: &Job,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let mut session = Session::open(paths, preset, None, None)?;
    let plan = session.plan();
    let path = if plan {
        "/responses"
    } else {
        "/chat/completions"
    };
    let mut body = if plan {
        responses_body(job)
    } else {
        chat_body(preset, job)
    };
    if preset.id == "venice" && super::registry::venice_prompt(paths) {
        body["venice_parameters"]["include_venice_system_prompt"] = json!(true);
    }
    let mut renewed = false;
    let mut simpler = false;
    'attempts: loop {
        let (request, secret) = session.authorize(paths, path, Some(&body))?;
        let events = stream(request);
        let mut reply = Reply::default();
        let mut collector = StreamCollector::default();
        let mut completed = false;
        let mut plain = String::new();
        loop {
            let line = match events.next(job.cancel) {
                Next::Stopped => {
                    reply.stopped = true;
                    return Ok(reply);
                }
                Next::End => break,
                Next::Item(Event::Failed(error)) => return Err(error),
                Next::Item(Event::Refused(401, _))
                    if !renewed && oauth::renewable(&session.connection) =>
                {
                    renewed = true;
                    session = Session::open(paths, preset, None, Some(&secret))?;
                    continue 'attempts;
                }
                // Some models refuse sampling controls or tools.
                Next::Item(Event::Refused(400 | 422, message)) if !plan && !simpler => {
                    simpler = true;
                    let fallback = job.tools.is_some() && message.to_lowercase().contains("tool");
                    if let Some(object) = body.as_object_mut() {
                        for key in ["temperature", "top_p", "top_k"] {
                            object.remove(key);
                        }
                        if fallback {
                            object.remove("tools");
                            object.remove("tool_choice");
                            object.insert(
                                "messages".into(),
                                json!([{ "role": "user", "content": job.transcript() }]),
                            );
                        }
                    }
                    continue 'attempts;
                }
                Next::Item(Event::Refused(status, message)) => {
                    return Err(failure(status, &message, &[&secret]))
                }
                Next::Item(Event::Line(line)) => line,
            };
            let Some(payload) = line.trim().strip_prefix("data:") else {
                plain.push_str(&line);
                continue;
            };
            let payload = payload.trim();
            if payload == "[DONE]" {
                break;
            }
            let Ok(event) = serde_json::from_str::<Value>(payload) else {
                continue;
            };
            if event.get("error").is_some_and(|error| !error.is_null()) {
                return Err(failure(500, payload, &[&secret]));
            }
            let chunk = if plan {
                match text(&event, "/type") {
                    "response.output_text.delta" => text(&event, "/delta"),
                    "response.completed" => {
                        completed = true;
                        break;
                    }
                    "response.failed" | "response.incomplete" | "error" => {
                        let code = [
                            "/response/error/code",
                            "/code",
                            "/response/incomplete_details/reason",
                        ]
                        .iter()
                        .map(|path| text(&event, path))
                        .find(|code| !code.is_empty())
                        .unwrap_or("unknown error");
                        return Err(Error::msg(format!("ChatGPT stopped the reply: {code}")));
                    }
                    _ => "",
                }
            } else {
                collector.feed(&line);
                text(&event, "/choices/0/delta/content")
            };
            if !chunk.is_empty() {
                reply.text.push_str(chunk);
                on_chunk(chunk)?;
            }
        }
        if plan {
            if !completed {
                return Err(Error::msg("the reply ended before it finished"));
            }
            return Ok(reply);
        }
        if reply.text.is_empty() && !plain.trim().is_empty() {
            // Servers that ignore streaming answer with one JSON object.
            if let Ok(answer) = serde_json::from_str::<Value>(&plain) {
                let message = answer
                    .pointer("/choices/0/message")
                    .cloned()
                    .unwrap_or(Value::Null);
                let chunk = text(&message, "/content").to_string();
                collector.feed(&format!(
                    "data: {}",
                    json!({ "choices": [{ "delta": message }] })
                ));
                if !chunk.is_empty() {
                    on_chunk(&chunk)?;
                    reply.text = chunk;
                }
            }
        }
        if job.tools.is_some() {
            let parsed = collector.finish();
            reply.text = parsed.content;
            reply.calls = Some(parsed.calls);
        }
        return Ok(reply);
    }
}
