use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use storyloom_core::window_state::{self, Area, Display, Placement, WindowFrame, WindowMode};

use storyloom_core::hardware::DeviceChoice;
use storyloom_core::logging::{self, LogLevel};
use storyloom_core::paths::AppPaths;
use storyloom_core::{
    GenerateRequest, MemoryDraft, ModelFormat, ModelSetupDraft, ProfileDraft, Runtime,
    SearchRequest, Settings,
};
use tauri::{Emitter, Manager};

mod assistant_window;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod single_instance;

#[tauri::command]
async fn machine_stats() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        serde_json::to_value(storyloom_core::machine_stats::collect_machine_stats())
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn status() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(runtime.status().map_err(|err| err.to_string())?)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn os_prefers_dark() -> bool {
    storyloom_core::os_prefers_dark()
}

#[tauri::command]
fn os_language() -> String {
    storyloom_core::os_language()
}

#[tauri::command]
fn set_device(choice: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    let parsed = DeviceChoice::parse(&choice).map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.set_device(parsed).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_settings() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.settings().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

// Keep grants off the provider/MCP action bus. The native desktop dialog is
// the only client that can confirm or revoke access to story content.
#[tauri::command]
fn provider_consent(
    request: storyloom_core::providers::consent::DesktopAction,
) -> Result<Vec<storyloom_core::providers::consent::Grant>, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    storyloom_core::providers::consent::desktop(&runtime.paths, request)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_settings(
    settings: Settings,
    confirmed_protections: Option<Vec<String>>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .save_desktop_settings(
                settings,
                confirmed_protections.as_deref().unwrap_or_default(),
            )
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn get_response_settings() -> Result<storyloom_core::response::ResponseSettings, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime.response_settings().map_err(|err| err.to_string())
}

#[tauri::command]
fn save_response_settings(
    response: storyloom_core::response::ResponseSettings,
) -> Result<storyloom_core::response::ResponseSettings, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .save_response_settings(response)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn set_last_chat(id: Option<String>) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .set_last_chat(id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn enable_mocks() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.enable_mocks().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn remember_columns(
    columns: storyloom_core::app::ColumnSizes,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .remember_columns(columns)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn remember_window(width: u32, height: u32) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .remember_window(width, height)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn toggle_fullscreen(window: tauri::Window) -> Result<bool, String> {
    let next = !window.is_fullscreen().map_err(|err| err.to_string())?;
    window.set_fullscreen(next).map_err(|err| err.to_string())?;
    window_changed();
    Ok(next)
}

// Async, because creating a window inside a synchronous command deadlocks on Windows.
#[tauri::command]
async fn open_assistant_window(
    app: tauri::AppHandle,
    session: u64,
    title: String,
) -> Result<(), String> {
    assistant_window::open(&app, session, &title)
}

#[tauri::command]
async fn close_assistant_window(app: tauri::AppHandle) {
    assistant_window::close_all(&app);
}

#[tauri::command]
fn focus_main_window(app: tauri::AppHandle) {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    single_instance::focus_main(&app);
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    let _ = app;
}

/// Moves are reported before the matching resize during a maximize, so saves wait for quiet.
const WINDOW_SETTLE: Duration = Duration::from_millis(400);
/// macOS applies maximize and full screen over several frames after launch.
const WINDOW_RESTORE: Duration = Duration::from_secs(4);

static WINDOW_CHANGES: Mutex<Option<Sender<()>>> = Mutex::new(None);
static WINDOW_CLOSED: AtomicBool = AtomicBool::new(false);
static WINDOW_SAVE: Mutex<()> = Mutex::new(());
static WINDOW_RESTORING: Mutex<Option<(WindowMode, Instant)>> = Mutex::new(None);

fn window_frame(window: &tauri::WebviewWindow) -> Option<WindowFrame> {
    if !window.is_visible().unwrap_or(false) || window.is_minimized().unwrap_or(false) {
        return None;
    }
    let size = window.inner_size().ok()?;
    if size.width == 0 || size.height == 0 {
        return None;
    }
    let position = window.outer_position().ok();
    Some(WindowFrame {
        mode: WindowMode::observe(
            window.is_fullscreen().unwrap_or(false),
            window.is_maximized().unwrap_or(false),
        ),
        width: size.width,
        height: size.height,
        x: position.map(|value| value.x),
        y: position.map(|value| value.y),
    })
}

/// True while the launch state is still being applied.
fn window_restoring(mode: WindowMode) -> bool {
    let mut restoring = WINDOW_RESTORING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((wanted, since)) = *restoring {
        if mode != wanted && since.elapsed() < WINDOW_RESTORE {
            return true;
        }
        *restoring = None;
    }
    false
}

fn save_window(window: &tauri::WebviewWindow, paths: &AppPaths, closing: bool) {
    if WINDOW_CLOSED.load(Ordering::SeqCst) {
        return;
    }
    let frame = window_frame(window);
    let _guard = WINDOW_SAVE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if WINDOW_CLOSED.load(Ordering::SeqCst) {
        return;
    }
    if closing {
        WINDOW_CLOSED.store(true, Ordering::SeqCst);
    }
    if let Some(frame) = frame.filter(|frame| !window_restoring(frame.mode)) {
        let _ = window_state::save(paths, frame);
    }
}

fn window_changed() {
    if let Some(sender) = WINDOW_CHANGES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .as_ref()
    {
        let _ = sender.send(());
    }
}

fn work_area(monitor: &tauri::Monitor) -> Area {
    let area = monitor.work_area();
    Area {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width,
        height: area.size.height,
    }
}

fn launch_placement(window: &tauri::WebviewWindow, settings: &Settings) -> Placement {
    let screens: Vec<Area> = window
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(work_area)
        .collect();
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let display = match monitor {
        Some(monitor) => Display {
            area: Some(work_area(&monitor)),
            scale: monitor.scale_factor(),
        },
        None => Display {
            area: None,
            scale: window.scale_factor().unwrap_or(1.0),
        },
    };
    let chrome = match (window.outer_size(), window.inner_size()) {
        (Ok(outer), Ok(inner)) => (
            outer.width.saturating_sub(inner.width),
            outer.height.saturating_sub(inner.height),
        ),
        _ => (0, 0),
    };
    window_state::placement(settings, &screens, chrome, display)
}

fn place_window(window: &tauri::WebviewWindow, placement: Placement) {
    if let Some((x, y)) = placement.position {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
    let _ = window.set_size(tauri::PhysicalSize::new(placement.width, placement.height));
    if let Some((x, y)) = placement.position {
        let _ = window.set_position(tauri::PhysicalPosition::new(x, y));
    }
}

fn restore_window(window: &tauri::WebviewWindow, paths: &AppPaths) {
    let settings = Settings::load(paths).unwrap_or_default();
    let placement = launch_placement(window, &settings);
    let _ = window_state::remember_placement(paths, placement);
    place_window(window, placement);
    *WINDOW_RESTORING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((placement.mode, Instant::now()));
    let (sender, receiver) = channel();
    *WINDOW_CHANGES
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(sender);
    let watched = window.clone();
    let watched_paths = paths.clone();
    std::thread::spawn(move || {
        while receiver.recv().is_ok() {
            loop {
                match receiver.recv_timeout(WINDOW_SETTLE) {
                    Ok(()) => continue,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            save_window(&watched, &watched_paths, false);
        }
    });
    if placement.mode == WindowMode::Maximized && cfg!(windows) {
        let _ = window.maximize();
    }
    let _ = window.show();
    match placement.mode {
        WindowMode::Maximized => {
            if !window.is_maximized().unwrap_or(false) {
                let _ = window.maximize();
            }
        }
        WindowMode::Fullscreen => {
            let target = window.clone();
            let enter = move || {
                if placement.maximized {
                    let _ = target.maximize();
                }
                let _ = target.set_fullscreen(true);
            };
            if cfg!(target_os = "macos") {
                std::thread::spawn(move || {
                    std::thread::sleep(WINDOW_SETTLE);
                    enter();
                });
            } else {
                enter();
            }
        }
        WindowMode::Normal => {}
    }
    window_changed();
}

#[tauri::command]
fn install_runner(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.install_runner(&id).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

fn download_model_blocking(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .download_model_controlled(&id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn download_model(id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        let allowed = storyloom_core::model_options::ensure_downloadable(&runtime.paths, &id);
        allowed
            .map_err(|err| err.to_string())
            .and_then(|()| download_model_blocking(id))
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn pause_download(id: Option<String>) -> Result<serde_json::Value, String> {
    serde_json::to_value(
        storyloom_core::download::pause_download_for(id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn stop_download(id: Option<String>) -> Result<serde_json::Value, String> {
    serde_json::to_value(
        storyloom_core::download::stop_download_for(id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn cancel_download(id: Option<String>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            storyloom_core::download::cancel_download_for(&runtime.paths, id.as_deref())
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn list_downloads() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(storyloom_core::download::list_downloads(&runtime.paths))
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn delete_download(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        storyloom_core::download::delete_download(&runtime.paths, &id)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn delete_installed_model(id: String) -> Result<(), String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .delete_installed_model(&id)
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn resume_download(id: String) -> Result<serde_json::Value, String> {
    download_model(id).await
}

#[tauri::command]
fn download_status() -> Result<serde_json::Value, String> {
    serde_json::to_value(storyloom_core::download::download_status()).map_err(|err| err.to_string())
}

fn gated(
    open: bool,
    run: impl FnOnce() -> Result<serde_json::Value, String>,
) -> Result<serde_json::Value, String> {
    if open {
        run()
    } else {
        Err(storyloom_core::model_options::SEARCH_CLOSED.into())
    }
}

fn search_open() -> bool {
    storyloom_core::model_options::search_enabled()
}

fn search_models_blocking(
    query: String,
    format: Option<String>,
    category: Option<String>,
    sort: Option<String>,
    filters: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    let filters = storyloom_core::hub_filters::HubFilters::from_value(filters.as_ref())
        .map_err(|err| err.to_string())?;
    let parsed = match format.as_deref() {
        Some("gguf") => Some(ModelFormat::Gguf),
        Some("mlx") => Some(ModelFormat::Mlx),
        Some(other) if !other.is_empty() => return Err(format!("unknown format: {other}")),
        _ => None,
    };
    serde_json::to_value(
        runtime
            .search_models(SearchRequest {
                query,
                format: parsed,
                category,
                sort,
                filters,
            })
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

fn recommend_models_blocking(
    category: Option<String>,
    sort: Option<String>,
    format: Option<String>,
    refresh: Option<bool>,
    filters: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    let filters = storyloom_core::hub_filters::HubFilters::from_value(filters.as_ref())
        .map_err(|err| err.to_string())?;
    let parsed = match format.as_deref() {
        Some("gguf") => Some(ModelFormat::Gguf),
        Some("mlx") => Some(ModelFormat::Mlx),
        Some(other) if !other.is_empty() => return Err(format!("unknown format: {other}")),
        _ => None,
    };
    serde_json::to_value(
        runtime
            .recommend_models_cached(
                SearchRequest {
                    query: String::new(),
                    format: parsed,
                    category,
                    sort,
                    filters,
                },
                refresh.unwrap_or(false),
            )
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn recommend_models(
    category: Option<String>,
    sort: Option<String>,
    format: Option<String>,
    refresh: Option<bool>,
    filters: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        gated(search_open(), || {
            recommend_models_blocking(category, sort, format, refresh, filters)
        })
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn search_models(
    query: String,
    format: Option<String>,
    category: Option<String>,
    sort: Option<String>,
    filters: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        gated(search_open(), || {
            search_models_blocking(query, format, category, sort, filters)
        })
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn search_type_models(
    request: storyloom_core::model_search::Query,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            storyloom_core::model_search::search(&runtime, &request)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

fn hub_model_blocking(repo: String, category: Option<String>) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .hub_model_for(&repo, category.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn hub_model(repo: String, category: Option<String>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        gated(search_open(), || hub_model_blocking(repo, category))
    })
    .await
    .map_err(|err| err.to_string())?
}

fn readme_link(url: &str) -> bool {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"));
    let Some(rest) = rest else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
        && !host.contains('@')
        && url.len() <= 4096
        && !url.chars().any(|ch| {
            ch.is_whitespace() || ch.is_control() || matches!(ch, '"' | '\\' | '<' | '>' | '`')
        })
}

#[tauri::command]
fn open_readme_link(url: String) -> Result<(), String> {
    if !readme_link(&url) {
        return Err("README link must be a web address".into());
    }
    open_in_browser(&url, "could not open the README link")
}

fn open_in_browser(url: &str, failure: &str) -> Result<(), String> {
    let status = if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).status()
    } else if cfg!(target_os = "windows") {
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", url])
            .status()
    } else {
        std::process::Command::new("xdg-open").arg(url).status()
    }
    .map_err(|err| err.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(failure.into())
    }
}

fn download_hub_model_blocking(
    repo: String,
    file: Option<String>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .download_hub_model_controlled(&repo, file.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn download_hub_model(
    repo: String,
    file: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        gated(search_open(), || download_hub_model_blocking(repo, file))
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn install_recommended_model(kind: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        let done = runtime
            .install_recommended_model_controlled(&kind)
            .map_err(|err| err.to_string())?;
        Ok(serde_json::json!(done))
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn list_installed_models() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .list_installed_models()
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn generate(
    prompt: String,
    model_id: Option<String>,
    image_path: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .generate(GenerateRequest {
                    prompt,
                    model_id,
                    image_path,
                })
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

/// Runs off the async runtime. The local model client blocks, and dropping that
/// client on a runtime worker panics and leaves the chat on Loading the model 0%.
#[tauri::command]
async fn generate_stream(
    app: tauri::AppHandle,
    prompt: String,
    model_id: Option<String>,
    image_path: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .generate_stream(
                    GenerateRequest {
                        prompt,
                        model_id,
                        image_path,
                    },
                    |chunk| {
                        let _ = app.emit("generate-chunk", chunk);
                        Ok(())
                    },
                )
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn generate_image(
    prompt: String,
    model_id: Option<String>,
    image_path: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .generate_image(storyloom_core::MediaRequest {
                    prompt,
                    model_id,
                    image_path,
                    strength: None,
                    negative: None,
                    persona_reference: false,
                    references: Vec::new(),
                })
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn image_model_layout(model_id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .image_model_layout(&model_id)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn use_image_part(
    model_id: String,
    role: String,
    path: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .use_image_part(&model_id, &role, &path)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn use_image_parts(
    model_id: String,
    parts: std::collections::BTreeMap<String, String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        let choices: Vec<_> = parts.into_iter().collect();
        serde_json::to_value(
            runtime
                .use_image_parts(&model_id, &choices)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command(async)]
fn check_image_part(path: String) -> storyloom_core::image_layout::ImagePartCheck {
    storyloom_core::image_layout::check_part_text(&path)
}

#[tauri::command]
async fn download_image_part(
    model_id: String,
    role: String,
    repo: String,
    file: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .download_offered_image_part(&model_id, &role, &repo, &file)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn generate_audio(
    prompt: String,
    model_id: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .generate_audio(storyloom_core::MediaRequest {
                    prompt,
                    model_id,
                    image_path: None,
                    strength: None,
                    negative: None,
                    persona_reference: false,
                    references: Vec::new(),
                })
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn attach_bytes(name: String, data: Vec<u8>) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .attach_bytes(&name, &data)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn transcribe(path: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(runtime.transcribe(&path).map_err(|err| err.to_string())?)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn speech_plan() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.speech_plan().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

fn install_speech_model_blocking() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .install_speech_model()
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn install_speech_model() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(install_speech_model_blocking)
        .await
        .map_err(|err| err.to_string())?
}

fn transcribe_recording_blocking(data: Vec<u8>) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .transcribe_recording(&data)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn transcribe_recording(data: Vec<u8>) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || transcribe_recording_blocking(data))
        .await
        .map_err(|err| err.to_string())?
}

#[tauri::command]
fn helper_debug(
    request: storyloom_core::helper::HelperDebugAction,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        storyloom_core::helper::debug(&runtime.paths, request).map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn network_action(
    request: storyloom_core::network::NetworkAction,
) -> Result<storyloom_core::network::NetworkView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = AppPaths::resolve().map_err(|err| err.to_string())?;
        storyloom_core::network::act(&paths, request).map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn mcp_access_action(
    request: storyloom_core::mcp_access::McpAccessAction,
) -> Result<storyloom_core::mcp_access::McpAccessView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = AppPaths::resolve().map_err(|err| err.to_string())?;
        storyloom_core::mcp_access::act(&paths, request).map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn provider_action(
    request: storyloom_core::providers::ProviderAction,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        runtime
            .provider_action(request)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn list_profiles() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.list_profiles().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_profile(draft: ProfileDraft) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.save_profile(draft).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn set_profile_avatar_from_gallery(
    profile_id: String,
    gallery_id: String,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .set_profile_avatar_from_gallery(&profile_id, &gallery_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn set_profile_avatar(profile_id: String, path: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .set_profile_avatar(&profile_id, &path)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn link_profile_setup(
    profile_id: String,
    setup_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .link_profile_setup(&profile_id, setup_id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn default_compression_prompt() -> String {
    storyloom_core::setups::default_compression_prompt()
}

#[tauri::command]
fn list_setups() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.list_setups().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn model_context_limit(model_id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .model_context_limit(&model_id)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command(async)]
fn model_thinking(model_id: String) -> Result<storyloom_core::thinking::ModelThinking, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .model_thinking(&model_id)
        .map_err(|err| err.to_string())
}

#[tauri::command(async)]
fn set_model_thinking(
    model_id: String,
    enabled: bool,
) -> Result<storyloom_core::thinking::ModelThinking, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .set_model_thinking(&model_id, enabled)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_setup(draft: ModelSetupDraft) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.save_setup(draft).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn copy_setup(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.copy_setup(&id).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_setup(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime.delete_setup(&id).map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "deleted": id }))
}

#[tauri::command]
fn copy_profile(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.copy_profile(&id).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_profile(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime.delete_profile(&id).map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "deleted": id }))
}

#[tauri::command]
fn list_memories(chat_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .list_memories(&chat_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_memory(draft: MemoryDraft) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.save_memory(draft).map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_memory(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime.delete_memory(&id).map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "deleted": id }))
}

#[tauri::command]
fn list_memory_banks() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.list_memory_banks().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn create_memory_bank(name: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .create_memory_bank(&name)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn rename_memory_bank(id: String, name: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .rename_memory_bank(&id, &name)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_memory_bank(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .delete_memory_bank(&id)
        .map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "deleted": id }))
}

#[tauri::command]
fn copy_memory_bank(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .copy_memory_bank(&id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn set_profile_bank(
    profile_id: String,
    bank_id: Option<String>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .set_profile_bank(&profile_id, bank_id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_bank_memories(bank_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .list_bank_memories(&bank_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_bank_memory(bank_id: String, draft: MemoryDraft) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .save_bank_memory(&bank_id, draft)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_bank_summaries(bank_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .list_bank_summaries(&bank_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn save_bank_summary(
    bank_id: String,
    id: Option<String>,
    text: String,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .save_bank_summary(&bank_id, id.as_deref(), &text)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_bank_summary(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .delete_bank_summary(&id)
        .map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "deleted": id }))
}

#[tauri::command]
fn mark_memory_persona(id: String, persona_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .mark_memory_persona(&id, &persona_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn search_history(chat_id: Option<String>, query: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .search_history(chat_id.as_deref(), &query)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn recommend_embedding_models() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.recommend_embedding_models()).map_err(|err| err.to_string())
}

#[tauri::command]
fn embedding_change_warning(model_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .embedding_change_warning(&model_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn memory_embedding_plan() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .memory_embedding_plan()
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command(async)]
fn ensure_memory_embedding() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .ensure_memory_embedding()
        .map_err(|err| err.to_string())?;
    Ok(serde_json::json!({ "ok": true }))
}

#[tauri::command]
async fn pick_files(
    window: tauri::WebviewWindow,
    accept: String,
    multiple: bool,
) -> Result<Vec<storyloom_core::file_picker::PickedFile>, String> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|err| err.to_string())?.0 as isize;
    #[cfg(not(windows))]
    let owner = {
        let _ = window;
        0
    };
    tauri::async_runtime::spawn_blocking(move || {
        storyloom_core::file_picker::pick_files(owner, &accept, multiple)
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn pick_image_part(window: tauri::WebviewWindow) -> Result<Option<String>, String> {
    #[cfg(windows)]
    let owner = window.hwnd().map_err(|err| err.to_string())?.0 as isize;
    #[cfg(not(windows))]
    let owner = {
        let _ = window;
        0
    };
    tauri::async_runtime::spawn_blocking(move || {
        storyloom_core::file_picker::pick_path(owner, ".gguf,.safetensors,.sft,.ckpt")
            .map(|path| path.map(|path| path.to_string_lossy().into_owned()))
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn embedding_error() -> Result<Option<String>, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime.embedding_error().map_err(|err| err.to_string())
}

#[tauri::command(async)]
fn reindex_embeddings(model_id: Option<String>) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .reindex_embeddings(model_id.as_deref())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_chats() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(runtime.list_chats().map_err(|err| err.to_string())?)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn start_chat(
    user_id: String,
    ai_id: String,
    others: Option<Vec<String>>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .start_group(&user_id, &ai_id, &others.unwrap_or_default())
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_chat(id: String, delete_memories: bool) -> Result<(), String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .delete_chat(&id, delete_memories)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn rename_chat(id: String, name: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .rename_chat(&id, &name)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn edit_message(id: String, message_id: String, text: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .edit_message(&id, &message_id, &text)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn rollback_chat(id: String, message_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .rollback_chat(&id, &message_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn branch_chat(id: String, message_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .branch_chat(&id, &message_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn regenerate_chat(
    id: String,
    message_id: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .regenerate_chat(&id, message_id.as_deref())
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn regenerate_chat_stream(
    app: tauri::AppHandle,
    id: String,
    message_id: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .regenerate_chat_stream_status(
                    &id,
                    message_id.as_deref(),
                    |chunk| {
                        let _ = app.emit("chat-chunk", chunk);
                        Ok(())
                    },
                    |phase| {
                        let _ = app.emit("chat-status", phase);
                        Ok(())
                    },
                )
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn send_chat(id: String, text: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .send_chat(&id, &text)
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn reply_chat_stream(app: tauri::AppHandle, id: String) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .reply_chat_now_status(
                    &id,
                    |chunk| {
                        let _ = app.emit("chat-chunk", chunk);
                        Ok(())
                    },
                    |phase| {
                        let _ = app.emit("chat-status", phase);
                        Ok(())
                    },
                )
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn save_chat_conversation(
    id: String,
    conversation_style: Option<String>,
    scene_descriptions: Option<bool>,
    media_frequency: Option<String>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .save_chat_conversation(&id, conversation_style, scene_descriptions, media_frequency)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn resolved_conversation(id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .resolved_conversation(&id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
async fn preview_chat_image(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        Runtime::open()
            .and_then(|runtime| runtime.preview_chat_image(&id))
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn request_chat_image(
    id: String,
    prompt: Option<String>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .request_chat_image_with_prompt(&id, prompt.as_deref())
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn accept_chat_image(id: String, message_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .accept_chat_image(&id, &message_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn list_gallery(profile_id: String) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .list_gallery(&profile_id)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn upload_gallery_image(
    profile_id: String,
    name: String,
    data: Vec<u8>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .upload_gallery_image(&profile_id, &name, &data)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn set_gallery_references(
    profile_id: String,
    ids: Vec<String>,
) -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .set_gallery_references(&profile_id, &ids)
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn image_reference_reports() -> Result<serde_json::Value, String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    serde_json::to_value(
        runtime
            .image_reference_reports()
            .map_err(|err| err.to_string())?,
    )
    .map_err(|err| err.to_string())
}

#[tauri::command]
fn delete_gallery_item(id: String) -> Result<(), String> {
    let runtime = Runtime::open().map_err(|err| err.to_string())?;
    runtime
        .delete_gallery_item(&id)
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn generate_gallery_image(
    profile_id: String,
    prompt: String,
    user_prompt: String,
    image_path: Option<String>,
    count: Option<u32>,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .generate_gallery_images(
                    &profile_id,
                    &prompt,
                    &user_prompt,
                    image_path.as_deref(),
                    count.unwrap_or(1),
                )
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn send_chat_stream(
    app: tauri::AppHandle,
    id: String,
    text: String,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Emitter;
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        serde_json::to_value(
            runtime
                .send_chat_stream_status(
                    &id,
                    &text,
                    |chunk| {
                        let _ = app.emit("chat-chunk", chunk);
                        Ok(())
                    },
                    |phase| {
                        let _ = app.emit("chat-status", phase);
                        Ok(())
                    },
                )
                .map_err(|err| err.to_string())?,
        )
        .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn image_generation_status() -> Result<storyloom_core::image_job::ImageProgress, String> {
    let paths = AppPaths::resolve().map_err(|err| err.to_string())?;
    Ok(storyloom_core::image_job::progress(&paths))
}

#[tauri::command]
async fn stop_reply_generation() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        storyloom_core::scheduler::stop_waiting();
        let paths = AppPaths::resolve().map_err(|err| err.to_string())?;
        storyloom_core::model_runtime::stop_media(&paths);
        storyloom_core::runners::request_stop(&paths.generate_stop_path())
            .map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn stop_image_generation() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let paths = AppPaths::resolve().map_err(|err| err.to_string())?;
        storyloom_core::model_runtime::stop_media(&paths);
        storyloom_core::image_job::stop(&paths).map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
async fn stop_generate() -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let runtime = Runtime::open().map_err(|err| err.to_string())?;
        runtime.request_stop().map_err(|err| err.to_string())?;
        Ok(serde_json::json!({ "stopped": true }))
    })
    .await
    .map_err(|err| err.to_string())?
}

/// The only folders the window may read files from. The data folder can move, so they are
/// allowed at startup and the scope in `tauri.conf.json` stays empty.
fn window_media_dirs(paths: &AppPaths) -> [PathBuf; 2] {
    [paths.outputs_dir(), paths.avatars_dir()]
}

fn close_window(app: &tauri::AppHandle) {
    if let (Some(window), Ok(paths)) = (app.get_webview_window("main"), AppPaths::resolve()) {
        save_window(&window, &paths, true);
    }
}

// These commands carry credentials, pairing details, or raw media.
fn log_desktop_payload(command: &str) -> bool {
    !matches!(
        command,
        "status"
            | "get_settings"
            | "save_settings"
            | "remember_columns"
            | "remember_window"
            | "set_device"
            | "set_last_chat"
            | "enable_mocks"
            | "provider_action"
            | "network_action"
            | "mcp_access_action"
            | "upload_gallery_image"
            | "attach_bytes"
            | "transcribe_recording"
    )
}

#[tauri::command]
fn log_desktop_reply(command: String, success: bool, detail: Option<serde_json::Value>) {
    if command != "webview" && !DESKTOP_COMMANDS.contains(&command.as_str()) {
        return;
    }
    if let Ok(paths) = AppPaths::resolve() {
        if !success || log_desktop_payload(&command) {
            logging::desktop_reply(
                &paths,
                &command,
                success,
                if log_desktop_payload(&command) {
                    detail.as_ref()
                } else {
                    None
                },
            );
        }
    }
}

macro_rules! desktop_commands {
    ($($command:ident),* $(,)?) => {
        const DESKTOP_COMMANDS: &[&str] = &[$(stringify!($command)),*];

        fn desktop_invoke(invoke: tauri::ipc::Invoke<tauri::Wry>) -> bool {
            let command = invoke.message.command();
            if command != "log_desktop_reply" && DESKTOP_COMMANDS.contains(&command) {
                if let Ok(paths) = AppPaths::resolve() {
                    let detail = match invoke.message.payload() {
                        tauri::ipc::InvokeBody::Json(value) if log_desktop_payload(command) => {
                            Some(value)
                        }
                        _ => None,
                    };
                    logging::desktop_request(&paths, command, detail);
                }
            }
            let handle: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool =
                tauri::generate_handler![$($command),*, log_desktop_reply];
            handle(invoke)
        }
    };
}

desktop_commands![
    status,
    os_prefers_dark,
    os_language,
    machine_stats,
    set_device,
    get_settings,
    save_settings,
    get_response_settings,
    save_response_settings,
    set_last_chat,
    remember_window,
    toggle_fullscreen,
    open_assistant_window,
    close_assistant_window,
    focus_main_window,
    remember_columns,
    enable_mocks,
    install_runner,
    download_model,
    pause_download,
    stop_download,
    cancel_download,
    resume_download,
    download_status,
    list_downloads,
    delete_download,
    delete_installed_model,
    search_models,
    recommend_models,
    hub_model,
    open_readme_link,
    download_hub_model,
    install_recommended_model,
    list_installed_models,
    generate,
    generate_stream,
    generate_image,
    image_model_layout,
    use_image_part,
    use_image_parts,
    check_image_part,
    pick_image_part,
    download_image_part,
    generate_audio,
    attach_bytes,
    transcribe,
    speech_plan,
    install_speech_model,
    transcribe_recording,
    helper_debug,
    network_action,
    mcp_access_action,
    provider_action,
    provider_consent,
    search_type_models,
    list_profiles,
    save_profile,
    set_profile_avatar,
    set_profile_avatar_from_gallery,
    link_profile_setup,
    list_setups,
    default_compression_prompt,
    model_context_limit,
    model_thinking,
    set_model_thinking,
    save_setup,
    copy_setup,
    delete_setup,
    copy_profile,
    delete_profile,
    list_memories,
    save_memory,
    delete_memory,
    mark_memory_persona,
    list_memory_banks,
    create_memory_bank,
    rename_memory_bank,
    delete_memory_bank,
    copy_memory_bank,
    set_profile_bank,
    list_bank_memories,
    save_bank_memory,
    list_bank_summaries,
    save_bank_summary,
    delete_bank_summary,
    search_history,
    recommend_embedding_models,
    embedding_change_warning,
    memory_embedding_plan,
    ensure_memory_embedding,
    embedding_error,
    pick_files,
    reindex_embeddings,
    list_chats,
    start_chat,
    rename_chat,
    delete_chat,
    send_chat,
    send_chat_stream,
    reply_chat_stream,
    save_chat_conversation,
    resolved_conversation,
    preview_chat_image,
    request_chat_image,
    accept_chat_image,
    list_gallery,
    upload_gallery_image,
    set_gallery_references,
    image_reference_reports,
    delete_gallery_item,
    generate_gallery_image,
    edit_message,
    rollback_chat,
    branch_chat,
    regenerate_chat,
    regenerate_chat_stream,
    stop_generate,
    image_generation_status,
    stop_image_generation,
    stop_reply_generation
];

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        storyloom_core::resident::release_loaded();
        previous(info);
    }));
    let builder = tauri::Builder::default();
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    let builder = builder.plugin(single_instance::plugin());
    builder
        .setup(|app| {
            if let Ok(runtime) = Runtime::open() {
                logging::event(
                    &runtime.paths,
                    "desktop",
                    "application",
                    LogLevel::Info,
                    "start",
                    None::<()>,
                );
                // The folders must exist first, so the scope also matches their resolved paths.
                let _ = runtime.paths.ensure_layout();
                for dir in window_media_dirs(&runtime.paths) {
                    // Not recursive: files in subfolders stay closed.
                    let _ = app.asset_protocol_scope().allow_directory(dir, false);
                }
            }
            if let Some(window) = app.get_webview_window("main") {
                match AppPaths::resolve() {
                    Ok(paths) => restore_window(&window, &paths),
                    Err(_) => {
                        place_window(&window, launch_placement(&window, &Settings::default()));
                        let _ = window.show();
                    }
                }
            }
            if let Ok(runtime) = Runtime::open() {
                storyloom_core::owned::reap_orphans(&runtime.paths);
                let handle = app.handle().clone();
                storyloom_core::scheduler::set_status_listener(move |phase| {
                    let _ = handle.emit("chat-status", phase);
                });
                storyloom_core::scheduler::enable();
                storyloom_core::python_env::enable_desktop();
                storyloom_core::background::start(&runtime.paths);
                let network =
                    logging::Operation::start(&runtime.paths, "network", "resume", None::<()>);
                network.finish_metadata(storyloom_core::network::resume(&runtime.paths).is_ok());
                let mcp = logging::Operation::start(&runtime.paths, "mcp", "resume", None::<()>);
                mcp.finish_metadata(storyloom_core::mcp_access::resume(&runtime.paths).is_ok());
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if assistant_window::handle_event(window.app_handle(), window.label(), event) {
                return;
            }
            if matches!(
                event,
                tauri::WindowEvent::Resized(_)
                    | tauri::WindowEvent::Moved(_)
                    | tauri::WindowEvent::ScaleFactorChanged { .. }
                    | tauri::WindowEvent::Focused(_)
            ) {
                window_changed();
            }
            if matches!(event, tauri::WindowEvent::CloseRequested { .. }) {
                assistant_window::close_all(window.app_handle());
                close_window(window.app_handle());
                storyloom_core::resident::release_loaded();
            }
            if let tauri::WindowEvent::ThemeChanged(theme) = event {
                use tauri::Emitter;
                let _ = window.emit("os-theme", matches!(theme, tauri::Theme::Dark));
            }
        })
        .invoke_handler(desktop_invoke)
        .build(tauri::generate_context!())
        .expect("error while running Storyloom")
        .run(|app, event| {
            // macOS reopens a running bundle in place instead of launching it again.
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::RunEvent::Reopen { .. }) {
                single_instance::focus_main(app);
            }
            if matches!(
                event,
                tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
            ) {
                if matches!(event, tauri::RunEvent::Exit) {
                    if let Ok(paths) = AppPaths::resolve() {
                        logging::event(
                            &paths,
                            "desktop",
                            "application",
                            LogLevel::Info,
                            "exit",
                            None::<()>,
                        );
                    }
                }
                close_window(app);
                storyloom_core::network::shutdown_all();
                storyloom_core::mcp_access::shutdown_all();
                storyloom_core::scheduler::shutdown();
                storyloom_core::resident::release_loaded();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;
    use storyloom_core::i18n::{self, keys::core::names, Arg};
    use storyloom_core::settings::app_locale;
    use tempfile::tempdir;

    #[test]
    fn macos_bundle_explains_local_network_access() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["bundle"]["macOS"]["infoPlist"], "Info.plist");
        assert!(include_str!("../Info.plist").contains("<key>NSLocalNetworkUsageDescription</key>"));
    }

    #[test]
    fn the_window_reads_only_outputs_and_avatars() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        assert_eq!(
            window_media_dirs(&paths),
            [dir.path().join("outputs"), dir.path().join("avatars")]
        );
    }

    #[test]
    fn commands_use_isolated_local_home() {
        let dir = tempdir().unwrap();
        std::env::set_var("STORYLOOM_HOME", dir.path());
        let status = tauri::async_runtime::block_on(status()).unwrap();
        assert!(status.get("recommendation").is_some());
        assert!(status
            .get("os_dark")
            .and_then(|value| value.as_bool())
            .is_some());
        assert_eq!(os_prefers_dark(), storyloom_core::os_prefers_dark());
        assert_eq!(os_language(), storyloom_core::os_language());
        assert_eq!(status["os_language"], os_language());
        let stats = tauri::async_runtime::block_on(machine_stats()).unwrap();
        assert!(stats.get("loaded_models").is_some());
        assert!(
            stats
                .get("total_memory_bytes")
                .and_then(|value| value.as_u64())
                .unwrap_or(0)
                > 0
        );
        assert!(set_device("cpu".into()).is_ok());
        assert!(set_device("tpu".into()).is_err());
        let loaded = get_settings().unwrap();
        assert_eq!(loaded.get("theme").unwrap(), "system");
        let mut settings: Settings = serde_json::from_value(loaded).unwrap();
        settings.theme = "porcelain".into();
        settings.language = "en-US".into();
        assert!(save_settings(settings, None).is_ok());
        assert_eq!(get_settings().unwrap().get("theme").unwrap(), "porcelain");
        assert!(remember_window(1280, 800).is_ok());
        assert!(remember_columns(storyloom_core::app::ColumnSizes {
            chat_rail: 300,
            chat_panel: 320,
            profile_rail: 280,
            profile_panel: 300,
            model_rail: 280,
            model_panel: 300,
            settings_rail: 280,
            settings_panel: 320,
            search_results: 420,
            help_nav: 260,
            memory_rail: 280,
        })
        .is_ok());
        assert!(set_last_chat(Some("missing".into())).is_err());
        assert!(set_last_chat(None).is_ok());
        assert!(install_runner("missing".into()).is_err());
        assert!(download_model_blocking("missing".into()).is_err());
        assert_eq!(download_status().unwrap().get("state").unwrap(), "idle");
        assert!(pause_download(None).is_err());
        assert!(stop_download(None).is_err());
        assert!(
            storyloom_core::download::cancel_download(&Runtime::open().unwrap().paths).is_err()
        );
        assert!(tauri::async_runtime::block_on(list_downloads())
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(storyloom_core::download::delete_download(
            &Runtime::open().unwrap().paths,
            "missing"
        )
        .is_err());
        assert!(delete_installed_model("missing".into()).is_err());
        assert!(download_model_blocking("missing".into()).is_err());
        assert!(search_models_blocking("".into(), None, None, None, None).is_err());
        assert!(
            search_models_blocking("tiny".into(), Some("onnx".into()), None, None, None).is_err()
        );
        assert!(hub_model_blocking("bad".into(), None).is_err());
        assert!(readme_link("https://example.test/docs?a=1&b=2#top"));
        assert!(readme_link("http://example.test"));
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https:///x",
            "https://a@b.test",
            "https://a.test/x y",
            "https://a.test/\"x",
        ] {
            assert!(!readme_link(bad));
        }
        assert!(open_readme_link("file:///etc/passwd".into()).is_err());
        assert!(download_hub_model_blocking("bad".into(), None).is_err());
        assert!(tauri::async_runtime::block_on(install_recommended_model("bad".into())).is_err());
        assert!(tauri::async_runtime::block_on(list_installed_models())
            .unwrap()
            .as_array()
            .unwrap()
            .is_empty());
        assert!(tauri::async_runtime::block_on(generate("Hello".into(), None, None)).is_err());
        assert!(tauri::async_runtime::block_on(generate(
            "Hello".into(),
            Some("smollm-135m-instruct-mlx-4bit".into()),
            None
        ))
        .is_err());
        assert!(
            tauri::async_runtime::block_on(generate_image("apple".into(), None, None)).is_err()
        );
        assert!(tauri::async_runtime::block_on(generate_audio("Hello".into(), None)).is_err());
        assert!(attach_bytes("note.txt".into(), b"hi".to_vec()).is_ok());
        assert!(tauri::async_runtime::block_on(transcribe(
            dir.path().join("missing.wav").to_string_lossy().into(),
        ))
        .is_err());
        assert!(speech_plan().is_ok());
        assert!(tauri::async_runtime::block_on(transcribe_recording(Vec::new())).is_err());
        assert!(helper_debug(Default::default()).is_err());
        let network = tauri::async_runtime::block_on(network_action(
            storyloom_core::network::NetworkAction::Read,
        ))
        .unwrap();
        assert!(!network.enabled);
        let access = tauri::async_runtime::block_on(mcp_access_action(
            storyloom_core::mcp_access::McpAccessAction::Read,
        ))
        .unwrap();
        assert!(!access.enabled);
        assert!(tauri::async_runtime::block_on(mcp_access_action(
            storyloom_core::mcp_access::McpAccessAction::NewToken,
        ))
        .is_err());
        let providers = tauri::async_runtime::block_on(provider_action(
            storyloom_core::providers::ProviderAction::Status,
        ))
        .unwrap();
        assert!(providers["providers"].is_array());
        assert!(tauri::async_runtime::block_on(search_type_models(Default::default())).is_err());
        assert!(tauri::async_runtime::block_on(provider_action(
            storyloom_core::providers::ProviderAction::Models {
                provider: "missing".into(),
                kind: String::new()
            },
        ))
        .is_err());
        {
            let paths = AppPaths::resolve().unwrap();
            assert!(
                !tauri::async_runtime::block_on(image_generation_status())
                    .unwrap()
                    .active
            );
            let _session = storyloom_core::image_job::ImageSession::begin(&paths).unwrap();
            storyloom_core::image_job::set_source(&paths, "chat", Some("chat-test"));
            let progress = tauri::async_runtime::block_on(image_generation_status()).unwrap();
            assert!(progress.active);
            assert_eq!(progress.chat_id.as_deref(), Some("chat-test"));
            tauri::async_runtime::block_on(stop_reply_generation()).unwrap();
            assert!(paths.generate_stop_path().exists());
            assert!(!storyloom_core::image_job::stop_path(&paths).exists());
            std::fs::remove_file(paths.generate_stop_path()).unwrap();
            tauri::async_runtime::block_on(stop_image_generation()).unwrap();
            assert!(storyloom_core::image_job::stop_path(&paths).exists());
            assert!(!paths.generate_stop_path().exists());
        }
        assert!(tauri::async_runtime::block_on(stop_generate())
            .unwrap()
            .get("stopped")
            .is_some());
        assert!(list_profiles().unwrap().as_array().unwrap().is_empty());
        assert!(list_setups().unwrap().as_array().unwrap().is_empty());
        assert_eq!(list_chats().unwrap().as_array().unwrap().len(), 1);
        assert_eq!(list_chats().unwrap().as_array().unwrap()[0]["helper"], true);
        let user = save_profile(ProfileDraft {
            kind: Some(storyloom_core::ProfileKind::User),
            name: "Miguel".into(),
            ..ProfileDraft::default()
        })
        .unwrap();
        let ai = save_profile(ProfileDraft {
            kind: Some(storyloom_core::ProfileKind::Ai),
            name: "Mara".into(),
            ..ProfileDraft::default()
        })
        .unwrap();
        let chat = start_chat(
            user.get("id").unwrap().as_str().unwrap().into(),
            ai.get("id").unwrap().as_str().unwrap().into(),
            None,
        )
        .unwrap();
        let locale = app_locale(&AppPaths::resolve().unwrap());
        let expected = i18n::format(
            locale,
            names::CHAT,
            &[("user", Arg::from("Miguel")), ("ai", Arg::from("Mara"))],
        );
        assert_eq!(chat.get("name").unwrap(), expected.as_str());
        assert!(rename_chat(
            chat.get("id").unwrap().as_str().unwrap().into(),
            "Harbor".into()
        )
        .is_ok());
        assert!(delete_chat("missing".into(), false).is_err());
        assert!(tauri::async_runtime::block_on(generate("Hello".into(), None, None)).is_err());
        std::env::set_var("STORYLOOM_MOCK_DELAY_MS", "0");
        assert!(enable_mocks().is_ok());
        assert!(tauri::async_runtime::block_on(generate(
            "Hello".into(),
            Some("mock-chat".into()),
            None
        ))
        .is_ok());
        let sent = tauri::async_runtime::block_on(send_chat(
            chat.get("id").unwrap().as_str().unwrap().into(),
            "Hello".into(),
        ))
        .unwrap();
        assert!(sent.get("messages").unwrap().as_array().unwrap().len() >= 2);
        let chat_id = chat.get("id").unwrap().as_str().unwrap().to_string();
        let message_id = sent.get("messages").unwrap()[0]
            .get("id")
            .unwrap()
            .as_str()
            .unwrap()
            .to_string();
        assert!(edit_message(chat_id.clone(), message_id.clone(), "Hello harbor".into()).is_ok());
        let branched = branch_chat(chat_id.clone(), message_id.clone()).unwrap();
        assert_eq!(
            branched.get("messages").unwrap().as_array().unwrap().len(),
            1
        );
        assert!(rollback_chat(chat_id.clone(), message_id).is_ok());
        assert!(tauri::async_runtime::block_on(regenerate_chat(chat_id.clone(), None)).is_ok());
        let ai_id = ai.get("id").unwrap().as_str().unwrap().to_string();
        assert!(tauri::async_runtime::block_on(request_chat_image(chat_id, None)).is_ok());
        assert_eq!(
            list_gallery(ai_id.clone())
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            1
        );
        let made = tauri::async_runtime::block_on(generate_gallery_image(
            ai_id.clone(),
            "harbor\nName: Mara.".into(),
            "harbor".into(),
            None,
            None,
        ))
        .unwrap();
        let made = made[0].clone();
        assert_eq!(made.get("prompt").unwrap(), "harbor");
        assert_eq!(
            list_gallery(ai_id.clone())
                .unwrap()
                .as_array()
                .unwrap()
                .len(),
            2
        );
        let made_id = made.get("id").unwrap().as_str().unwrap().to_string();
        delete_gallery_item(made_id).unwrap();
        assert_eq!(list_gallery(ai_id).unwrap().as_array().unwrap().len(), 1);
        assert!(delete_gallery_item("missing".into()).is_err());
        assert!(tauri::async_runtime::block_on(generate_gallery_image(
            "missing".into(),
            "harbor".into(),
            "harbor".into(),
            None,
            Some(2),
        ))
        .is_err());
        std::env::remove_var("STORYLOOM_MOCK_DELAY_MS");
        assert!(save_setup(ModelSetupDraft {
            name: "Missing".into(),
            model_id: "missing".into(),
            ..ModelSetupDraft::default()
        })
        .is_err());
        assert!(tauri::async_runtime::block_on(model_context_limit("missing".into())).is_err());
        assert!(copy_setup("missing".into()).is_err());
        assert!(delete_setup("missing".into()).is_err());
        assert!(copy_profile("missing".into()).is_err());
        assert!(delete_profile("missing".into()).is_err());
        assert!(list_memories(chat.get("id").unwrap().as_str().unwrap().into()).is_ok());
        assert!(!list_memory_banks().unwrap().as_array().unwrap().is_empty());
        let bank = create_memory_bank("Harbor notes".into()).unwrap();
        let bank_id = bank.get("id").unwrap().as_str().unwrap().to_string();
        assert!(rename_memory_bank(bank_id.clone(), "Harbor".into()).is_ok());
        let copied_bank = copy_memory_bank(bank_id.clone()).unwrap();
        assert!(save_bank_memory(
            bank_id.clone(),
            MemoryDraft {
                text: "The spare key is under the chart.".into(),
                ..MemoryDraft::default()
            }
        )
        .is_ok());
        assert!(
            list_bank_memories(bank_id.clone())
                .unwrap()
                .as_array()
                .unwrap()
                .len()
                >= 1
        );
        let summary =
            save_bank_summary(bank_id.clone(), None, "They met at the harbor.".into()).unwrap();
        assert!(
            list_bank_summaries(bank_id.clone())
                .unwrap()
                .as_array()
                .unwrap()
                .len()
                >= 1
        );
        assert!(save_bank_summary(
            bank_id.clone(),
            Some(summary.get("id").unwrap().as_str().unwrap().into()),
            "They stayed at the harbor.".into()
        )
        .is_ok());
        assert!(delete_bank_summary(summary.get("id").unwrap().as_str().unwrap().into()).is_ok());
        assert!(set_profile_bank(
            user.get("id").unwrap().as_str().unwrap().into(),
            Some(bank_id.clone())
        )
        .is_err());
        assert!(set_profile_bank(
            ai.get("id").unwrap().as_str().unwrap().into(),
            Some(bank_id.clone())
        )
        .is_ok());
        assert!(set_profile_bank(ai.get("id").unwrap().as_str().unwrap().into(), None).is_ok());
        assert!(
            delete_memory_bank(copied_bank.get("id").unwrap().as_str().unwrap().into()).is_ok()
        );
        assert!(delete_memory_bank(bank_id).is_ok());
        let memory = save_memory(MemoryDraft {
            chat_id: Some(chat.get("id").unwrap().as_str().unwrap().into()),
            persona_id: Some(ai.get("id").unwrap().as_str().unwrap().into()),
            text: "Mara keeps a lantern.".into(),
            ..MemoryDraft::default()
        })
        .unwrap();
        assert!(mark_memory_persona(
            memory.get("id").unwrap().as_str().unwrap().into(),
            ai.get("id").unwrap().as_str().unwrap().into()
        )
        .is_ok());
        assert!(search_history(
            Some(chat.get("id").unwrap().as_str().unwrap().into()),
            "Hello".into()
        )
        .is_ok());
        assert!(recommend_embedding_models().is_ok());
        assert!(embedding_change_warning("mock-embed".into()).is_ok());
        assert!(reindex_embeddings(Some("mock-embed".into())).is_ok());
        assert!(delete_memory(memory.get("id").unwrap().as_str().unwrap().into()).is_ok());
        assert!(link_profile_setup(
            ai.get("id").unwrap().as_str().unwrap().into(),
            Some("missing".into())
        )
        .is_err());
        assert!(set_profile_avatar(
            user.get("id").unwrap().as_str().unwrap().into(),
            dir.path().join("missing.png").to_string_lossy().into()
        )
        .is_err());
        let response = get_response_settings().unwrap();
        assert!(save_response_settings(response).is_ok());
        assert!(!default_compression_prompt().is_empty());
        assert!(tauri::async_runtime::block_on(download_model("missing".into())).is_err());
        assert!(gated(true, || Ok(serde_json::Value::Null)).is_ok());
        assert!(gated(false, || Ok(serde_json::Value::Null)).is_err());
        assert!(tauri::async_runtime::block_on(cancel_download(None)).is_err());
        assert!(tauri::async_runtime::block_on(delete_download("missing".into())).is_err());
        assert!(tauri::async_runtime::block_on(resume_download("missing".into())).is_err());
        assert!(recommend_models_blocking(None, None, Some("onnx".into()), None, None).is_err());
        assert!(tauri::async_runtime::block_on(recommend_models(
            None,
            None,
            Some("onnx".into()),
            None,
            None
        ))
        .is_err());
        assert!(
            tauri::async_runtime::block_on(search_models("".into(), None, None, None, None))
                .is_err()
        );
        assert!(tauri::async_runtime::block_on(hub_model("bad".into(), None)).is_err());
        assert!(tauri::async_runtime::block_on(download_hub_model("bad".into(), None)).is_err());
        assert!(tauri::async_runtime::block_on(image_model_layout("missing".into())).is_err());
        assert!(tauri::async_runtime::block_on(use_image_part(
            "missing".into(),
            "vae".into(),
            dir.path().join("missing.bin").to_string_lossy().into()
        ))
        .is_err());
        assert!(tauri::async_runtime::block_on(use_image_parts(
            "missing".into(),
            Default::default()
        ))
        .is_err());
        assert_eq!(
            check_image_part("encoder.gguf.part".into()).status,
            "incomplete"
        );
        assert!(tauri::async_runtime::block_on(download_image_part(
            "missing".into(),
            "vae".into(),
            "bad".into(),
            "weights.bin".into()
        ))
        .is_err());
        assert!(tauri::async_runtime::block_on(generate_image(
            "apple".into(),
            Some("mock-image".into()),
            None
        ))
        .is_ok());
        assert!(tauri::async_runtime::block_on(generate_audio(
            "Hello".into(),
            Some("mock-audio".into()),
        ))
        .is_ok());
        let saved = save_setup(ModelSetupDraft {
            name: "Night".into(),
            model_id: "mock-chat".into(),
            ..ModelSetupDraft::default()
        })
        .unwrap();
        let setup_id = saved.get("id").unwrap().as_str().unwrap().to_string();
        assert!(tauri::async_runtime::block_on(model_context_limit("mock-chat".into())).is_ok());
        assert!(!model_thinking("mock-chat".into()).unwrap().supported);
        assert!(set_model_thinking("mock-chat".into(), true).is_err());
        let copied_setup = copy_setup(setup_id.clone()).unwrap();
        assert!(delete_setup(copied_setup.get("id").unwrap().as_str().unwrap().into()).is_ok());
        assert!(delete_setup(setup_id).is_ok());
        let copied_profile = copy_profile(ai.get("id").unwrap().as_str().unwrap().into()).unwrap();
        assert!(delete_profile(copied_profile.get("id").unwrap().as_str().unwrap().into()).is_ok());
        assert!(memory_embedding_plan().is_ok());
        let _ = ensure_memory_embedding();
        let _ = embedding_error();
        let chat_id = chat.get("id").unwrap().as_str().unwrap().to_string();
        assert!(save_chat_conversation(
            chat_id.clone(),
            Some("short".into()),
            Some(true),
            Some("sometimes".into())
        )
        .is_ok());
        assert!(resolved_conversation(chat_id.clone()).is_ok());
        assert!(accept_chat_image(chat_id.clone(), "missing".into()).is_err());
        let uploaded = upload_gallery_image(
            ai.get("id").unwrap().as_str().unwrap().into(),
            "harbor.png".into(),
            b"\x89PNG\r\n\x1a\n".to_vec(),
        )
        .unwrap();
        assert!(set_profile_avatar_from_gallery(
            ai.get("id").unwrap().as_str().unwrap().into(),
            uploaded.get("id").unwrap().as_str().unwrap().into(),
        )
        .is_ok());
        assert!(
            set_gallery_references(ai.get("id").unwrap().as_str().unwrap().into(), Vec::new())
                .is_ok()
        );
        assert!(image_reference_reports().is_ok());
        assert!(delete_chat(chat_id, false).is_ok());
        std::env::remove_var("STORYLOOM_HOME");
    }
}

#[cfg(test)]
#[path = "../i18n_markup.rs"]
mod i18n_markup;

#[cfg(test)]
mod i18n_markup_tests {
    use super::i18n_markup::markup_problems;
    use std::fs;
    use std::path::Path;

    #[test]
    fn markup_translations_name_english_entries() {
        let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui");
        let markup = fs::read_to_string(ui.join("index.html")).unwrap();
        assert!(markup_problems(&ui, &markup).is_empty());

        let dir = tempfile::tempdir().unwrap();
        let english = dir.path().join("locales/en-US");
        fs::create_dir_all(&english).unwrap();
        fs::write(
            dir.path().join("locales/locales.json"),
            r#"{"namespaces":["app","other","core"]}"#,
        )
        .unwrap();
        fs::write(english.join("app.json"), r#"{"send":"Send","group":{"one":"One"},"list":["A"],"count":{"$plural":"n","other":"{n}"}}"#).unwrap();
        fs::write(english.join("core.json"), r#"{"done":"Done"}"#).unwrap();
        fs::write(english.join("other.json"), r#"{"done":"Done"}"#).unwrap();
        let good = r#"<a data-i18n="send" data-i18n-aria='group.one' data-i18n-placeholder=list.0>
            <b data-i18n = "app.count" data-i18n-title="other.done" x-data-i18n="ignored">"#;
        assert!(markup_problems(dir.path(), good).is_empty());
        let bad = r#"<a data-i18n="missing"><b data-i18n-aria="group"><c data-i18n>
            <d data-i18n="count.other"><e data-i18n="done"><f data-i18n="list.1.x"><g data-i18n="core.done"><h data-i18n-foo="send">"#;
        let problems = markup_problems(dir.path(), bad);
        assert_eq!(problems.len(), 8, "{problems:?}");
        assert_eq!(
            problems[7],
            r#"[en-US] ui/index.html: data-i18n-foo="send": unknown attribute"#
        );
        assert_eq!(
            problems[1],
            r#"[en-US] ui/index.html: data-i18n-aria="group": no such English entry"#
        );
        assert_eq!(markup_problems(&dir.path().join("none"), good).len(), 5);
    }
}

#[cfg(test)]
#[path = "../info_plist.rs"]
mod info_plist;

#[cfg(test)]
mod info_plist_tests {
    use super::info_plist::info_plist_problems;
    use std::fs;
    use std::path::Path;

    #[test]
    fn permission_prompts_match_every_locale() {
        let app = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ui = app.join("../ui");
        assert_eq!(info_plist_problems(app, &ui), Vec::<String>::new());

        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("locales/en-US")).unwrap();
        fs::write(
            dir.path().join("locales/locales.json"),
            r#"{"default":"en-US","locales":[{"id":"en-US"},{}]}"#,
        )
        .unwrap();
        fs::write(
            dir.path().join("locales/en-US/core.json"),
            r#"{"permissions":{"microphone":"Say \"hi\""}}"#,
        )
        .unwrap();
        let problems = info_plist_problems(dir.path(), dir.path());
        assert_eq!(problems.len(), 6, "{problems:?}");
        assert_eq!(problems[0], "[en-US] src-tauri/Info.plist: NSMicrophoneUsageDescription: differs from permissions.microphone");
    }

    #[test]
    fn permission_prompts_accept_crlf_line_endings() {
        let app = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ui = app.join("../ui");
        let dir = tempfile::tempdir().unwrap();
        fs::copy(
            app.join("tauri.conf.json"),
            dir.path().join("tauri.conf.json"),
        )
        .unwrap();

        let mut files = vec![Path::new("Info.plist").to_path_buf()];
        for entry in fs::read_dir(app.join("locales")).unwrap() {
            let folder = Path::new("locales").join(entry.unwrap().file_name());
            fs::create_dir_all(dir.path().join(&folder)).unwrap();
            files.push(folder.join("InfoPlist.strings"));
        }
        for file in files {
            let text = fs::read_to_string(app.join(&file)).unwrap();
            let crlf = text.replace("\r\n", "\n").replace('\n', "\r\n");
            fs::write(dir.path().join(&file), crlf).unwrap();
        }

        assert_eq!(info_plist_problems(dir.path(), &ui), Vec::<String>::new());
    }
}
