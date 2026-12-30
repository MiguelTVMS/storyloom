//! Lets tools on this computer use the app's MCP controls when the user allows it.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::thread::JoinHandle;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::Runtime;
use crate::error::{Error, Result};
use crate::fetch::HttpDownloader;
use crate::hardware::SystemProbe;
use crate::i18n;
use crate::mcp;
use crate::network::channel;
use crate::paths::AppPaths;
use crate::runners::StdProcessRunner;
use crate::settings::Settings;

pub const DEFAULT_PORT: u16 = 47_652;
pub const SERVER_NAME: &str = "storyloom";
const ENDPOINT: &str = "/mcp";
const HEADER_LIMIT: u64 = 16 * 1024;
const BODY_LIMIT: usize = 4 * 1024 * 1024;
const MAX_CONNECTIONS: usize = 32;
const READ_TIMEOUT: Duration = Duration::from_secs(15);
const ASKED_FIRST: &str = ". The app asks the user to confirm.";
const PROTOCOLS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const INSTRUCTIONS: &str = "Controls for Storyloom. Tools that download, delete, or change access \
do nothing until you call them again with confirm set to true. Ask the user before confirming.";

type Factory = Arc<dyn Fn() -> Runtime + Send + Sync>;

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
    token: String,
    #[serde(default)]
    port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum McpAccessAction {
    Read,
    Enable { enabled: bool },
    NewToken,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct McpAccessView {
    pub enabled: bool,
    pub running: bool,
    pub name: String,
    pub url: String,
    pub token: String,
}

struct Server {
    port: u16,
    token: Mutex<String>,
    factory: Factory,
    running: AtomicBool,
    connections: AtomicUsize,
    accepting: Mutex<Option<JoinHandle<()>>>,
}

#[derive(Default)]
struct Registry {
    servers: HashMap<PathBuf, Arc<Server>>,
}

static REGISTRY: OnceLock<Mutex<Registry>> = OnceLock::new();

fn registry() -> MutexGuard<'static, Registry> {
    lock(REGISTRY.get_or_init(|| Mutex::new(Registry::default())))
}

fn store_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("mcp-access.json")
}

fn read_store(paths: &AppPaths) -> Result<Stored> {
    match std::fs::read_to_string(store_path(paths)) {
        Ok(text) => Ok(serde_json::from_str(&text)?),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Stored::default()),
        Err(error) => Err(error.into()),
    }
}

fn write_store(paths: &AppPaths, stored: &Stored) -> Result<()> {
    std::fs::create_dir_all(&paths.home)?;
    let partial = paths.home.join("mcp-access.json.partial");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&partial)?;
    file.write_all(&serde_json::to_vec_pretty(stored)?)?;
    drop(file);
    std::fs::rename(partial, store_path(paths))?;
    Ok(())
}

fn new_token() -> Result<String> {
    Ok(channel::random()?[..16]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn default_factory(paths: &AppPaths) -> Factory {
    let paths = paths.clone();
    Arc::new(move || {
        Runtime::with_parts(
            paths.clone(),
            Box::new(SystemProbe),
            Box::new(HttpDownloader),
            Box::new(StdProcessRunner),
        )
    })
}

fn bind(port: u16) -> std::io::Result<TcpListener> {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port))
        .or_else(|_| TcpListener::bind((Ipv4Addr::LOCALHOST, 0)))
}

impl Registry {
    fn open(&mut self, paths: &AppPaths, stored: &mut Stored, factory: Factory) -> Result<()> {
        if self.servers.contains_key(&paths.home) {
            return write_store(paths, stored);
        }
        if stored.token.is_empty() {
            stored.token = new_token()?;
        }
        let wanted = if stored.port == 0 {
            DEFAULT_PORT
        } else {
            stored.port
        };
        let listener = bind(wanted)?;
        let port = listener.local_addr()?.port();
        if stored.port == 0 {
            stored.port = port;
        }
        write_store(paths, stored)?;
        let server = Arc::new(Server {
            port,
            token: Mutex::new(stored.token.clone()),
            factory,
            running: AtomicBool::new(true),
            connections: AtomicUsize::new(0),
            accepting: Mutex::new(None),
        });
        let accepting = server.clone();
        *lock(&server.accepting) = Some(std::thread::spawn(move || accepting.accept(listener)));
        self.servers.insert(paths.home.clone(), server);
        Ok(())
    }

    fn stop(&mut self, home: &PathBuf) {
        if let Some(server) = self.servers.remove(home) {
            server.close();
        }
    }

    fn view(&self, paths: &AppPaths, stored: Stored) -> McpAccessView {
        let server = self.servers.get(&paths.home);
        let port = match server {
            Some(server) => server.port,
            None if stored.port == 0 => DEFAULT_PORT,
            None => stored.port,
        };
        McpAccessView {
            enabled: stored.enabled,
            running: server.is_some(),
            name: SERVER_NAME.into(),
            url: if stored.enabled {
                format!("http://127.0.0.1:{port}{ENDPOINT}")
            } else {
                String::new()
            },
            token: if stored.enabled {
                stored.token
            } else {
                String::new()
            },
        }
    }
}

/// Opens the MCP server at app launch when the user left access on.
pub fn resume(paths: &AppPaths) -> Result<()> {
    let mut all = registry();
    let mut stored = read_store(paths)?;
    if !stored.enabled {
        return Ok(());
    }
    all.open(paths, &mut stored, default_factory(paths))
}

pub fn act(paths: &AppPaths, action: McpAccessAction) -> Result<McpAccessView> {
    act_with(paths, action, default_factory(paths))
}

fn act_with(paths: &AppPaths, action: McpAccessAction, factory: Factory) -> Result<McpAccessView> {
    let mut all = registry();
    let mut stored = read_store(paths)?;
    match action {
        McpAccessAction::Read => {}
        McpAccessAction::Enable { enabled: true } => {
            stored.enabled = true;
            all.open(paths, &mut stored, factory)?;
        }
        McpAccessAction::Enable { enabled: false } => {
            stored.enabled = false;
            write_store(paths, &stored)?;
            all.stop(&paths.home);
        }
        McpAccessAction::NewToken => {
            if !stored.enabled {
                return Err(Error::msg("turn on MCP access first"));
            }
            stored.token = new_token()?;
            write_store(paths, &stored)?;
            if let Some(server) = all.servers.get(&paths.home) {
                *lock(&server.token) = stored.token.clone();
            }
        }
    }
    Ok(all.view(paths, stored))
}

pub fn shutdown(paths: &AppPaths) {
    registry().stop(&paths.home);
}

pub fn shutdown_all() {
    registry()
        .servers
        .drain()
        .for_each(|(_, server)| server.close());
}

struct Request {
    method: String,
    path: String,
    headers: HashMap<String, String>,
}

impl Request {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).map_or("", String::as_str)
    }
}

struct Reply {
    status: u16,
    reason: &'static str,
    body: String,
}

fn reply(status: u16, reason: &'static str, body: impl Into<String>) -> Reply {
    Reply {
        status,
        reason,
        body: body.into(),
    }
}

fn refuse(status: u16, reason: &'static str) -> Reply {
    reply(status, reason, json!({ "error": reason }).to_string())
}

fn read_line(reader: &mut impl BufRead, limit: u64) -> std::result::Result<String, Reply> {
    let mut line = String::new();
    match reader.take(limit).read_line(&mut line) {
        Ok(read) if read > 0 && line.ends_with('\n') => {
            Ok(line.trim_end_matches(['\r', '\n']).to_string())
        }
        _ => Err(refuse(400, "Bad Request")),
    }
}

fn read_head(reader: &mut impl BufRead) -> std::result::Result<Request, Reply> {
    let first = read_line(reader, HEADER_LIMIT)?;
    let mut parts = first.split(' ');
    let (Some(method), Some(path), Some(version)) = (parts.next(), parts.next(), parts.next())
    else {
        return Err(refuse(400, "Bad Request"));
    };
    if !version.starts_with("HTTP/1.") {
        return Err(refuse(400, "Bad Request"));
    }
    let mut used = first.len() as u64;
    let mut headers = HashMap::new();
    loop {
        let line = read_line(reader, HEADER_LIMIT.saturating_sub(used))?;
        if line.is_empty() {
            break;
        }
        used += line.len() as u64 + 2;
        let (name, value) = line
            .split_once(':')
            .ok_or_else(|| refuse(400, "Bad Request"))?;
        headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
    }
    let path = path.split('?').next().unwrap_or_default();
    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        headers,
    })
}

fn read_exact(
    reader: &mut impl Read,
    length: usize,
    body: &mut Vec<u8>,
) -> std::result::Result<(), Reply> {
    if length > BODY_LIMIT - body.len() {
        return Err(refuse(413, "Payload Too Large"));
    }
    let start = body.len();
    body.resize(start + length, 0);
    reader
        .read_exact(&mut body[start..])
        .map_err(|_| refuse(400, "Bad Request"))
}

fn read_body(reader: &mut impl BufRead, request: &Request) -> std::result::Result<Vec<u8>, Reply> {
    let mut body = Vec::new();
    if request
        .header("transfer-encoding")
        .eq_ignore_ascii_case("chunked")
    {
        loop {
            let line = read_line(reader, 128)?;
            let size = line.split(';').next().unwrap_or_default().trim();
            let length = usize::from_str_radix(size, 16).map_err(|_| refuse(400, "Bad Request"))?;
            if length == 0 {
                return Ok(body);
            }
            read_exact(reader, length, &mut body)?;
            read_line(reader, 2)?;
        }
    }
    let length = request
        .header("content-length")
        .parse::<usize>()
        .map_err(|_| refuse(411, "Length Required"))?;
    read_exact(reader, length, &mut body)?;
    Ok(body)
}

fn same_secret(given: &str, expected: &str) -> bool {
    !expected.is_empty()
        && given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0, |diff, (a, b)| diff | (a ^ b))
            == 0
}

impl Server {
    fn close(&self) {
        self.running.store(false, Ordering::SeqCst);
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let _ = TcpStream::connect_timeout(&address, Duration::from_secs(1));
        if let Some(accepting) = lock(&self.accepting).take() {
            let _ = accepting.join();
        }
    }

    fn accept(self: Arc<Self>, listener: TcpListener) {
        for stream in listener.incoming().flatten() {
            if !self.running.load(Ordering::SeqCst) {
                break;
            }
            if self.connections.load(Ordering::SeqCst) >= MAX_CONNECTIONS {
                continue;
            }
            self.connections.fetch_add(1, Ordering::SeqCst);
            let server = self.clone();
            std::thread::spawn(move || {
                let _ = server.serve(stream);
                server.connections.fetch_sub(1, Ordering::SeqCst);
            });
        }
    }

    fn serve(&self, stream: TcpStream) -> std::io::Result<()> {
        stream.set_read_timeout(Some(READ_TIMEOUT))?;
        stream.set_write_timeout(Some(READ_TIMEOUT))?;
        let mut writer = stream.try_clone()?;
        let mut reader = BufReader::new(stream);
        let answer = self
            .answer(&mut reader, &mut writer)
            .unwrap_or_else(|refused| refused);
        let extra = match answer.status {
            401 => "WWW-Authenticate: Bearer\r\n",
            405 => "Allow: POST\r\n",
            _ => "",
        };
        write!(
            writer,
            "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\n{extra}Connection: close\r\n\r\n{}",
            answer.status,
            answer.reason,
            answer.body.len(),
            answer.body
        )?;
        writer.flush()?;
        let _ = writer.shutdown(Shutdown::Write);
        let _ = reader
            .get_ref()
            .set_read_timeout(Some(Duration::from_millis(200)));
        let _ = std::io::copy(&mut reader.take(BODY_LIMIT as u64), &mut std::io::sink());
        Ok(())
    }

    fn answer(
        &self,
        reader: &mut impl BufRead,
        writer: &mut impl Write,
    ) -> std::result::Result<Reply, Reply> {
        let request = read_head(reader)?;
        let hosts = [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ];
        let origin = request.header("origin");
        let own_origin =
            origin.is_empty() || hosts.iter().any(|host| origin == format!("http://{host}"));
        if !hosts.iter().any(|host| host == request.header("host")) || !own_origin {
            return Err(refuse(403, "Forbidden"));
        }
        if request.path != ENDPOINT {
            return Err(refuse(404, "Not Found"));
        }
        let given = request.header("authorization").split_once(' ');
        let allowed = given.is_some_and(|(scheme, token)| {
            scheme.eq_ignore_ascii_case("bearer") && same_secret(token.trim(), &lock(&self.token))
        });
        if !allowed {
            return Err(refuse(401, "Unauthorized"));
        }
        if request.method != "POST" {
            return Err(refuse(405, "Method Not Allowed"));
        }
        if !request
            .header("content-type")
            .to_ascii_lowercase()
            .starts_with("application/json")
        {
            return Err(refuse(415, "Unsupported Media Type"));
        }
        if request
            .header("expect")
            .eq_ignore_ascii_case("100-continue")
        {
            let _ = writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        }
        let body = read_body(reader, &request)?;
        if !self.running.load(Ordering::SeqCst) {
            return Err(refuse(503, "Service Unavailable"));
        }
        let Ok(message) = serde_json::from_slice::<Value>(&body) else {
            return Ok(reply(
                400,
                "Bad Request",
                failure(&Value::Null, -32700, "Parse error").to_string(),
            ));
        };
        let answer = match &message {
            Value::Array(batch) => {
                let answers: Vec<Value> =
                    batch.iter().filter_map(|item| self.handle(item)).collect();
                (!answers.is_empty()).then(|| Value::Array(answers))
            }
            single => self.handle(single),
        };
        Ok(match answer {
            Some(answer) => reply(200, "OK", answer.to_string()),
            None => reply(202, "Accepted", ""),
        })
    }

    fn handle(&self, message: &Value) -> Option<Value> {
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            return (!message.is_object())
                .then(|| failure(&Value::Null, -32600, "Invalid Request"));
        };
        let id = message.get("id")?.clone();
        let params = message.get("params").cloned().unwrap_or_else(|| json!({}));
        let result = match method {
            "initialize" => initialize(&params),
            "ping" => json!({}),
            "tools/list" => json!({ "tools": tools() }),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                if !mcp::is_tool(name) {
                    return Some(failure(&id, -32602, &format!("Unknown tool: {name}")));
                }
                if !self.running.load(Ordering::SeqCst) {
                    return Some(failure(&id, -32000, "MCP access is off"));
                }
                let arguments = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let arguments = mcp::coerce_arguments(name, &arguments);
                match run_tool(&(self.factory)(), name, arguments) {
                    Ok(text) => {
                        json!({ "content": [{ "type": "text", "text": text }], "isError": false })
                    }
                    Err(error) => {
                        json!({ "content": [{ "type": "text", "text": error.to_string() }], "isError": true })
                    }
                }
            }
            other => return Some(failure(&id, -32601, &format!("Method not found: {other}"))),
        };
        Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
    }
}

fn failure(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn initialize(params: &Value) -> Value {
    let asked = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .unwrap_or("");
    let version = PROTOCOLS
        .iter()
        .find(|known| **known == asked)
        .unwrap_or(&PROTOCOLS[0]);
    json!({
        "protocolVersion": version,
        "capabilities": { "tools": { "listChanged": false } },
        "serverInfo": { "name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION") },
        "instructions": INSTRUCTIONS,
    })
}

/// The app's MCP controls in MCP tool format.
pub fn tools() -> Vec<Value> {
    mcp::tool_schemas()
        .into_iter()
        .map(|schema| {
            let function = &schema["function"];
            let name = function["name"].as_str().unwrap_or_default();
            let mut description = function["description"].as_str().unwrap_or_default().to_string();
            let mut input = function["parameters"].clone();
            let properties = &mut input["properties"];
            match name {
                "read_help" | "find_link" => {
                    properties["language"] = json!({ "type": "string", "enum": i18n::ids() });
                }
                "recommend_models" => properties["refresh"] = json!({ "type": "boolean" }),
                "resume_download" => properties["file"] = json!({ "type": "string" }),
                "save_settings" => {
                    let keys = serde_json::to_value(Settings::default()).unwrap_or_default();
                    for (key, item) in keys.as_object().into_iter().flatten() {
                        properties[key.as_str()] = match item {
                            Value::Bool(_) => json!({ "type": "boolean" }),
                            Value::Number(_) => json!({ "type": "number" }),
                            Value::String(_) => json!({ "type": "string" }),
                            _ => json!({ "type": ["string", "integer", "null"] }),
                        };
                    }
                }
                "save_response_settings" => {
                    properties["formats"] = json!({ "type": "array", "items": { "type": "object" } });
                }
                _ => {}
            }
            let mut tool = json!({ "name": name });
            if mcp::needs_confirmation(name) {
                description = format!(
                    "{}. Ask the user first, then call again with confirm true.",
                    description.trim_end_matches(ASKED_FIRST)
                );
                input["properties"]["confirm"] =
                    json!({ "type": "boolean", "description": "True once the user has agreed to this action" });
                tool["annotations"] = json!({ "readOnlyHint": false, "destructiveHint": name.starts_with("delete_") });
            }
            tool["description"] = json!(description);
            tool["inputSchema"] = input;
            tool
        })
        .collect()
}

/// Runs one control for an external tool without touching the Setup chat's pending question.
fn run_tool(runtime: &Runtime, name: &str, mut arguments: Value) -> Result<String> {
    if !mcp::needs_confirmation(name) {
        return mcp::call(runtime, name, &arguments, false);
    }
    let agreed = arguments
        .as_object_mut()
        .and_then(|object| object.remove("confirm"))
        .and_then(|value| value.as_bool())
        .unwrap_or(false);
    let prepared = match arguments.get("parts") {
        Some(_) => arguments,
        None => mcp::confirmed_arguments(runtime, name, &arguments)?,
    };
    if agreed {
        return mcp::call(runtime, name, &prepared, true);
    }
    Ok(format!(
        "Not done yet. Ask the user to confirm {name} {prepared}. If they agree, call {name} again with confirm set to true."
    ))
}

#[cfg(test)]
#[path = "mcp_access_tests.rs"]
mod tests;
