use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::ModelFormat;
use crate::error::{Error, Result};
use crate::generate::{clean_output, mlx_uses_vlm, text_weights, GenerateResult};
use crate::hardware::{gpu_launch_env, DeviceKind};
use crate::models::InstalledModel;
use crate::paths::AppPaths;
use crate::runners::{CancelCheck, InstalledRunner};
use crate::settings::Settings;

pub const MODEL_KEEP_MS: u64 = 5 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct WarmStamp {
    model_id: String,
    kept_at_ms: u64,
}

struct HeldModel {
    key: String,
    child: Child,
    port: Option<u16>,
    python_ready: bool,
    lines: Option<Receiver<String>>,
    last_used: Instant,
    estimated_bytes: u64,
}

static HELD: Mutex<Option<HeldModel>> = Mutex::new(None);

#[derive(Debug, Clone, Default)]
pub struct HeldSnapshot {
    pub model_id: String,
    pub bytes: u64,
    pub pid: u32,
}

// MLX holds HELD during generation, so scheduling reads this separate snapshot.
static SNAPSHOT: Mutex<Option<HeldSnapshot>> = Mutex::new(None);

fn remember_snapshot(model: &InstalledModel, pid: u32, bytes: u64) {
    if let Ok(mut snapshot) = SNAPSHOT.lock() {
        *snapshot = Some(HeldSnapshot {
            model_id: model.id.clone(),
            bytes,
            pid,
        });
    }
    crate::scheduler::attach_process(pid);
}

pub fn held_snapshot() -> HeldSnapshot {
    SNAPSHOT
        .lock()
        .ok()
        .and_then(|snapshot| snapshot.clone())
        .unwrap_or_default()
}

#[cfg(test)]
static HELD_TEST: Mutex<()> = Mutex::new(());

#[cfg(test)]
fn held_test_guard() -> (
    std::sync::MutexGuard<'static, ()>,
    std::sync::RwLockReadGuard<'static, ()>,
) {
    let held = HELD_TEST
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    let processes = crate::owned::TEST_PROCESS_LOCK
        .read()
        .unwrap_or_else(|poison| poison.into_inner());
    (held, processes)
}

pub fn keep_ms() -> u64 {
    std::env::var("STORYLOOM_MODEL_KEEP_MS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(MODEL_KEEP_MS)
}

pub fn model_is_held(model_id: &str) -> bool {
    held_matches(model_id)
}

pub fn held_model_ids() -> Vec<String> {
    let Ok(mut held) = HELD.lock() else {
        return Vec::new();
    };
    unload_if_stale(&mut held);
    held.as_ref()
        .and_then(|item| item.key.split('|').next())
        .filter(|id| !id.is_empty())
        .map(|id| vec![id.to_string()])
        .unwrap_or_default()
}

pub fn held_memory_bytes() -> u64 {
    let Ok(mut held) = HELD.lock() else {
        return 0;
    };
    unload_if_stale(&mut held);
    held.as_ref()
        .and_then(|item| process_rss_bytes(item.child.id()))
        .unwrap_or(0)
}

/// Estimated memory of the held chat model, including its files and context cache.
pub fn held_estimated_bytes() -> u64 {
    if crate::scheduler::enabled() {
        let held = held_snapshot();
        return if held.pid == 0 {
            0
        } else {
            held.bytes.max(process_rss_bytes(held.pid).unwrap_or(0))
        };
    }
    let Ok(mut held) = HELD.lock() else {
        return 0;
    };
    unload_if_stale(&mut held);
    if let Some(item) = held.as_mut() {
        if child_alive(item) {
            return item
                .estimated_bytes
                .max(process_rss_bytes(item.child.id()).unwrap_or(0));
        }
    }
    0
}

pub fn release_model() {
    if let Ok(mut held) = HELD.lock() {
        drop_held(&mut held);
    }
}

pub fn model_is_warm(paths: &AppPaths, model_id: &str) -> bool {
    let Ok(text) = std::fs::read_to_string(warm_path(paths)) else {
        return false;
    };
    let Ok(stamp) = serde_json::from_str::<WarmStamp>(&text) else {
        return false;
    };
    stamp.model_id == model_id && now_ms().saturating_sub(stamp.kept_at_ms) < keep_ms()
}

pub fn remember_warm(paths: &AppPaths, model_id: &str) -> Result<()> {
    let stamp = WarmStamp {
        model_id: model_id.to_string(),
        kept_at_ms: now_ms(),
    };
    std::fs::write(warm_path(paths), serde_json::to_vec(&stamp)?)?;
    Ok(())
}

pub fn generate_kept<F>(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
    on_ready: &mut dyn FnMut() -> Result<()>,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<Option<GenerateResult>>
where
    F: FnMut(&str) -> Result<()>,
{
    match model.format {
        ModelFormat::Gguf | ModelFormat::Vision => generate_gguf(
            runner,
            model,
            prompt,
            None,
            None,
            settings,
            device,
            cancel,
            on_chunk,
            on_ready,
            on_progress,
        ),
        ModelFormat::Mlx => generate_mlx(
            runner,
            model,
            None,
            prompt,
            None,
            None,
            settings,
            device,
            cancel,
            on_chunk,
            on_ready,
            on_progress,
        ),
        _ => Ok(None),
    }
}

pub fn generate_kept_chat<F>(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    turns: &[crate::chats::ChatTurn],
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
    on_ready: &mut dyn FnMut() -> Result<()>,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<Option<GenerateResult>>
where
    F: FnMut(&str) -> Result<()>,
{
    match model.format {
        ModelFormat::Gguf | ModelFormat::Vision => generate_gguf(
            runner,
            model,
            prompt,
            Some(turns),
            None,
            settings,
            device,
            cancel,
            on_chunk,
            on_ready,
            on_progress,
        ),
        ModelFormat::Mlx => generate_mlx(
            runner,
            model,
            None,
            prompt,
            Some(turns),
            None,
            settings,
            device,
            cancel,
            on_chunk,
            on_ready,
            on_progress,
        ),
        _ => Ok(None),
    }
}

/// Runs one chat-template turn with tools and stores the reply in `chat`.
pub fn generate_kept_tools(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    chat: &mut crate::tool_chat::ToolChat,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_ready: &mut dyn FnMut() -> Result<()>,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<Option<GenerateResult>> {
    let mut ignore = |_: &str| Ok(());
    match model.format {
        ModelFormat::Gguf | ModelFormat::Vision => generate_gguf(
            runner,
            model,
            prompt,
            None,
            Some(chat),
            settings,
            device,
            cancel,
            &mut ignore,
            on_ready,
            on_progress,
        ),
        ModelFormat::Mlx => generate_mlx(
            runner,
            model,
            None,
            prompt,
            None,
            Some(chat),
            settings,
            device,
            cancel,
            &mut ignore,
            on_ready,
            on_progress,
        ),
        _ => Ok(None),
    }
}

/// Reads an image with the loaded MLX-VLM model.
pub fn generate_kept_image(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    image: &Path,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
) -> Result<Option<GenerateResult>> {
    let result = generate_mlx(
        runner,
        model,
        Some(image),
        prompt,
        None,
        None,
        settings,
        device,
        cancel,
        &mut |_: &str| Ok(()),
        &mut || Ok(()),
        &mut |_| Ok(()),
    );
    if cancel.cancelled() {
        release_model();
        return Err(Error::msg(crate::scheduler::STOPPED));
    }
    result
}

pub fn load_percent(rss_bytes: u64, model_bytes: u64) -> u8 {
    if model_bytes == 0 {
        return 0;
    }
    let percent = rss_bytes.saturating_mul(100) / model_bytes;
    percent.min(99) as u8
}

pub(crate) fn process_rss_bytes(pid: u32) -> Option<u64> {
    #[cfg(unix)]
    {
        let output = Command::new("/bin/ps")
            .args(["-o", "rss=", "-p", &pid.to_string()])
            .output()
            .ok()?;
        let kb: u64 = String::from_utf8_lossy(&output.stdout)
            .trim()
            .parse()
            .ok()?;
        Some(kb.saturating_mul(1024))
    }
    #[cfg(windows)]
    {
        windows_working_set(pid)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

#[cfg(windows)]
fn windows_working_set(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut counters = PROCESS_MEMORY_COUNTERS {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
            ..PROCESS_MEMORY_COUNTERS::default()
        };
        let ok = GetProcessMemoryInfo(handle, &mut counters, counters.cb);
        CloseHandle(handle);
        if ok == 0 {
            None
        } else {
            Some(counters.WorkingSetSize as u64)
        }
    }
}

fn shown_load_percent(rss_bytes: Option<u64>, model_bytes: u64, elapsed: Duration) -> u8 {
    let measured = rss_bytes
        .map(|rss| load_percent(rss, model_bytes))
        .unwrap_or(0);
    let floor = if elapsed < Duration::from_millis(400) {
        0
    } else {
        ((elapsed.as_secs_f32() * 12.0) as u8).min(95)
    };
    measured.max(floor).min(99)
}

fn report_load(
    pid: u32,
    model_bytes: u64,
    started: Instant,
    last: &mut u8,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<()> {
    let percent = shown_load_percent(process_rss_bytes(pid), model_bytes, started.elapsed());
    if percent != *last {
        *last = percent;
        on_progress(percent)?;
    }
    Ok(())
}

fn model_bytes(model: &InstalledModel) -> u64 {
    if model.size_bytes > 0 {
        return model.size_bytes;
    }
    std::fs::metadata(&model.path)
        .map(|meta| meta.len())
        .unwrap_or(0)
}

fn health_client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap_or_else(|_| reqwest::blocking::Client::new())
}

fn generate_gguf<F>(
    runner: &InstalledRunner,
    model: &InstalledModel,
    prompt: &str,
    turns: Option<&[crate::chats::ChatTurn]>,
    tool_chat: Option<&mut crate::tool_chat::ToolChat>,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
    on_ready: &mut dyn FnMut() -> Result<()>,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<Option<GenerateResult>>
where
    F: FnMut(&str) -> Result<()>,
{
    let Some(server) = sibling_binary(runner, "llama-server") else {
        return Ok(None);
    };
    let key = resident_key(model, settings, device);
    let (port, fresh, pid) = {
        let mut held = HELD
            .lock()
            .map_err(|_| Error::msg("model holder is unavailable"))?;
        unload_if_stale(&mut held);
        let reusable = held.as_mut().is_some_and(|item| {
            key_fits(&item.key, &key) && item.port.is_some() && child_alive(item)
        });
        if reusable {
            held.as_mut().unwrap().last_used = Instant::now();
            (
                held.as_ref().unwrap().port.unwrap(),
                false,
                held.as_ref().unwrap().child.id(),
            )
        } else {
            drop_held(&mut held);
            let port = free_port()?;
            let child = start_llama_server(&server, model, settings, device, port)?;
            let pid = child.id();
            *held = Some(HeldModel {
                key: key.clone(),
                child,
                port: Some(port),
                python_ready: false,
                lines: None,
                last_used: Instant::now(),
                estimated_bytes: crate::context_limit::text_bytes(
                    crate::resources::chat_model_bytes(model),
                    settings.context_length,
                ),
            });
            remember_snapshot(model, pid, held.as_ref().unwrap().estimated_bytes);
            (port, true, pid)
        }
    };
    crate::scheduler::attach_process(pid);
    let waited = if fresh {
        wait_for_health(port, cancel, pid, model_bytes(model), on_progress)
    } else {
        wait_for_health(port, cancel, pid, model_bytes(model), &mut |_| Ok(()))
    };
    if let Err(err) = waited {
        let mut held = HELD
            .lock()
            .map_err(|_| Error::msg("model holder is unavailable"))?;
        drop_held(&mut held);
        return Err(err);
    }
    on_ready()?;
    crate::scheduler::start_pacing();
    let text = if let Some(chat) = tool_chat {
        chat.reply = stream_tools(port, chat, settings, cancel)?;
        chat.reply.content.clone()
    } else if let Some(turns) = turns {
        stream_chat(port, turns, settings, cancel, on_chunk)?
    } else if crate::thinking::enabled(settings).is_some() {
        let turn = crate::chats::ChatTurn {
            role: "user".into(),
            content: prompt.into(),
        };
        stream_chat(port, &[turn], settings, cancel, on_chunk)?
    } else {
        stream_completion(port, prompt, settings, cancel, on_chunk)?
    };
    remember_held_use();
    Ok(Some(GenerateResult {
        text,
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
        stopped: cancel.cancelled(),
    }))
}

fn generate_mlx<F>(
    runner: &InstalledRunner,
    model: &InstalledModel,
    image: Option<&Path>,
    prompt: &str,
    turns: Option<&[crate::chats::ChatTurn]>,
    tool_chat: Option<&mut crate::tool_chat::ToolChat>,
    settings: &Settings,
    device: DeviceKind,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
    on_ready: &mut dyn FnMut() -> Result<()>,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<Option<GenerateResult>>
where
    F: FnMut(&str) -> Result<()>,
{
    let python = crate::runners::sibling_python(&runner.binary)
        .ok()
        .filter(|path| python_can_run(path));
    let Some(python) = python else {
        return Ok(None);
    };
    if !model.path.is_dir() {
        return Ok(None);
    }
    let key = resident_key(model, settings, device);
    let mut held = HELD
        .lock()
        .map_err(|_| Error::msg("model holder is unavailable"))?;
    unload_if_stale(&mut held);
    let ready = held.as_mut().is_some_and(|item| {
        // The MLX worker does not size itself to the context length.
        (item.key == key || (image.is_some() && key_fits(&item.key, &key)))
            && item.python_ready
            && child_alive(item)
    });
    if !ready {
        drop_held(&mut held);
        let mut child = start_mlx_worker(&python, model, device)?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| Error::msg("the model worker is not ready"))?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if tx.send(line.clone()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        *held = Some(HeldModel {
            key,
            child,
            port: None,
            python_ready: false,
            lines: Some(rx),
            last_used: Instant::now(),
            estimated_bytes: crate::context_limit::text_bytes(
                crate::resources::chat_model_bytes(model),
                settings.context_length,
            ),
        });
    }
    if !ready {
        if let Some(item) = held.as_ref() {
            remember_snapshot(model, item.child.id(), item.estimated_bytes);
        }
        wait_for_mlx_ready(
            held.as_mut().unwrap(),
            model_bytes(model),
            cancel,
            on_progress,
        )?;
        if let Some(item) = held.as_mut() {
            item.python_ready = true;
        }
    }
    on_ready()?;
    if let Some(item) = held.as_ref() {
        crate::scheduler::attach_process(item.child.id());
    }
    crate::scheduler::start_pacing();
    let text = stream_mlx_worker(
        held.as_mut().unwrap(),
        image,
        prompt,
        turns,
        tool_chat,
        settings,
        cancel,
        on_chunk,
    )?;
    if let Some(item) = held.as_mut() {
        item.python_ready = true;
        item.last_used = Instant::now();
    }
    Ok(Some(GenerateResult {
        text,
        device,
        runner_id: runner.id.clone(),
        model_id: model.id.clone(),
        offline: true,
        stopped: cancel.cancelled(),
    }))
}

pub fn completion_content(line: &str) -> Option<String> {
    let payload = line.strip_prefix("data: ")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    value
        .get("content")
        .and_then(|item| item.as_str())
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

pub fn chat_content(line: &str) -> Option<String> {
    let payload = line.strip_prefix("data: ")?.trim();
    if payload.is_empty() || payload == "[DONE]" {
        return None;
    }
    let value: serde_json::Value = serde_json::from_str(payload).ok()?;
    value
        .pointer("/choices/0/delta/content")
        .and_then(|item| item.as_str())
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn warm_path(paths: &AppPaths) -> PathBuf {
    paths.home.join("model-warm.json")
}

fn held_matches(model_id: &str) -> bool {
    let Ok(mut held) = HELD.lock() else {
        return false;
    };
    unload_if_stale(&mut held);
    held.as_mut()
        .is_some_and(|item| item.key.starts_with(&format!("{model_id}|")) && child_alive(item))
}

fn resident_key(model: &InstalledModel, settings: &Settings, device: DeviceKind) -> String {
    format!(
        "{}|{}|{}|{}|{}",
        model.id,
        model.path.display(),
        settings.context_length,
        match device {
            DeviceKind::Gpu => "gpu",
            DeviceKind::Cpu => "cpu",
        },
        settings.gpu_id
    )
}

/// A server loaded with a larger context can answer a request that needs less.
fn key_fits(held: &str, wanted: &str) -> bool {
    if held == wanted {
        return true;
    }
    let held: Vec<&str> = held.rsplitn(4, '|').collect();
    let wanted: Vec<&str> = wanted.rsplitn(4, '|').collect();
    held.len() == 4
        && wanted.len() == 4
        && held[0] == wanted[0]
        && held[1] == wanted[1]
        && held[3] == wanted[3]
        && matches!(
            (held[2].parse::<u32>(), wanted[2].parse::<u32>()),
            (Ok(have), Ok(need)) if have >= need
        )
}

fn python_can_run(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|meta| meta.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(windows)]
    {
        path.extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
    }
    #[cfg(not(any(unix, windows)))]
    {
        true
    }
}

fn sibling_binary(runner: &InstalledRunner, name: &str) -> Option<PathBuf> {
    let dir = runner.binary.parent()?;
    let path = dir.join(name);
    if path.is_file() {
        return Some(path);
    }
    #[cfg(windows)]
    {
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".exe") && !lower.ends_with(".cmd") && !lower.ends_with(".bat") {
            for extension in ["exe", "cmd", "bat"] {
                let candidate = dir.join(format!("{name}.{extension}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

fn hide_windows_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    {
        let _ = command;
    }
}

fn free_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    Ok(listener.local_addr()?.port())
}

fn start_llama_server(
    server: &Path,
    model: &InstalledModel,
    settings: &Settings,
    device: DeviceKind,
    port: u16,
) -> Result<Child> {
    let ngl = match device {
        DeviceKind::Gpu => "99",
        DeviceKind::Cpu => "0",
    };
    let mut command = Command::new(server);
    command
        .args([
            "-m",
            &text_weights(model)?.to_string_lossy(),
            "-c",
            &settings.context_length.to_string(),
            "-ngl",
            ngl,
            "--threads",
            &crate::resources::inference_threads(),
            "--threads-batch",
            &crate::resources::inference_threads(),
            "--host",
            "127.0.0.1",
            "--port",
            &port.to_string(),
            "--offline",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(
            std::fs::File::create(server_log_path(port)).map_err(Error::from)?,
        ));
    hide_windows_console(&mut command);
    for (key, value) in gpu_launch_env(settings, device) {
        command.env(key, value);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let child = command.spawn().map_err(Error::from)?;
    crate::owned::remember(child.id());
    Ok(child)
}

fn wait_for_health(
    port: u16,
    cancel: &dyn CancelCheck,
    pid: u32,
    model_bytes: u64,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<()> {
    let url = format!("http://127.0.0.1:{port}/health");
    let client = health_client();
    let started = Instant::now();
    let mut last = 0;
    while started.elapsed() < Duration::from_secs(180) {
        if cancel.cancelled() {
            return Err(Error::msg("generation stopped"));
        }
        if let Some(detail) = held_exit_detail(pid, port) {
            return Err(Error::msg(detail));
        }
        if process_exited(pid) {
            if let Some(detail) = held_exit_detail(pid, port) {
                return Err(Error::msg(detail));
            }
            let detail = server_log_tail(port);
            if detail.is_empty() {
                return Err(Error::msg("the model stopped while loading"));
            }
            return Err(Error::msg(format!(
                "the model stopped while loading: {detail}"
            )));
        }
        report_load(pid, model_bytes, started, &mut last, on_progress)?;
        if let Ok(response) = client.get(&url).send() {
            if response.status().is_success() {
                on_progress(100)?;
                return Ok(());
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    Err(Error::msg("the model did not finish loading"))
}

fn server_log_path(port: u16) -> PathBuf {
    std::env::temp_dir().join(format!("storyloom-llama-server-{port}.log"))
}

fn process_exited(pid: u32) -> bool {
    #[cfg(windows)]
    {
        !crate::owned::process_alive(pid)
    }
    #[cfg(not(windows))]
    {
        let Ok(output) = Command::new("/bin/ps")
            .args(["-o", "stat=", "-p", &pid.to_string()])
            .output()
        else {
            return false;
        };
        let stat = String::from_utf8_lossy(&output.stdout);
        let stat = stat.trim();
        stat.is_empty() || stat.starts_with('Z')
    }
}

fn held_exit_detail(pid: u32, port: u16) -> Option<String> {
    let mut held = HELD.lock().ok()?;
    let item = held.as_mut()?;
    if item.child.id() != pid {
        return None;
    }
    let status = item.child.try_wait().ok().flatten()?;
    let detail = server_log_tail(port);
    if detail.is_empty() {
        Some(format!("the model stopped while loading ({status})"))
    } else {
        Some(format!("the model stopped while loading: {detail}"))
    }
}

fn server_log_tail(port: u16) -> String {
    let Ok(text) = std::fs::read_to_string(server_log_path(port)) else {
        return String::new();
    };
    text.lines()
        .rev()
        .map(str::trim)
        .find(|line| {
            let lower = line.to_ascii_lowercase();
            lower.contains("error") || lower.contains("failed") || lower.contains("unknown model")
        })
        .or_else(|| {
            text.lines()
                .rev()
                .map(str::trim)
                .find(|line| !line.is_empty())
        })
        .unwrap_or("")
        .chars()
        .take(240)
        .collect()
}

fn wait_for_mlx_ready(
    held: &mut HeldModel,
    model_bytes: u64,
    cancel: &dyn CancelCheck,
    on_progress: &mut dyn FnMut(u8) -> Result<()>,
) -> Result<()> {
    let started = Instant::now();
    let mut last = 0;
    while started.elapsed() < Duration::from_secs(180) {
        if cancel.cancelled() {
            return Err(Error::msg("generation stopped"));
        }
        report_load(
            held.child.id(),
            model_bytes,
            started,
            &mut last,
            on_progress,
        )?;
        let lines = held
            .lines
            .as_ref()
            .ok_or_else(|| Error::msg("the model worker is not ready"))?;
        match lines.recv_timeout(Duration::from_millis(150)) {
            Ok(text) => {
                let trimmed = text.trim_end_matches(['\n', '\r']);
                if trimmed == "STORYLOOM_READY" {
                    on_progress(100)?;
                    return Ok(());
                }
                if let Some(error) = trimmed.strip_prefix("STORYLOOM_ERROR ") {
                    return Err(Error::msg(error.to_string()));
                }
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Error::msg("the model worker stopped"));
            }
        }
    }
    Err(Error::msg("the model did not finish loading"))
}

fn stream_completion<F>(
    port: u16,
    prompt: &str,
    settings: &Settings,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
) -> Result<String>
where
    F: FnMut(&str) -> Result<()>,
{
    let client = reqwest::blocking::Client::new();
    let body = serde_json::json!({
        "prompt": prompt,
        "n_predict": settings.max_tokens,
        "temperature": settings.temperature,
        "top_p": settings.top_p,
        "top_k": settings.top_k,
        "stream": true,
    })
    .to_string();
    let mut response = client
        .post(format!("http://127.0.0.1:{port}/completion"))
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|err| Error::msg(format!("local generation failed: {err}")))?;
    if !response.status().is_success() {
        return Err(Error::msg("local generation failed"));
    }
    let mut collected = String::new();
    let mut reader = BufReader::new(&mut response);
    let mut line = String::new();
    loop {
        if cancel.cancelled() {
            break;
        }
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        if let Some(chunk) = completion_content(&line) {
            collected.push_str(&chunk);
            on_chunk(&chunk)?;
        }
    }
    let text = clean_output(&collected, prompt);
    if text.is_empty() && !cancel.cancelled() {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(text)
}

fn stream_chat<F>(
    port: u16,
    turns: &[crate::chats::ChatTurn],
    settings: &Settings,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
) -> Result<String>
where
    F: FnMut(&str) -> Result<()>,
{
    let client = reqwest::blocking::Client::new();
    let mut body = serde_json::json!({
        "messages": turns,
        "max_tokens": settings.max_tokens,
        "temperature": settings.temperature,
        "top_p": settings.top_p,
        "top_k": settings.top_k,
        "stream": true,
    });
    if let Some(kwargs) = crate::thinking::template_kwargs(settings) {
        body["chat_template_kwargs"] = kwargs;
    }
    let body = body.to_string();
    let mut response = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .header("Content-Type", "application/json")
        .body(body)
        .send()
        .map_err(|err| Error::msg(format!("local generation failed: {err}")))?;
    if !response.status().is_success() {
        return Err(Error::msg("local generation failed"));
    }
    let mut collected = String::new();
    let mut reader = BufReader::new(&mut response);
    let mut line = String::new();
    loop {
        if cancel.cancelled() {
            break;
        }
        line.clear();
        let read = reader.read_line(&mut line)?;
        if read == 0 {
            break;
        }
        if let Some(chunk) = chat_content(&line) {
            collected.push_str(&chunk);
            on_chunk(&chunk)?;
        }
    }
    #[cfg(windows)]
    let text = clean_output(&collected, "");
    #[cfg(not(windows))]
    let text = collected.trim().to_string();
    if text.is_empty() && !cancel.cancelled() {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(text)
}

fn stream_tools(
    port: u16,
    chat: &crate::tool_chat::ToolChat,
    settings: &Settings,
    cancel: &dyn CancelCheck,
) -> Result<crate::tool_chat::ToolReply> {
    let client = reqwest::blocking::Client::new();
    let mut response = client
        .post(format!("http://127.0.0.1:{port}/v1/chat/completions"))
        .header("Content-Type", "application/json")
        .body(chat.request_body(settings).to_string())
        .send()
        .map_err(|err| Error::msg(format!("local generation failed: {err}")))?;
    if !response.status().is_success() {
        let detail = response.text().unwrap_or_default();
        return Err(Error::msg(format!(
            "local generation failed: {}",
            detail.trim()
        )));
    }
    let mut collector = crate::tool_chat::StreamCollector::default();
    let mut reader = BufReader::new(&mut response);
    let mut line = String::new();
    loop {
        if cancel.cancelled() {
            return Ok(crate::tool_chat::ToolReply::default());
        }
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        collector.feed(&line);
    }
    let reply = collector.finish();
    if reply.content.is_empty() && reply.calls.is_empty() {
        return Err(Error::msg("local generation returned empty text"));
    }
    Ok(reply)
}

fn start_mlx_worker(python: &Path, model: &InstalledModel, device: DeviceKind) -> Result<Child> {
    let device_name = match device {
        DeviceKind::Cpu => "cpu",
        DeviceKind::Gpu => "gpu",
    };
    let script = if mlx_uses_vlm(model) {
        MLX_VLM_WORKER
    } else {
        MLX_WORKER
    };
    let mut command = Command::new(python);
    command
        .args([
            "-u",
            "-c",
            script,
            device_name,
            &model.path.to_string_lossy(),
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .env("HF_HUB_OFFLINE", "1")
        .env("TRANSFORMERS_OFFLINE", "1")
        .env("PYTHONUNBUFFERED", "1");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let child = command.spawn().map_err(Error::from)?;
    crate::owned::remember(child.id());
    Ok(child)
}

fn stream_mlx_worker<F>(
    held: &mut HeldModel,
    image: Option<&Path>,
    prompt: &str,
    turns: Option<&[crate::chats::ChatTurn]>,
    tool_chat: Option<&mut crate::tool_chat::ToolChat>,
    settings: &Settings,
    cancel: &dyn CancelCheck,
    on_chunk: &mut F,
) -> Result<String>
where
    F: FnMut(&str) -> Result<()>,
{
    let stdin = held
        .child
        .stdin
        .as_mut()
        .ok_or_else(|| Error::msg("the model worker is not ready"))?;
    let mut request = serde_json::json!({
        "prompt": prompt,
        "max_tokens": settings.max_tokens,
        "temperature": settings.temperature,
        "top_p": settings.top_p,
        "top_k": settings.top_k,
    });
    if let Some(image) = image {
        request["image"] = serde_json::json!(image.to_string_lossy());
    }
    if let Some(turns) = turns {
        request["messages"] = serde_json::to_value(turns)?;
    }
    if let Some(kwargs) = crate::thinking::template_kwargs(settings) {
        request["template"] = kwargs;
    }
    if settings.thinking == crate::thinking::ThinkingChoice::Raw {
        request["raw"] = serde_json::json!(true);
    }
    if let Some(chat) = tool_chat.as_ref() {
        request["messages"] = serde_json::json!(chat.object_messages());
        request["tools"] = serde_json::json!(chat.tools);
    }
    writeln!(stdin, "{request}")?;
    stdin.flush()?;
    let lines = held
        .lines
        .as_ref()
        .ok_or_else(|| Error::msg("the model worker is not ready"))?;
    let mut collected = String::new();
    let mut parsed = None;
    loop {
        if cancel.cancelled() {
            break;
        }
        let line = match lines.recv_timeout(Duration::from_millis(150)) {
            Ok(line) => line,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                return Err(Error::msg("the model worker stopped"));
            }
        };
        let trimmed = line.trim_end_matches(['\n', '\r']);
        if trimmed == "STORYLOOM_READY" {
            continue;
        }
        if trimmed == "STORYLOOM_DONE" {
            break;
        }
        if let Some(error) = trimmed.strip_prefix("STORYLOOM_ERROR ") {
            return Err(Error::msg(error.to_string()));
        }
        if let Some(report) = trimmed.strip_prefix("STORYLOOM_TOOLS ") {
            parsed = serde_json::from_str::<serde_json::Value>(report).ok();
        }
        if let Some(chunk) = trimmed.strip_prefix("STORYLOOM_CHUNK ") {
            let text = chunk.replace("\\n", "\n");
            collected.push_str(&text);
            on_chunk(&text)?;
        }
    }
    let text = clean_output(&collected, prompt);
    if text.is_empty() && !cancel.cancelled() {
        return Err(Error::msg("local generation returned empty text"));
    }
    if let Some(chat) = tool_chat {
        chat.reply = match parsed
            .as_ref()
            .and_then(|report| report["calls"].as_array())
        {
            _ if cancel.cancelled() => crate::tool_chat::ToolReply::default(),
            Some(calls) if !calls.is_empty() => crate::tool_chat::from_parsed(
                parsed
                    .as_ref()
                    .and_then(|report| report["content"].as_str())
                    .unwrap_or(""),
                calls,
            ),
            _ => crate::tool_chat::from_text(&collected),
        };
        return Ok(chat.reply.content.clone());
    }
    Ok(text)
}

fn unload_if_stale(held: &mut Option<HeldModel>) {
    let expired = held.as_mut().is_some_and(|item| {
        item.last_used.elapsed() >= Duration::from_millis(keep_ms()) || !child_alive(item)
    });
    if expired {
        drop_held(held);
    }
}

fn drop_held(held: &mut Option<HeldModel>) {
    if let Some(mut item) = held.take() {
        crate::scheduler::detach_process(item.child.id());
        crate::owned::kill_child(&mut item.child);
        if let Ok(mut snapshot) = SNAPSHOT.lock() {
            *snapshot = None;
        }
    }
}

pub(crate) fn maintain_idle(pressure: bool) {
    if let Ok(mut held) = HELD.try_lock() {
        if pressure {
            drop_held(&mut held);
        } else {
            unload_if_stale(&mut held);
        }
    }
}

pub fn release_loaded() {
    release_model();
    crate::owned::release_owned();
}

fn remember_held_use() {
    if let Ok(mut held) = HELD.lock() {
        if let Some(item) = held.as_mut() {
            item.last_used = Instant::now();
        }
    }
}

fn child_alive(item: &mut HeldModel) -> bool {
    matches!(item.child.try_wait(), Ok(None))
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

macro_rules! mlx_tools {
    () => {
        r#"
def takes_tools(owner):
    template = getattr(owner, "chat_template", None) or getattr(getattr(owner, "tokenizer", None), "chat_template", None)
    if getattr(owner, "has_tool_calling", False) or getattr(owner, "tool_parser_type", None) or getattr(owner, "_chat_template", None):
        return True
    return "tools" in str(template or "")

def tool_prompt(render, messages, tools, extra):
    kwargs = dict(extra)
    if tools:
        kwargs["tools"] = tools
    try:
        return render(messages, **kwargs)
    except Exception:
        pass
    merged = [dict(message) for message in messages]
    if len(merged) > 1 and merged[0].get("role") == "system":
        lead = merged.pop(0).get("content", "")
        for message in merged:
            if message.get("role") == "user":
                message["content"] = lead + "\n\n" + message.get("content", "")
                break
    try:
        return render(merged, **kwargs)
    except Exception:
        return None

def read_calls(text, start, end, parse, tools):
    if not start or start not in text:
        return
    at = text.find(start, text.rfind("</think>") + 1)
    if at < 0:
        return
    calls = []
    rest = text[at:]
    try:
        while start in rest:
            rest = rest[rest.find(start) + len(start):]
            block, rest = (rest.split(end, 1) if end and end in rest else (rest, ""))
            parsed = parse(block, tools)
            for call in parsed if isinstance(parsed, list) else [parsed]:
                arguments = call.get("arguments", call.get("parameters")) or {}
                calls.append({"name": call["name"], "arguments": arguments})
        report = json.dumps({"content": text[:at], "calls": calls})
    except Exception:
        return
    print("STORYLOOM_TOOLS " + report, flush=True)
"#
    };
}

const MLX_WORKER: &str = concat!(
    mlx_tools!(),
    r#"
import json, sys
device, model_path = sys.argv[1:3]
import mlx.core as mx
if device == "cpu":
    mx.set_default_device(mx.cpu)
from mlx_lm import load, stream_generate
from mlx_lm.sample_utils import make_sampler
model, tokenizer = load(model_path)
print("STORYLOOM_READY", flush=True)
for line in sys.stdin:
    try:
        request = json.loads(line)
        prompt = request["prompt"]
        extra = request.get("template", {})
        has_template = getattr(tokenizer, "has_chat_template", False)
        tools = request.get("tools")
        native = None
        if tools is not None and has_template and takes_tools(tokenizer):
            render = lambda messages, **kwargs: tokenizer.apply_chat_template(messages, tokenize=False, add_generation_prompt=True, **kwargs)
            native = tool_prompt(render, request["messages"], tools, extra)
        text = prompt
        if request.get("raw"):
            text = [tokenizer.bos_token_id] + tokenizer.encode(prompt, add_special_tokens=False)
        elif native is not None:
            text = native
        elif request.get("messages") and has_template and tools is None:
            text = tokenizer.apply_chat_template(request["messages"], tokenize=False, add_generation_prompt=True, **extra)
        elif has_template:
            text = tokenizer.apply_chat_template([{"role": "user", "content": prompt}], tokenize=False, add_generation_prompt=True, **extra)
        written = ""
        if isinstance(text, str) and text.rstrip().endswith("<think>"):
            print("STORYLOOM_CHUNK <think>", flush=True)
            written = "<think>"
        sampler = make_sampler(temp=float(request["temperature"]), top_p=float(request["top_p"]), top_k=int(request["top_k"]))
        for response in stream_generate(model, tokenizer, text, max_tokens=int(request["max_tokens"]), sampler=sampler):
            chunk = getattr(response, "text", None)
            if chunk:
                written += chunk
                print("STORYLOOM_CHUNK " + chunk.replace("\n", "\\n"), flush=True)
        if native is not None and getattr(tokenizer, "has_tool_calling", False):
            read_calls(written, tokenizer.tool_call_start, tokenizer.tool_call_end, tokenizer.tool_parser, tools)
        print("STORYLOOM_DONE", flush=True)
    except Exception as err:
        print("STORYLOOM_ERROR " + str(err).replace("\n", " "), flush=True)
"#
);

const MLX_VLM_WORKER: &str = concat!(
    mlx_tools!(),
    r#"
import json, sys
device, model_path = sys.argv[1:3]
import mlx.core as mx
if device == "cpu":
    mx.set_default_device(mx.cpu)
from mlx_vlm import load, stream_generate
from mlx_vlm import prompt_utils
from mlx_vlm.prompt_utils import apply_chat_template
model, processor = load(model_path)
tool_parser = None
try:
    from mlx_vlm.tools import _infer_tool_parser_from_processor, load_tool_module
    kind = _infer_tool_parser_from_processor(processor)
    tool_parser = load_tool_module(kind) if kind else None
except Exception:
    pass
def render(messages, **kwargs):
    if hasattr(prompt_utils, "get_chat_template"):
        return prompt_utils.get_chat_template(processor, messages, True, **kwargs)
    return apply_chat_template(processor, model.config, messages, num_images=0, **kwargs)
print("STORYLOOM_READY", flush=True)
for line in sys.stdin:
    try:
        request = json.loads(line)
        prompt = request["prompt"]
        extra = request.get("template", {})
        tools = request.get("tools")
        native = None
        if tools is not None and (tool_parser is not None or takes_tools(processor)):
            native = tool_prompt(render, request["messages"], tools, extra)
        image = request.get("image")
        text = native if native is not None else prompt
        if request.get("raw"):
            text = getattr(getattr(processor, "tokenizer", processor), "bos_token", "") + prompt
        elif image:
            text = apply_chat_template(processor, model.config, prompt, num_images=1, **extra)
        elif native is None:
            try:
                text = apply_chat_template(processor, model.config, prompt, num_images=0, **extra)
            except Exception:
                pass
        written = ""
        if isinstance(text, str) and text.rstrip().endswith("<think>"):
            print("STORYLOOM_CHUNK <think>", flush=True)
            written = "<think>"
        options = {"image": [image]} if image else {}
        for response in stream_generate(model, processor, text, **options, max_tokens=int(request["max_tokens"]), temperature=float(request["temperature"]), top_p=float(request["top_p"])):
            chunk = getattr(response, "text", None)
            if chunk:
                written += chunk
                print("STORYLOOM_CHUNK " + chunk.replace("\n", "\\n"), flush=True)
        if native is not None and tool_parser is not None:
            read_calls(written, getattr(tool_parser, "tool_call_start", None), getattr(tool_parser, "tool_call_end", ""), tool_parser.parse_tool_call, tools)
        print("STORYLOOM_DONE", flush=True)
    except Exception as err:
        print("STORYLOOM_ERROR " + str(err).replace("\n", " "), flush=True)
"#
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paths::AppPaths;

    fn write_fake_server(dir: &Path, unix_body: &str, windows_cmd: &str, windows_py: Option<&str>) {
        #[cfg(unix)]
        {
            let server = dir.join("llama-server");
            std::fs::write(&server, unix_body).unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&server, std::fs::Permissions::from_mode(0o755)).unwrap();
            let _ = (windows_cmd, windows_py);
        }
        #[cfg(windows)]
        {
            let _ = unix_body;
            if let Some(script) = windows_py {
                std::fs::write(dir.join("llama-server-fake.py"), script).unwrap();
            }
            std::fs::write(dir.join("llama-server.cmd"), windows_cmd).unwrap();
        }
    }

    #[test]
    fn sibling_server_accepts_a_windows_exe_name() {
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("llama-completion");
        std::fs::write(&bin, b"").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "test".into(),
            formats: vec![ModelFormat::Gguf],
            install_dir: dir.path().to_path_buf(),
            binary: bin,
        };
        assert!(sibling_binary(&runner, "llama-server").is_none());
        let server = dir.path().join(if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        });
        std::fs::write(&server, b"").unwrap();
        assert_eq!(
            sibling_binary(&runner, "llama-server").as_deref(),
            Some(server.as_path())
        );
    }

    #[test]
    fn warm_stamp_expires_and_completion_lines_yield_text() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        assert!(!model_is_warm(&paths, "mock-chat"));
        remember_warm(&paths, "mock-chat").unwrap();
        assert!(model_is_warm(&paths, "mock-chat"));
        assert!(!model_is_warm(&paths, "other"));
        let stale = WarmStamp {
            model_id: "mock-chat".into(),
            kept_at_ms: now_ms().saturating_sub(keep_ms() + 1),
        };
        std::fs::write(warm_path(&paths), serde_json::to_vec(&stale).unwrap()).unwrap();
        assert!(!model_is_warm(&paths, "mock-chat"));
        assert_eq!(
            completion_content("data: {\"content\":\"Harbor\",\"stop\":false}").as_deref(),
            Some("Harbor")
        );
        assert_eq!(completion_content("data: [DONE]"), None);
        assert_eq!(completion_content("event: ping"), None);
        assert_eq!(
            chat_content("data: {\"choices\":[{\"delta\":{\"content\":\"Yes.\"}}]}").as_deref(),
            Some("Yes.")
        );
        assert_eq!(chat_content("data: [DONE]"), None);
        assert_eq!(chat_content("data: {\"choices\":[{\"delta\":{}}]}"), None);
        assert!(keep_ms() > 0);
        std::fs::write(warm_path(&paths), b"not-json").unwrap();
        assert!(!model_is_warm(&paths, "mock-chat"));
        assert_eq!(load_percent(0, 100), 0);
        assert_eq!(load_percent(50, 100), 50);
        assert_eq!(load_percent(200, 100), 99);
        assert_eq!(load_percent(10, 0), 0);
        assert_eq!(shown_load_percent(None, 100, Duration::from_millis(100)), 0);
        assert!(shown_load_percent(None, 100, Duration::from_secs(2)) > 0);
        assert_eq!(
            shown_load_percent(Some(50), 100, Duration::from_secs(1)),
            50
        );
        assert!(process_rss_bytes(std::process::id()).unwrap_or(0) > 0);
        assert!(!process_exited(std::process::id()));
        let mut child = {
            #[cfg(unix)]
            {
                Command::new("/usr/bin/true").spawn().unwrap()
            }
            #[cfg(windows)]
            {
                Command::new("cmd")
                    .args(["/C", "exit", "0"])
                    .spawn()
                    .unwrap()
            }
        };
        let pid = child.id();
        std::thread::sleep(Duration::from_millis(80));
        assert!(process_exited(pid));
        let _ = child.wait();
        let dir = tempfile::tempdir().unwrap();
        let python = dir.path().join("python");
        std::fs::write(&python, b"python").unwrap();
        assert!(!python_can_run(&python));
        assert!(!python_can_run(&dir.path().join("missing-python")));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
            assert!(python_can_run(&python));
        }
    }

    #[test]
    fn kept_runner_reuses_a_loaded_server_and_worker() {
        let _guard = held_test_guard();
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("llama-completion");
        std::fs::write(&bin, b"").unwrap();
        write_fake_server(
            dir.path(),
            "#!/usr/bin/env python3\nimport sys\nfrom http.server import BaseHTTPRequestHandler, HTTPServer\nport = int(sys.argv[sys.argv.index('--port') + 1])\nclass H(BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200)\n        self.end_headers()\n        self.wfile.write(b'ok')\n    def do_POST(self):\n        import json\n        length = int(self.headers.get('Content-Length', '0'))\n        body = json.loads(self.rfile.read(length) or b'{}')\n        self.send_response(200)\n        self.end_headers()\n        if self.path.startswith('/v1/chat/completions'):\n            word = 'Thinking' if body.get('chat_template_kwargs') == {'enable_thinking': True} else 'Harbor'\n            self.wfile.write(b'data: {\"choices\":[{\"delta\":{\"content\":\"' + word.encode() + b'\"}}]}\\n\\n')\n        else:\n            self.wfile.write(b'data: {\"content\":\"Harbor\"}\\n\\n')\n    def log_message(self, *args):\n        pass\nHTTPServer(('127.0.0.1', port), H).serve_forever()\n",
            "@echo off\r\npython \"%~dp0llama-server-fake.py\" %*\r\n",
            Some("import sys\nfrom http.server import BaseHTTPRequestHandler, HTTPServer\nport = int(sys.argv[sys.argv.index('--port') + 1])\nclass H(BaseHTTPRequestHandler):\n    def do_GET(self):\n        self.send_response(200)\n        self.end_headers()\n        self.wfile.write(b'ok')\n    def do_POST(self):\n        import json\n        length = int(self.headers.get('Content-Length', '0'))\n        body = json.loads(self.rfile.read(length) or b'{}')\n        self.send_response(200)\n        self.end_headers()\n        if self.path.startswith('/v1/chat/completions'):\n            word = 'Thinking' if body.get('chat_template_kwargs') == {'enable_thinking': True} else 'Harbor'\n            self.wfile.write(b'data: {\"choices\":[{\"delta\":{\"content\":\"' + word.encode() + b'\"}}]}\\n\\n')\n        else:\n            self.wfile.write(b'data: {\"content\":\"Harbor\"}\\n\\n')\n    def log_message(self, *args):\n        pass\nHTTPServer(('127.0.0.1', port), H).serve_forever()\n"),
        );
        let model_path = dir.path().join("model.gguf");
        std::fs::write(&model_path, b"gguf").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "1".into(),
            formats: vec![ModelFormat::Gguf],
            install_dir: dir.path().to_path_buf(),
            binary: bin,
        };
        let model = InstalledModel {
            id: "kept-gguf".into(),
            name: "Kept".into(),
            format: ModelFormat::Gguf,
            path: model_path,
            size_bytes: 4,
        };
        let settings = Settings::default();
        let mut chunks = String::new();
        let mut ready = 0;
        let mut percents = Vec::new();
        let first = generate_kept(
            &runner,
            &model,
            "Hello",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |chunk| {
                chunks.push_str(chunk);
                Ok(())
            },
            &mut || {
                ready += 1;
                Ok(())
            },
            &mut |percent| {
                percents.push(percent);
                Ok(())
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(first.text, "Harbor");
        assert!(percents.iter().any(|percent| *percent > 0));
        assert_eq!(percents.last().copied(), Some(100));
        assert_eq!(chunks, "Harbor");
        assert_eq!(ready, 1);
        assert!(model_is_held(&model.id));
        assert!(!model_is_held("other"));
        let second = generate_kept(
            &runner,
            &model,
            "Again",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(second.text, "Harbor");
        let turns = [crate::chats::ChatTurn {
            role: "user".into(),
            content: "Hello".into(),
        }];
        let chat = generate_kept_chat(
            &runner,
            &model,
            "Hello",
            &turns,
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(chat.text, "Harbor");
        let thinking = Settings {
            thinking: crate::thinking::ThinkingChoice::Chosen {
                enabled: true,
                key: Some(crate::thinking::ThinkingKey::EnableThinking),
            },
            ..settings.clone()
        };
        let thought = generate_kept(
            &runner,
            &model,
            "Hello",
            &thinking,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(thought.text, "Thinking");
        let vision_dir = dir.path().join("vision");
        std::fs::create_dir(&vision_dir).unwrap();
        std::fs::write(vision_dir.join("model.gguf"), b"gguf").unwrap();
        let vision = InstalledModel {
            id: "kept-vision".into(),
            name: "Kept vision".into(),
            format: ModelFormat::Vision,
            path: vision_dir,
            size_bytes: 4,
        };
        let vision_chat = generate_kept_chat(
            &runner,
            &vision,
            "Hello",
            &turns,
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(vision_chat.text, "Harbor");
        let mut tools = crate::tool_chat::ToolChat::default();
        generate_kept_tools(
            &runner,
            &vision,
            "Hello",
            &mut tools,
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(tools.reply.content, "Harbor");
        assert!(key_fits("m|p|4096|gpu|0", "m|p|2048|gpu|0"));
        assert!(!key_fits("m|p|2048|gpu|0", "m|p|4096|gpu|0"));
        assert!(!key_fits("m|p|4096|cpu|0", "m|p|2048|gpu|0"));
        assert!(!key_fits("other", "m|p|2048|gpu|0"));
        let paths = AppPaths::from_home(dir.path());
        remember_warm(&paths, &model.id).unwrap();
        assert!(model_is_warm(&paths, &model.id));

        let mlx_dir = dir.path().join("mlx");
        std::fs::create_dir(&mlx_dir).unwrap();
        #[cfg(unix)]
        {
            let python = dir.path().join("python");
            std::fs::write(
                &python,
                "#!/bin/sh\necho STORYLOOM_READY\nwhile IFS= read -r line; do\n  case \"$line\" in *call-tool*) echo 'STORYLOOM_CHUNK raw'; echo 'STORYLOOM_TOOLS {\"content\":\"Sure\",\"calls\":[{\"name\":\"status\",\"arguments\":{}}]}';; *enable_thinking*) echo 'STORYLOOM_CHUNK Thinking';; *'\"raw\":true'*) echo 'STORYLOOM_CHUNK Raw';; *) echo 'STORYLOOM_CHUNK Harbor';; esac\n  echo STORYLOOM_DONE\ndone\n",
            )
            .unwrap();
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&python, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        #[cfg(windows)]
        {
            let source = dir.path().join("mlx-worker.rs");
            std::fs::write(
                &source,
                "use std::io::{self, BufRead};\nfn main() {\n    println!(\"STORYLOOM_READY\");\n    let stdin = io::stdin();\n    for line in stdin.lock().lines() {\n        if line.is_err() { break; }\n        println!(\"STORYLOOM_CHUNK Harbor\");\n        println!(\"STORYLOOM_DONE\");\n    }\n}\n",
            )
            .unwrap();
            let status = std::process::Command::new("rustc")
                .args(["-O", "-o"])
                .arg(dir.path().join("python.exe"))
                .arg(&source)
                .status()
                .unwrap();
            assert!(status.success());
        }
        let mlx_runner = InstalledRunner {
            id: "mlx".into(),
            name: "MLX".into(),
            version: "1".into(),
            formats: vec![ModelFormat::Mlx],
            install_dir: dir.path().to_path_buf(),
            binary: dir.path().join("mlx_lm.generate"),
        };
        let mlx_model = InstalledModel {
            id: "kept-mlx".into(),
            name: "Kept MLX".into(),
            format: ModelFormat::Mlx,
            path: mlx_dir,
            size_bytes: 4,
        };
        generate_kept_tools(
            &mlx_runner,
            &mlx_model,
            "Hello",
            &mut tools,
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(tools.reply.content, "Harbor");
        #[cfg(unix)]
        {
            tools
                .messages
                .push(crate::tool_chat::message("user", "call-tool"));
            generate_kept_tools(
                &mlx_runner,
                &mlx_model,
                "Hello",
                &mut tools,
                &settings,
                DeviceKind::Cpu,
                &crate::runners::NeverCancel,
                &mut || Ok(()),
                &mut |_| Ok(()),
            )
            .unwrap()
            .unwrap();
            assert_eq!(tools.reply.content, "Sure");
            assert_eq!(tools.reply.calls[0].name, "status");
            let raw = Settings {
                thinking: crate::thinking::ThinkingChoice::Raw,
                ..settings.clone()
            };
            let answer = generate_kept(
                &mlx_runner,
                &mlx_model,
                "Hello",
                &raw,
                DeviceKind::Cpu,
                &crate::runners::NeverCancel,
                &mut |_| Ok(()),
                &mut || Ok(()),
                &mut |_| Ok(()),
            );
            assert_eq!(answer.unwrap().unwrap().text, "Raw");
        }
        let mlx = generate_kept(
            &mlx_runner,
            &mlx_model,
            "Hello",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(mlx.text, "Harbor");
        let seen = generate_kept_image(
            &mlx_runner,
            &mlx_model,
            "What?",
            &PathBuf::from("a.png"),
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
        )
        .unwrap()
        .unwrap();
        assert_eq!(seen.text, "Harbor");
        let stop = crate::runners::PathCancel {
            path: dir.path().to_path_buf(),
        };
        assert!(generate_kept_image(
            &mlx_runner,
            &mlx_model,
            "What?",
            &PathBuf::from("a.png"),
            &settings,
            DeviceKind::Cpu,
            &stop
        )
        .is_err());
        assert!(!model_is_held(&mlx_model.id));
        let thought = generate_kept(
            &mlx_runner,
            &mlx_model,
            "Hello",
            &thinking,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .unwrap();
        #[cfg(unix)]
        assert_eq!(thought.text, "Thinking");
        #[cfg(windows)]
        assert_eq!(thought.text, "Harbor");
        let image = InstalledModel {
            id: "image".into(),
            name: "Image".into(),
            format: ModelFormat::Image,
            path: dir.path().join("image.png"),
            size_bytes: 1,
        };
        assert!(generate_kept(
            &runner,
            &image,
            "Hello",
            &settings,
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap()
        .is_none());
        release_model();
        assert!(!model_is_held(&mlx_model.id));
    }

    #[test]
    fn load_stops_when_the_server_exits() {
        let _guard = held_test_guard();
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("llama-completion");
        std::fs::write(&bin, b"").unwrap();
        write_fake_server(
            dir.path(),
            "#!/bin/sh\necho 'unknown model architecture: strata-ple' >&2\nexit 1\n",
            "@echo off\r\necho unknown model architecture: strata-ple 1>&2\r\nexit /b 1\r\n",
            None,
        );
        let model_path = dir.path().join("model.gguf");
        std::fs::write(&model_path, b"gguf").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "1".into(),
            formats: vec![ModelFormat::Gguf],
            install_dir: dir.path().to_path_buf(),
            binary: bin,
        };
        let model = InstalledModel {
            id: "dead-gguf".into(),
            name: "Dead".into(),
            format: ModelFormat::Gguf,
            path: model_path,
            size_bytes: 4,
        };
        let started = Instant::now();
        let err = generate_kept(
            &runner,
            &model,
            "Hello",
            &Settings::default(),
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap_err();
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "load kept waiting after the server exited: {err}"
        );
        assert!(err.to_string().contains("unknown model architecture"));
        release_model();
    }

    #[test]
    fn load_stops_when_the_server_exits_without_a_log_line() {
        let _guard = held_test_guard();
        let dir = tempfile::tempdir().unwrap();
        let bin = dir.path().join("llama-completion");
        std::fs::write(&bin, b"").unwrap();
        write_fake_server(
            dir.path(),
            "#!/bin/sh\nexit 1\n",
            "@echo off\r\nexit /b 1\r\n",
            None,
        );
        let model_path = dir.path().join("model.gguf");
        std::fs::write(&model_path, b"gguf").unwrap();
        let runner = InstalledRunner {
            id: "llama.cpp".into(),
            name: "llama.cpp".into(),
            version: "1".into(),
            formats: vec![ModelFormat::Gguf],
            install_dir: dir.path().to_path_buf(),
            binary: bin,
        };
        let model = InstalledModel {
            id: "silent-gguf".into(),
            name: "Silent".into(),
            format: ModelFormat::Gguf,
            path: model_path,
            size_bytes: 4,
        };
        let started = Instant::now();
        let err = generate_kept(
            &runner,
            &model,
            "Hello",
            &Settings::default(),
            DeviceKind::Cpu,
            &crate::runners::NeverCancel,
            &mut |_| Ok(()),
            &mut || Ok(()),
            &mut |_| Ok(()),
        )
        .unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(err.to_string().contains("stopped while loading"));
        release_model();
    }
}
