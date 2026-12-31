//! Web search through the providers chosen in Settings.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::fetch::Downloader;
use crate::paths::AppPaths;
use crate::runners::ProcessRunner;
use crate::settings::Settings;

const PER_PROVIDER: usize = 5;
const BRAVE_URL: &str = "https://api.search.brave.com/res/v1/web/search";
const DUCKDUCKGO_PACKAGE: &str = "duckduckgo-mcp-server==0.8.0";
const DUCKDUCKGO_ENV: &[(&str, &str)] = &[
    // Keeps long links as real URLs instead of ref:// tokens.
    ("DDG_REF_URL_THRESHOLD", "0"),
    ("DDG_SEARCH_BACKEND", "httpx"),
    ("PYTHONIOENCODING", "utf-8"),
];

const MISSING_BRAVE_KEY: &str =
    "The Brave Search key is missing. Add it in [Settings](storyloom://settings/search/brave_api_key).";

/// What web search needs from the app.
pub struct Host<'a> {
    pub paths: &'a AppPaths,
    pub downloader: &'a dyn Downloader,
    pub processes: &'a dyn ProcessRunner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    DuckDuckGo,
    Brave,
}

impl Provider {
    pub const ALL: [Provider; 2] = [Provider::DuckDuckGo, Provider::Brave];

    pub fn id(self) -> &'static str {
        match self {
            Provider::DuckDuckGo => "duckduckgo",
            Provider::Brave => "brave",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        Self::ALL
            .into_iter()
            .find(|provider| provider.id() == value)
    }

    fn chosen(self, settings: &Settings) -> bool {
        match self {
            Provider::DuckDuckGo => settings.duckduckgo_search_enabled,
            Provider::Brave => settings.brave_search_enabled,
        }
    }

    fn search(self, host: &Host, settings: &Settings, query: &str) -> Result<Vec<WebResult>> {
        match self {
            Provider::DuckDuckGo => duckduckgo(host, query),
            Provider::Brave => brave(host.downloader, settings.brave_api_key.trim(), query),
        }
    }
}

/// The providers web search uses now. Empty while the master switch is off.
pub fn active(settings: &Settings) -> Vec<Provider> {
    Provider::ALL
        .into_iter()
        .filter(|provider| settings.web_search_enabled && provider.chosen(settings))
        .collect()
}

/// What web search is set to, without the Brave key.
pub fn status(settings: &Settings) -> Value {
    let providers: Vec<Value> = Provider::ALL
        .into_iter()
        .map(|provider| {
            let mut shown = json!({
                "provider": provider.id(),
                "enabled": settings.web_search_enabled && provider.chosen(settings),
            });
            if provider == Provider::Brave {
                shown["key_saved"] = json!(!settings.brave_api_key.trim().is_empty());
            }
            shown
        })
        .collect();
    json!({ "enabled": settings.web_search_enabled, "providers": providers })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WebResult {
    pub title: String,
    pub url: String,
    pub snippet: String,
    pub provider: &'static str,
}

/// Searches every active provider, or only `only` when given.
pub fn search(host: &Host, settings: &Settings, query: &str, only: Option<&str>) -> Result<Value> {
    let log =
        crate::logging::Operation::start(host.paths, "core", "web_search", Some((query, only)));
    let result = search_inner(host, settings, query, only);
    log.finish(&result);
    result
}

fn search_inner(
    host: &Host,
    settings: &Settings,
    query: &str,
    only: Option<&str>,
) -> Result<Value> {
    if !settings.web_search_enabled {
        return Ok(json!("Web search is off. Turn it on in [Settings](storyloom://settings/search/web_search_enabled)."));
    }
    let mut providers = active(settings);
    if let Some(name) = only {
        let Some(provider) = Provider::parse(name) else {
            return Ok(json!(
                "Unknown web search provider. Use duckduckgo or brave."
            ));
        };
        if !providers.contains(&provider) {
            return Ok(json!(format!(
                "{} is off. Turn it on in [Settings](storyloom://settings/search/{}_search_enabled).",
                provider.id(),
                provider.id()
            )));
        }
        providers = vec![provider];
    }
    if providers.is_empty() {
        return Ok(json!(
            "No web search provider is on. Choose one in [Settings](storyloom://settings/search)."
        ));
    }
    let keyless = settings.brave_api_key.trim().is_empty();
    if keyless {
        providers.retain(|provider| *provider != Provider::Brave);
        if providers.is_empty() {
            return Ok(json!(MISSING_BRAVE_KEY));
        }
    }
    if query.trim().is_empty() {
        return Err(Error::msg("search query is empty"));
    }
    let mut lists = Vec::new();
    let mut failure = None;
    for provider in providers {
        match provider.search(host, settings, query.trim()) {
            Ok(found) => lists.push(found),
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    if lists.is_empty() {
        if let Some(error) = failure {
            return Err(error);
        }
    }
    Ok(serde_json::to_value(merge(lists))?)
}

/// Takes turns between providers and drops repeated links.
fn merge(lists: Vec<Vec<WebResult>>) -> Vec<WebResult> {
    let mut merged: Vec<WebResult> = Vec::new();
    let mut lists: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    for _ in 0..PER_PROVIDER {
        for list in &mut lists {
            if let Some(found) = list.next() {
                if !merged.iter().any(|kept| kept.url == found.url) {
                    merged.push(found);
                }
            }
        }
    }
    merged
}

fn brave(downloader: &dyn Downloader, key: &str, query: &str) -> Result<Vec<WebResult>> {
    let url = format!("{BRAVE_URL}?q={}", urlencoding(query));
    let body = downloader.get_text_with_header(&url, "X-Subscription-Token", key)?;
    let parsed: Value = serde_json::from_str(&body).unwrap_or_default();
    let field = |item: &Value, name: &str| {
        item.get(name)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    Ok(parsed
        .pointer("/web/results")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(PER_PROVIDER)
        .map(|item| WebResult {
            title: field(item, "title"),
            url: field(item, "url"),
            snippet: field(item, "description"),
            provider: Provider::Brave.id(),
        })
        .collect())
}

/// One tool call on an MCP server that talks over stdio.
pub struct McpCall {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: &'static [(&'static str, &'static str)],
    pub tool: &'static str,
    pub arguments: Value,
    pub timeout: Duration,
}

fn duckduckgo(host: &Host, query: &str) -> Result<Vec<WebResult>> {
    let python = duckduckgo_python(host)?;
    let text = host.processes.call_mcp_tool(&McpCall {
        program: python,
        args: vec!["-m".into(), "duckduckgo_mcp_server.server".into()],
        env: DUCKDUCKGO_ENV,
        tool: "search",
        arguments: json!({ "query": query, "max_results": PER_PROVIDER }),
        timeout: Duration::from_secs(90),
    })?;
    duckduckgo_results(&text)
}

fn venv_python(venv: &Path) -> PathBuf {
    if cfg!(windows) {
        venv.join("Scripts").join("python.exe")
    } else {
        venv.join("bin").join("python")
    }
}

/// Installs duckduckgo-mcp-server in a managed Python environment the first time it is needed.
fn duckduckgo_python(host: &Host) -> Result<PathBuf> {
    let root = host.paths.runners_dir().join("duckduckgo-mcp");
    let venv = root.join("venv");
    let python = venv_python(&venv);
    let marker = root.join("installed");
    let ready = || {
        python.is_file()
            && std::fs::read_to_string(&marker).is_ok_and(|found| found == DUCKDUCKGO_PACKAGE)
    };
    if ready() {
        return Ok(python);
    }
    let _one = crate::python_env::installing();
    if ready() {
        return Ok(python);
    }
    std::fs::create_dir_all(&root)?;
    let _ = std::fs::remove_file(&marker);
    crate::python_env::create_managed(host.paths, host.downloader, host.processes, &venv)?;
    let args = [
        "-m",
        "pip",
        "install",
        "--disable-pip-version-check",
        "--no-input",
        DUCKDUCKGO_PACKAGE,
    ];
    let installed = host
        .processes
        .run(&python.to_string_lossy(), &args.map(String::from), None)?;
    if installed.status != 0 {
        return Err(Error::msg(format!(
            "DuckDuckGo search could not be installed: {}",
            installed.stderr.trim().lines().last().unwrap_or_default()
        )));
    }
    std::fs::write(&marker, DUCKDUCKGO_PACKAGE)?;
    Ok(python)
}

/// Reads the text that duckduckgo-mcp-server's search tool returns.
fn duckduckgo_results(text: &str) -> Result<Vec<WebResult>> {
    if text.starts_with("DuckDuckGo ") {
        let status = text
            .split_once("(HTTP ")
            .and_then(|(_, rest)| rest.split_once(')'))
            .map_or("?", |(status, _)| status);
        return Err(Error::msg(format!(
            "DuckDuckGo is limiting searches right now (HTTP {status}). Try again in a few minutes or turn on Brave Search."
        )));
    }
    if text.starts_with("An error occurred") || text.starts_with("Error:") {
        return Err(Error::msg(format!("DuckDuckGo search failed: {text}")));
    }
    let mut results: Vec<WebResult> = Vec::new();
    for line in text.lines() {
        if let Some(url) = line.strip_prefix("   URL: ") {
            if let Some(last) = results.last_mut() {
                last.url = url.trim().to_string();
            }
        } else if let Some(snippet) = line.strip_prefix("   Summary: ") {
            if let Some(last) = results.last_mut() {
                last.snippet = snippet.trim().to_string();
            }
        } else if let Some((number, title)) = line.split_once(". ") {
            if !number.is_empty() && number.chars().all(|ch| ch.is_ascii_digit()) {
                results.push(WebResult {
                    title: title.trim().to_string(),
                    url: String::new(),
                    snippet: String::new(),
                    provider: Provider::DuckDuckGo.id(),
                });
            }
        }
    }
    results.retain(|found| found.url.starts_with("https://") || found.url.starts_with("http://"));
    results.truncate(PER_PROVIDER);
    Ok(results)
}

fn mcp_failure(detail: impl std::fmt::Display) -> Error {
    Error::msg(format!("DuckDuckGo search failed: {detail}"))
}

pub(crate) fn call_over_stdio(mut command: Command, call: &McpCall) -> Result<String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(mcp_failure)?;
    let (sender, lines) = mpsc::channel();
    let output = child.stdout.take().map(BufReader::new);
    std::thread::spawn(move || {
        for line in output
            .into_iter()
            .flat_map(|output| output.lines().map_while(std::io::Result::ok))
        {
            if sender.send(line).is_err() {
                return;
            }
        }
    });
    let deadline = Instant::now() + call.timeout;
    let result = match child.stdin.take() {
        Some(mut input) => converse(&mut input, &lines, call, deadline),
        None => Err(mcp_failure("no input")),
    };
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn converse(
    input: &mut impl Write,
    lines: &Receiver<String>,
    call: &McpCall,
    deadline: Instant,
) -> Result<String> {
    let mut send = |message: Value| {
        writeln!(input, "{message}")
            .and_then(|()| input.flush())
            .map_err(mcp_failure)
    };
    send(json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "storyloom", "version": env!("CARGO_PKG_VERSION") } },
    }))?;
    reply(lines, 1, deadline)?;
    send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))?;
    send(json!({
        "jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": { "name": call.tool, "arguments": call.arguments },
    }))?;
    let result = reply(lines, 2, deadline)?;
    let text: String = result["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| part["text"].as_str())
        .collect();
    if result["isError"] == true {
        return Err(mcp_failure(text));
    }
    Ok(text)
}

fn reply(lines: &Receiver<String>, id: u64, deadline: Instant) -> Result<Value> {
    loop {
        let line = lines
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| mcp_failure("the search server stopped answering"))?;
        let Ok(mut message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["id"] != id {
            continue;
        }
        if let Some(error) = message.get("error") {
            return Err(mcp_failure(
                error["message"].as_str().unwrap_or("unknown error"),
            ));
        }
        return Ok(message["result"].take());
    }
}

pub fn urlencoding(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::runners::{ProcessOutput, StdProcessRunner};
    use std::sync::Mutex;

    /// Answers duckduckgo-mcp-server installs and searches.
    pub(crate) fn fake_duckduckgo(call: &McpCall) -> Result<String> {
        assert!(call.env.contains(&("DDG_REF_URL_THRESHOLD", "0")));
        assert_eq!(call.tool, "search");
        Ok("Found 1 search results:\n\n1. Duck docs\n   URL: https://duck.example/\n   Summary: A page\n".into())
    }

    pub(crate) fn mark_installed(paths: &AppPaths) {
        let root = paths.runners_dir().join("duckduckgo-mcp");
        let python = venv_python(&root.join("venv"));
        std::fs::create_dir_all(python.parent().unwrap()).unwrap();
        std::fs::write(python, "").unwrap();
        std::fs::write(root.join("installed"), DUCKDUCKGO_PACKAGE).unwrap();
    }

    struct Web {
        duck: Mutex<String>,
        brave: Option<String>,
        pip: i32,
        calls: Mutex<Vec<String>>,
    }

    impl Downloader for Web {
        fn download(&self, _url: &str, _dest: &Path) -> Result<u64> {
            Ok(0)
        }
        fn get_text_with_header(&self, url: &str, header: &str, value: &str) -> Result<String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("{url} {header}={value}"));
            self.brave
                .clone()
                .ok_or_else(|| Error::msg("brave is down"))
        }
    }

    impl ProcessRunner for Web {
        fn run_env(
            &self,
            program: &str,
            args: &[String],
            _cwd: Option<&PathBuf>,
            _env: &[(String, String)],
        ) -> Result<ProcessOutput> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("{program} {}", args.join(" ")));
            let status = if args[0] == "venv" {
                let python = venv_python(Path::new(args.last().unwrap()));
                std::fs::create_dir_all(python.parent().unwrap()).unwrap();
                std::fs::write(python, "").unwrap();
                0
            } else {
                self.pip
            };
            Ok(ProcessOutput {
                status,
                stdout: String::new(),
                stderr: "noise\nno network\n".into(),
            })
        }
        fn call_mcp_tool(&self, call: &McpCall) -> Result<String> {
            fake_duckduckgo(call)?;
            assert!(call.program.is_file());
            self.calls
                .lock()
                .unwrap()
                .push(format!("duck {}", call.arguments["query"]));
            Ok(self.duck.lock().unwrap().clone())
        }
    }

    fn web() -> Web {
        Web {
            duck: Mutex::new("Found 2 search results:\n\n1. Docs\n   URL: https://example.com/\n   Summary: A page\n\n2. Duck. Two\n   URL: https://duck.example/\n   Summary: Two\n".into()),
            brave: Some(r#"{"web":{"results":[{"title":"Same","url":"https://example.com/","description":"x"},{"title":"Brave","url":"https://brave.example/","description":"y"}]}}"#.into()),
            pip: 0,
            calls: Mutex::default(),
        }
    }

    fn home() -> (tempfile::TempDir, AppPaths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        mark_installed(&paths);
        (dir, paths)
    }

    fn run(
        paths: &AppPaths,
        web: &Web,
        settings: &Settings,
        query: &str,
        only: Option<&str>,
    ) -> Result<Value> {
        search(
            &Host {
                paths,
                downloader: web,
                processes: web,
            },
            settings,
            query,
            only,
        )
    }

    fn both() -> Settings {
        Settings {
            brave_search_enabled: true,
            brave_api_key: "key".into(),
            ..Settings::default()
        }
    }

    fn titles(found: &Value) -> Vec<String> {
        found
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["title"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn searches_duckduckgo_by_default() {
        let (_dir, paths) = home();
        let web = web();
        let found = run(&paths, &web, &Settings::default(), "docs page", None).unwrap();
        assert_eq!(titles(&found), ["Docs", "Duck. Two"]);
        assert_eq!(found[0]["snippet"], "A page");
        assert_eq!(found[0]["provider"], "duckduckgo");
        assert_eq!(*web.calls.lock().unwrap(), ["duck \"docs page\""]);
        assert!(run(&paths, &web, &Settings::default(), " ", None).is_err());
    }

    #[test]
    fn installs_the_duckduckgo_server_once() {
        let (_dir, paths) = home();
        let uv = paths
            .runners_dir()
            .join("python")
            .join(format!("uv-{}", crate::python_env::UV_VERSION));
        std::fs::create_dir_all(&uv).unwrap();
        std::fs::write(uv.join(if cfg!(windows) { "uv.exe" } else { "uv" }), "uv").unwrap();
        let root = paths.runners_dir().join("duckduckgo-mcp");
        std::fs::write(root.join("installed"), "old").unwrap();
        let mut web = web();
        web.pip = 1;
        let error = run(&paths, &web, &Settings::default(), "docs", None)
            .unwrap_err()
            .to_string();
        assert_eq!(
            error,
            "DuckDuckGo search could not be installed: no network"
        );
        web.pip = 0;
        run(&paths, &web, &Settings::default(), "docs", None).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("installed")).unwrap(),
            DUCKDUCKGO_PACKAGE
        );
        web.calls.lock().unwrap().clear();
        run(&paths, &web, &Settings::default(), "docs", None).unwrap();
        assert_eq!(web.calls.lock().unwrap().len(), 1);
    }

    #[test]
    fn merges_every_provider_that_is_on() {
        let (_dir, paths) = home();
        let web = web();
        let found = run(&paths, &web, &both(), "docs", None).unwrap();
        assert_eq!(titles(&found), ["Docs", "Duck. Two", "Brave"]);
        assert!(web.calls.lock().unwrap()[1].ends_with("q=docs X-Subscription-Token=key"));
        assert_eq!(
            titles(&run(&paths, &web, &both(), "docs", Some("Brave")).unwrap()),
            ["Same", "Brave"]
        );
        let shown = status(&both());
        assert_eq!(shown["providers"][1]["key_saved"], true);
        assert!(!shown.to_string().contains("\"key\""));
    }

    #[test]
    fn the_master_switch_turns_off_every_provider() {
        let (_dir, paths) = home();
        let web = web();
        let off = Settings {
            web_search_enabled: false,
            ..both()
        };
        assert!(active(&off).is_empty());
        for only in [None, Some("brave")] {
            assert!(run(&paths, &web, &off, "docs", only)
                .unwrap()
                .as_str()
                .unwrap()
                .contains("Web search is off"));
        }
        let shown = status(&off);
        assert_eq!(shown["enabled"], false);
        assert!(shown["providers"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item["enabled"] == false));
        assert!(web.calls.lock().unwrap().is_empty());
    }

    #[test]
    fn explains_missing_providers_and_keys() {
        let (_dir, paths) = home();
        let web = web();
        let text = |settings: &Settings, only| {
            run(&paths, &web, settings, "docs", only)
                .unwrap()
                .as_str()
                .unwrap()
                .to_string()
        };
        let none = Settings {
            duckduckgo_search_enabled: false,
            ..Settings::default()
        };
        assert!(text(&none, None).contains("No web search provider"));
        assert!(text(&none, Some("brave")).contains("brave is off"));
        assert!(text(&none, Some("other")).contains("Unknown web search provider"));
        let keyless = Settings {
            brave_search_enabled: true,
            ..none
        };
        assert!(text(&keyless, None).contains("Brave Search key is missing"));
        let fallback = Settings {
            duckduckgo_search_enabled: true,
            ..keyless
        };
        assert_eq!(
            titles(&run(&paths, &web, &fallback, "docs", None).unwrap()),
            ["Docs", "Duck. Two"]
        );
    }

    #[test]
    fn one_failing_provider_leaves_the_others() {
        let (_dir, paths) = home();
        let mut web = web();
        web.brave = None;
        assert_eq!(
            titles(&run(&paths, &web, &both(), "docs", None).unwrap()),
            ["Docs", "Duck. Two"]
        );
        *web.duck.lock().unwrap() = "DuckDuckGo blocked or challenged the search request (HTTP 202) using the httpx backend.".into();
        let error = run(&paths, &web, &both(), "docs", None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("(HTTP 202)"), "{error}");
        web.brave = Some("not json".into());
        assert_eq!(run(&paths, &web, &both(), "docs", None).unwrap(), json!([]));
        assert_eq!(web.download("", Path::new("")).unwrap(), 0);
    }

    #[test]
    fn reads_duckduckgo_server_text() {
        assert!(
            duckduckgo_results("No results were found for your search query.")
                .unwrap()
                .is_empty()
        );
        assert!(duckduckgo_results("An error occurred while searching: x").is_err());
        assert!(duckduckgo_results("DuckDuckGo failed")
            .unwrap_err()
            .to_string()
            .contains("HTTP ?"));
        let odd = "   URL: https://lost.example/\n   Summary: lost\nNote. text\n1. Token\n   URL: ref://abc\n2. Plain\n   URL: http://plain.example/";
        let found = duckduckgo_results(odd).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].title, "Plain");
        let many: String = (1..9)
            .map(|n| format!("{n}. T\n   URL: https://e{n}.example/\n"))
            .collect();
        assert_eq!(duckduckgo_results(&many).unwrap().len(), PER_PROVIDER);
    }

    fn call() -> McpCall {
        McpCall {
            program: "missing-storyloom-server".into(),
            args: Vec::new(),
            env: DUCKDUCKGO_ENV,
            tool: "search",
            arguments: json!({}),
            timeout: Duration::from_secs(5),
        }
    }

    fn talk(replies: &[&str]) -> Result<String> {
        let (sender, lines) = mpsc::channel();
        for reply in replies {
            sender.send(reply.to_string()).unwrap();
        }
        drop(sender);
        converse(
            &mut Vec::new(),
            &lines,
            &call(),
            Instant::now() + Duration::from_secs(1),
        )
    }

    #[test]
    fn speaks_mcp_to_the_server() {
        let ready = r#"{"jsonrpc":"2.0","id":1,"result":{}}"#;
        let answer =
            r#"{"jsonrpc":"2.0","id":2,"result":{"content":[{"type":"text","text":"hi"}]}}"#;
        assert_eq!(
            talk(&[
                "noise",
                ready,
                r#"{"method":"notifications/message"}"#,
                answer
            ])
            .unwrap(),
            "hi"
        );
        assert!(talk(&[ready])
            .unwrap_err()
            .to_string()
            .contains("stopped answering"));
        assert!(talk(&[r#"{"id":1,"error":{"message":"nope"}}"#])
            .unwrap_err()
            .to_string()
            .contains("nope"));
        let failed = r#"{"id":2,"result":{"isError":true,"content":[{"text":"bad"}]}}"#;
        assert!(talk(&[ready, failed])
            .unwrap_err()
            .to_string()
            .contains("bad"));
        assert!(StdProcessRunner.call_mcp_tool(&call()).is_err());
        struct Plain;
        impl ProcessRunner for Plain {
            fn run_env(
                &self,
                _: &str,
                _: &[String],
                _: Option<&PathBuf>,
                _: &[(String, String)],
            ) -> Result<ProcessOutput> {
                Err(Error::msg("unused"))
            }
        }
        assert!(Plain.call_mcp_tool(&call()).is_err());
        assert!(Plain.run("", &[], None).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn runs_a_server_process_over_stdio() {
        let script = r#"read a; echo '{"id":1,"result":{}}'; read b; read c; echo "{\"id\":2,\"result\":{\"content\":[{\"text\":\"$DDG_REF_URL_THRESHOLD\"}]}}"; sleep 5"#;
        let mut server = call();
        server.program = "sh".into();
        server.args = vec!["-c".into(), script.into()];
        assert_eq!(StdProcessRunner.call_mcp_tool(&server).unwrap(), "0");
    }
}
