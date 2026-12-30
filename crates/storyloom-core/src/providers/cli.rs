//! Claude Code, Codex, and Grok Build as conversation models.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use super::{count, has, lock, text, ChoiceModel, Job, Lines, Next, Reply, CLI};
use crate::error::{Error, Result};
use crate::paths::AppPaths;

#[derive(Debug, Clone, Copy)]
pub struct Tool {
    pub id: &'static str,
    pub name: &'static str,
    pub binary: &'static str,
    /// True only when the tool itself speaks the Agent Client Protocol.
    pub acp: bool,
    login: &'static [&'static str],
}

pub const TOOLS: &[Tool] = &[
    Tool {
        id: "claude",
        name: "Claude Code",
        binary: "claude",
        acp: false,
        login: &["auth", "login"],
    },
    Tool {
        id: "codex",
        name: "Codex",
        binary: "codex",
        acp: false,
        login: &["login"],
    },
    Tool {
        id: "grok",
        name: "Grok Build",
        binary: "grok",
        acp: true,
        login: &["login"],
    },
];

pub fn tool(id: &str) -> Result<&'static Tool> {
    TOOLS
        .iter()
        .find(|tool| tool.id == id)
        .ok_or_else(|| Error::msg(format!("unknown command-line tool: {id}")))
}

#[derive(Debug, Clone, Serialize)]
pub struct DetectedTool {
    pub id: &'static str,
    pub name: &'static str,
    pub acp: bool,
    pub found: bool,
    pub logged_in: bool,
    pub login_command: String,
}

/// Desktop apps often start with a short PATH, so the usual install folders are searched too.
fn search_dirs(paths: &AppPaths) -> Vec<PathBuf> {
    #[cfg(test)]
    {
        super::testing::sandboxes(paths)
            .cli_dir
            .into_iter()
            .collect()
    }
    #[cfg(not(test))]
    {
        let _ = paths;
        let mut dirs: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        if let Some(home) = dirs::home_dir() {
            for folder in [
                ".local/bin",
                ".grok/bin",
                ".claude/local",
                ".npm-global/bin",
                ".bun/bin",
                ".volta/bin",
                ".cargo/bin",
            ] {
                dirs.push(home.join(folder));
            }
        }
        if cfg!(windows) {
            if let Some(data) = dirs::data_dir() {
                dirs.push(data.join("npm"));
            }
        } else {
            dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin"].map(PathBuf::from));
        }
        dirs
    }
}

fn find(paths: &AppPaths, tool: &Tool) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "bat"]
            .iter()
            .map(|ext| format!("{}.{ext}", tool.binary))
            .collect()
    } else {
        vec![tool.binary.to_string()]
    };
    search_dirs(paths)
        .into_iter()
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|path| runnable(path))
}

fn runnable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

fn installed(paths: &AppPaths, tool: &Tool) -> Result<PathBuf> {
    find(paths, tool)
        .ok_or_else(|| Error::msg(format!("{} is not installed on this computer", tool.name)))
}

fn command(paths: &AppPaths, binary: &Path) -> Result<Command> {
    let folder = paths.home.join("conversation-cli");
    std::fs::create_dir_all(&folder)?;
    let mut command = Command::new(binary);
    command.current_dir(folder).env("NO_COLOR", "1");
    let joined: OsString = std::env::join_paths(
        search_dirs(paths)
            .into_iter()
            .filter(|dir| !dir.as_os_str().is_empty()),
    )
    .unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default());
    command.env("PATH", joined);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    Ok(command)
}

/// A running tool whose output lines can be read with a stop check.
struct Process {
    child: Child,
    input: Option<ChildStdin>,
    lines: Lines<String>,
    errors: Arc<Mutex<String>>,
    stderr_done: mpsc::Receiver<()>,
}

impl Process {
    fn start(paths: &AppPaths, binary: &Path, args: &[&str], input: bool) -> Result<Self> {
        let mut child = command(paths, binary)?
            .args(args)
            .stdin(if input { Stdio::piped() } else { Stdio::null() })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| {
                Error::msg(format!("could not start {}: {error}", binary.display()))
            })?;
        crate::owned::remember(child.id());
        let (sender, receiver) = mpsc::channel();
        if let Some(out) = child.stdout.take() {
            std::thread::spawn(move || {
                for line in BufReader::new(out)
                    .split(b'\n')
                    .map_while(std::io::Result::ok)
                {
                    if sender
                        .send(String::from_utf8_lossy(&line).trim_end().to_string())
                        .is_err()
                    {
                        return;
                    }
                }
            });
        }
        let errors = Arc::new(Mutex::new(String::new()));
        let (done, stderr_done) = mpsc::channel();
        if let Some(mut err) = child.stderr.take() {
            let errors = errors.clone();
            std::thread::spawn(move || {
                let mut buffer = [0_u8; 4096];
                while let Ok(read @ 1..) = err.read(&mut buffer) {
                    let mut collected = lock(&errors);
                    collected.push_str(&String::from_utf8_lossy(&buffer[..read]));
                    if collected.len() > 16_000 {
                        let cut = collected
                            .char_indices()
                            .rev()
                            .nth(4_000)
                            .map_or(0, |(index, _)| index);
                        collected.drain(..cut);
                    }
                }
                let _ = done.send(());
            });
        }
        Ok(Self {
            input: child.stdin.take(),
            child,
            lines: Lines::new(receiver),
            errors,
            stderr_done,
        })
    }

    fn send(&mut self, body: &str) -> Result<()> {
        let input = self
            .input
            .as_mut()
            .ok_or_else(|| Error::msg("the tool is no longer listening"))?;
        input.write_all(body.as_bytes())?;
        input.write_all(b"\n")?;
        Ok(input.flush()?)
    }

    fn send_json(&mut self, body: &Value) -> Result<()> {
        self.send(&body.to_string())
    }

    fn succeeded(&mut self) -> bool {
        self.child.wait().is_ok_and(|status| status.success())
    }

    fn complaint(&self) -> String {
        let _ = self.stderr_done.recv_timeout(Duration::from_millis(500));
        let collected = lock(&self.errors);
        collected
            .lines()
            .map(str::trim)
            .rev()
            .find(|line| !line.is_empty() && !line.starts_with("WARNING"))
            .unwrap_or("")
            .chars()
            .take(300)
            .collect()
    }

    fn failed(&self, tool: &Tool) -> Error {
        let complaint = self.complaint();
        Error::msg(format!(
            "{}: {}",
            tool.name,
            if complaint.is_empty() {
                "the reply ended early"
            } else {
                &complaint
            }
        ))
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let finished = matches!(self.child.try_wait(), Ok(Some(_)));
        if finished {
            crate::owned::forget(self.child.id());
        } else {
            crate::owned::kill_child(&mut self.child);
        }
    }
}

fn timeout(seconds: u64) -> impl Fn() -> bool {
    let end = Instant::now() + Duration::from_secs(seconds);
    move || Instant::now() > end
}

/// Runs a short command and returns whether it worked and what it printed.
fn output(paths: &AppPaths, binary: &Path, args: &[&str]) -> Result<(bool, String)> {
    let mut process = Process::start(paths, binary, args, false)?;
    let late = timeout(20);
    let mut printed = String::new();
    loop {
        match process.lines.next(&late) {
            Next::Item(line) => {
                printed.push_str(&line);
                printed.push('\n');
            }
            Next::End => break,
            Next::Stopped => {
                return Err(Error::msg("the command-line tool did not answer in time"))
            }
        }
    }
    let ok = process.succeeded();
    if printed.trim().is_empty() {
        printed = process.complaint();
    }
    Ok((ok, printed))
}

fn logged_in(paths: &AppPaths, tool: &Tool, binary: &Path) -> bool {
    match tool.id {
        "claude" => output(paths, binary, &["auth", "status", "--json"])
            .ok()
            .and_then(|(_, printed)| serde_json::from_str::<Value>(&printed).ok())
            .is_some_and(|status| status["loggedIn"] == true),
        "codex" => output(paths, binary, &["login", "status"]).is_ok_and(|(ok, _)| ok),
        _ => output(paths, binary, &["whoami"]).is_ok_and(|(ok, printed)| {
            let printed = printed.to_lowercase();
            ok && !printed.contains("not logged in") && !printed.contains("not authenticated")
        }),
    }
}

pub fn detect(paths: &AppPaths) -> Vec<DetectedTool> {
    std::thread::scope(|scope| {
        let workers: Vec<_> = TOOLS
            .iter()
            .map(|tool| {
                scope.spawn(move || {
                    let binary = find(paths, tool);
                    DetectedTool {
                        id: tool.id,
                        name: tool.name,
                        acp: tool.acp,
                        found: binary.is_some(),
                        logged_in: binary
                            .as_deref()
                            .is_some_and(|binary| logged_in(paths, tool, binary)),
                        login_command: format!("{} {}", tool.binary, tool.login.join(" ")),
                    }
                })
            })
            .collect();
        workers
            .into_iter()
            .filter_map(|worker| worker.join().ok())
            .collect()
    })
}

fn logins() -> &'static Mutex<HashMap<&'static str, Child>> {
    static ALL: OnceLock<Mutex<HashMap<&'static str, Child>>> = OnceLock::new();
    ALL.get_or_init(Default::default)
}

/// Starts the tool's own sign-in, which opens its page in the browser.
pub fn login(paths: &AppPaths, id: &str) -> Result<()> {
    let tool = tool(id)?;
    let binary = installed(paths, tool)?;
    let mut all = lock(logins());
    if let Some(mut previous) = all.remove(tool.id) {
        crate::owned::kill_child(&mut previous);
    }
    // Keep stdin open so tools that wait for the browser do not stop on a closed input.
    let mut child = command(paths, &binary)?
        .args(tool.login)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let input = child.stdin.take();
    crate::owned::remember(child.id());
    let pid = child.id();
    all.insert(tool.id, child);
    std::thread::spawn(move || {
        let _input = input;
        let end = Instant::now() + Duration::from_secs(600);
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let mut all = lock(logins());
            let Some(child) = all.get_mut(tool.id).filter(|child| child.id() == pid) else {
                return;
            };
            let finished = matches!(child.try_wait(), Ok(Some(_)));
            if finished || Instant::now() > end {
                if finished {
                    crate::owned::forget(pid);
                } else {
                    crate::owned::kill_child(child);
                }
                all.remove(tool.id);
                return;
            }
        }
    });
    Ok(())
}

const CLAUDE_BASE: &[&str] = &[
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--no-session-persistence",
    "--tools",
    "",
    "--strict-mcp-config",
    "--safe-mode",
    "--disable-slash-commands",
];

fn acp_open(
    paths: &AppPaths,
    binary: &Path,
    extra: &[&str],
    model: Option<&str>,
) -> Result<Process> {
    let mut args = vec![
        "--no-auto-update",
        "--no-memory",
        "--no-subagents",
        "--no-plan",
        "--disable-web-search",
        "--permission-mode",
        "dontAsk",
        "--max-turns",
        "1",
    ];
    for rule in [
        "Bash",
        "Edit",
        "Write",
        "Read",
        "Grep",
        "MCPTool",
        "WebFetch",
        "WebSearch",
    ] {
        args.extend(["--deny", rule]);
    }
    args.extend_from_slice(extra);
    args.extend(["agent", "--no-leader"]);
    if let Some(model) = model {
        args.extend(["--model", model]);
    }
    args.push("stdio");
    Process::start(paths, binary, &args, true)
}

fn initialize() -> Value {
    json!({
        "protocolVersion": 1,
        "clientCapabilities": { "fs": { "readTextFile": false, "writeTextFile": false }, "terminal": false },
    })
}

pub fn list_models(paths: &AppPaths, id: &str) -> Result<Vec<ChoiceModel>> {
    let tool = tool(id)?;
    let binary = installed(paths, tool)?;
    let make = |model: &str, name: &str| {
        let mut choice = ChoiceModel::new(CLI, tool.id, model, name);
        choice.vision = true;
        choice
    };
    let models: Vec<ChoiceModel> = match tool.id {
        "claude" => {
            let mut process = Process::start(paths, &binary, CLAUDE_BASE, true)?;
            let late = timeout(30);
            process.send_json(&json!({"type": "control_request", "request_id": "models", "request": {"subtype": "initialize"}}))?;
            let reply = loop {
                let Next::Item(line) = process.lines.next(&late) else {
                    return Err(process.failed(tool));
                };
                let event: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
                if text(&event, "/type") == "control_response" {
                    break event;
                }
            };
            items(&reply, "/response/response/models")
                .filter(|item| !text(item, "/value").is_empty())
                .map(|item| {
                    let mut choice = make(text(item, "/value"), text(item, "/displayName"));
                    choice.context = Some(200_000);
                    choice.details = super::details::Details::listed(tool.id, &choice.model, item);
                    choice
                })
                .collect()
        }
        "codex" => {
            let (ok, printed) = output(paths, &binary, &["debug", "models"])?;
            let listed: Value = serde_json::from_str(printed.trim()).unwrap_or(Value::Null);
            if !ok || listed.is_null() {
                return Err(Error::msg(
                    "Codex could not list its models. Update Codex and try again.",
                ));
            }
            items(&listed, "/models")
                .filter(|item| {
                    matches!(text(item, "/visibility"), "" | "list")
                        && !text(item, "/slug").is_empty()
                })
                .map(|item| {
                    let mut choice = make(text(item, "/slug"), text(item, "/display_name"));
                    choice.vision = has(item, "/input_modalities", "image").unwrap_or(true);
                    choice.context = count(item, "/context_window");
                    choice.details = super::details::Details::listed(tool.id, &choice.model, item);
                    choice
                })
                .collect()
        }
        _ => {
            let mut acp = Acp {
                process: acp_open(paths, &binary, &[], None)?,
                tool,
                next_id: 0,
            };
            let late = timeout(30);
            let answer = acp
                .call("initialize", initialize(), &late, &mut |_| Ok(()))?
                .ok_or_else(|| Error::msg("Grok Build did not answer in time"))?;
            let sees = answer.pointer("/agentCapabilities/promptCapabilities/image")
                == Some(&Value::Bool(true));
            items(&answer, "/_meta/modelState/availableModels")
                .filter(|item| !text(item, "/modelId").is_empty())
                .map(|item| {
                    let mut choice = make(text(item, "/modelId"), text(item, "/name"));
                    choice.vision = sees;
                    choice.details = super::details::Details::listed(tool.id, &choice.model, item);
                    choice
                })
                .collect()
        }
    };
    if models.is_empty() {
        return Err(Error::msg(format!("{} listed no models", tool.name)));
    }
    Ok(models)
}

fn items<'a>(value: &'a Value, path: &str) -> impl Iterator<Item = &'a Value> {
    value
        .pointer(path)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn instructions(job: &Job) -> String {
    let system = job.system();
    if system.trim().is_empty() {
        "You reply in a chat. Answer the message directly and do not use tools.".into()
    } else if system.starts_with('-') {
        // Keep a system prompt that opens with a dash from reading as a flag.
        format!(" {system}")
    } else {
        system
    }
}

pub(crate) fn generate(
    paths: &AppPaths,
    tool: &Tool,
    job: &Job,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let binary = installed(paths, tool)?;
    match tool.id {
        "claude" => claude(paths, &binary, tool, job, on_chunk),
        "codex" => codex(paths, &binary, tool, job, on_chunk),
        _ => acp(paths, &binary, tool, job, on_chunk),
    }
}

struct Output<'a> {
    reply: Reply,
    on_chunk: &'a mut dyn FnMut(&str) -> Result<()>,
}

impl Output<'_> {
    fn push(&mut self, chunk: &str) -> Result<()> {
        if !chunk.is_empty() {
            self.reply.text.push_str(chunk);
            (self.on_chunk)(chunk)?;
        }
        Ok(())
    }

    fn stopped(mut self) -> Result<Reply> {
        self.reply.stopped = true;
        Ok(self.reply)
    }
}

fn claude(
    paths: &AppPaths,
    binary: &Path,
    tool: &Tool,
    job: &Job,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let system = instructions(job);
    let mut args = CLAUDE_BASE.to_vec();
    args.extend([
        "--include-partial-messages",
        "--system-prompt",
        system.as_str(),
        "--model",
        job.model,
    ]);
    let mut process = Process::start(paths, binary, &args, true)?;
    let mut content = vec![json!({ "type": "text", "text": job.transcript() })];
    if let Some(image) = &job.image {
        content.push(json!({ "type": "image", "source": { "type": "base64", "media_type": image.mime, "data": image.data } }));
    }
    process
        .send_json(&json!({ "type": "user", "message": { "role": "user", "content": content } }))?;
    let mut out = Output {
        reply: Reply::default(),
        on_chunk,
    };
    loop {
        let line = match process.lines.next(job.cancel) {
            Next::Stopped => return out.stopped(),
            Next::End => return Err(process.failed(tool)),
            Next::Item(line) => line,
        };
        let event: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        match text(&event, "/type") {
            "stream_event" if text(&event, "/event/delta/type") == "text_delta" => {
                out.push(text(&event, "/event/delta/text"))?;
            }
            "result" => {
                let result = text(&event, "/result");
                if event["is_error"] == true {
                    let reason = if result.is_empty() {
                        text(&event, "/errors/0")
                    } else {
                        result
                    };
                    return Err(Error::msg(format!(
                        "{}: {}",
                        tool.name,
                        reason.chars().take(300).collect::<String>()
                    )));
                }
                if out.reply.text.is_empty() {
                    out.push(result)?;
                }
                return Ok(out.reply);
            }
            _ => {}
        }
    }
}

fn codex(
    paths: &AppPaths,
    binary: &Path,
    tool: &Tool,
    job: &Job,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let image = job
        .image
        .as_ref()
        .map(|image| format!("--image={}", image.path.display()));
    let mut args = vec![
        "exec",
        "--json",
        "--skip-git-repo-check",
        "--ephemeral",
        "--ignore-user-config",
        "--ignore-rules",
        "--sandbox",
        "read-only",
        "--model",
        job.model,
    ];
    args.extend(image.as_deref());
    args.push("-");
    let mut process = Process::start(paths, binary, &args, true)?;
    let prompt = format!("{}\n\n{}", instructions(job), job.transcript());
    // A tool that exits at once explains itself on stderr, read below.
    if let Some(mut input) = process.input.take() {
        std::thread::spawn(move || input.write_all(format!("{prompt}\n").as_bytes()));
    }
    let mut out = Output {
        reply: Reply::default(),
        on_chunk,
    };
    let mut finished = false;
    let mut problem = String::new();
    loop {
        let line = match process.lines.next(job.cancel) {
            Next::Stopped => return out.stopped(),
            Next::End => break,
            Next::Item(line) => line,
        };
        let event: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
        match text(&event, "/type") {
            "item.completed" if text(&event, "/item/type") == "agent_message" => {
                if !out.reply.text.is_empty() {
                    out.push("\n\n")?;
                }
                out.push(text(&event, "/item/text"))?;
            }
            "turn.completed" => finished = true,
            "turn.failed" => {
                return Err(Error::msg(format!(
                    "{}: {}",
                    tool.name,
                    text(&event, "/error/message")
                )))
            }
            "error" => problem = text(&event, "/message").to_string(),
            _ => {}
        }
    }
    if finished {
        return Ok(out.reply);
    }
    if problem.is_empty() {
        return Err(process.failed(tool));
    }
    Err(Error::msg(format!("{}: {problem}", tool.name)))
}

struct Acp<'a> {
    process: Process,
    tool: &'a Tool,
    next_id: u64,
}

impl Acp<'_> {
    /// Sends one request and waits for its answer. None means the wait was stopped.
    fn call(
        &mut self,
        method: &str,
        params: Value,
        cancel: &dyn Fn() -> bool,
        on_update: &mut dyn FnMut(&Value) -> Result<()>,
    ) -> Result<Option<Value>> {
        self.next_id += 1;
        let id = self.next_id;
        let _ = self
            .process
            .send_json(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let line = match self.process.lines.next(cancel) {
                Next::Stopped => return Ok(None),
                Next::End => return Err(self.process.failed(self.tool)),
                Next::Item(line) => line,
            };
            let Ok(message) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            match message.get("method").and_then(Value::as_str) {
                Some("session/update") => on_update(&message["params"]["update"])?,
                Some(asked) => {
                    if let Some(their) = message.get("id") {
                        let answer = if asked == "session/request_permission" {
                            json!({ "jsonrpc": "2.0", "id": their, "result": { "outcome": { "outcome": "cancelled" } } })
                        } else {
                            json!({ "jsonrpc": "2.0", "id": their, "error": { "code": -32601, "message": "not supported" } })
                        };
                        self.process.send_json(&answer)?;
                    }
                }
                None if message["id"] == id => {
                    if let Some(error) = message.get("error") {
                        return Err(Error::msg(format!(
                            "{}: {}",
                            self.tool.name,
                            text(error, "/message")
                        )));
                    }
                    return Ok(Some(message.get("result").cloned().unwrap_or(Value::Null)));
                }
                None => {}
            }
        }
    }
}

fn acp(
    paths: &AppPaths,
    binary: &Path,
    tool: &Tool,
    job: &Job,
    on_chunk: &mut dyn FnMut(&str) -> Result<()>,
) -> Result<Reply> {
    let system = instructions(job);
    let process = acp_open(
        paths,
        binary,
        &["--system-prompt-override", system.as_str()],
        Some(job.model),
    )?;
    let mut acp = Acp {
        process,
        tool,
        next_id: 0,
    };
    let stopped = || {
        Ok(Reply {
            stopped: true,
            ..Reply::default()
        })
    };
    let Some(hello) = acp.call("initialize", initialize(), job.cancel, &mut |_| Ok(()))? else {
        return stopped();
    };
    let offered: Vec<&str> = items(&hello, "/authMethods")
        .map(|method| text(method, "/id"))
        .collect();
    let preferred = text(&hello, "/_meta/defaultAuthMethodId");
    // Only a login the tool already holds is used, so no browser opens mid-chat.
    let method = [preferred, "cached_token", "xai.api_key"]
        .into_iter()
        .find(|method| !method.is_empty() && offered.contains(method));
    if let Some(method) = method {
        let params = json!({ "methodId": method, "_meta": { "headless": true } });
        if acp
            .call("authenticate", params, job.cancel, &mut |_| Ok(()))?
            .is_none()
        {
            return stopped();
        }
    } else if !offered.is_empty() {
        return Err(Error::msg(format!("sign in to {} first", tool.name)));
    }
    let cwd = std::path::absolute(paths.home.join("conversation-cli"))?;
    let params = json!({ "cwd": cwd, "mcpServers": [] });
    let Some(session) = acp.call("session/new", params, job.cancel, &mut |_| Ok(()))? else {
        return stopped();
    };
    let session_id = text(&session, "/sessionId").to_string();
    let mut prompt = vec![json!({ "type": "text", "text": job.transcript() })];
    if let Some(image) = &job.image {
        prompt.push(json!({ "type": "image", "mimeType": image.mime, "data": image.data }));
    }
    let mut out = Output {
        reply: Reply::default(),
        on_chunk,
    };
    let ended = acp.call(
        "session/prompt",
        json!({ "sessionId": session_id, "prompt": prompt }),
        job.cancel,
        &mut |update| {
            if text(update, "/sessionUpdate") == "agent_message_chunk" {
                out.push(text(update, "/content/text"))?;
            }
            Ok(())
        },
    )?;
    match ended {
        None => out.stopped(),
        Some(answer) if text(&answer, "/stopReason") == "refusal" => {
            Err(Error::msg(format!("{} refused this message", tool.name)))
        }
        Some(_) => Ok(out.reply),
    }
}
