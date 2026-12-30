//! Keeps one desktop app running. The `storyloom` CLI is a separate binary and takes no part in this.

use std::sync::atomic::Ordering;

use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

use crate::WINDOW_CLOSED;

/// A later launch hands off to the running app and exits before any window or data is opened.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_single_instance::init(|app: &AppHandle<R>, _args, _cwd| {
        let handle = app.clone();
        // Window changes apply in order on the main thread, and macOS reports from another one.
        let _ = app.run_on_main_thread(move || focus_main(&handle));
    })
}

pub fn focus_main<R: Runtime>(app: &AppHandle<R>) {
    if WINDOW_CLOSED.load(Ordering::SeqCst) {
        return;
    }
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    #[cfg(target_os = "macos")]
    let _ = app.show();
    bring_forward(&TauriWindow(&window));
}

trait ForwardWindow {
    fn minimized(&self) -> bool;
    fn visible(&self) -> bool;
    fn unminimize(&self);
    fn show(&self);
    fn focus(&self);
}

/// Brings the window forward and leaves its size, position, maximized and full screen state alone.
fn bring_forward(window: &impl ForwardWindow) {
    if window.minimized() {
        window.unminimize();
    }
    if !window.visible() {
        window.show();
    }
    window.focus();
}

struct TauriWindow<'a, R: Runtime>(&'a WebviewWindow<R>);

impl<R: Runtime> ForwardWindow for TauriWindow<'_, R> {
    fn minimized(&self) -> bool {
        self.0.is_minimized().unwrap_or(false)
    }
    fn visible(&self) -> bool {
        self.0.is_visible().unwrap_or(true)
    }
    fn unminimize(&self) {
        let _ = self.0.unminimize();
    }
    fn show(&self) {
        let _ = self.0.show();
    }
    fn focus(&self) {
        let _ = self.0.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use tauri::plugin::Plugin;
    use tauri::test::{mock_builder, mock_context, noop_assets, MockRuntime};
    use tauri::WebviewWindowBuilder;

    use super::*;

    struct Recorder {
        minimized: bool,
        visible: bool,
        steps: RefCell<Vec<&'static str>>,
    }

    impl Recorder {
        fn run(minimized: bool, visible: bool) -> Vec<&'static str> {
            let window = Recorder {
                minimized,
                visible,
                steps: RefCell::default(),
            };
            bring_forward(&window);
            window.steps.into_inner()
        }
    }

    impl ForwardWindow for Recorder {
        fn minimized(&self) -> bool {
            self.minimized
        }
        fn visible(&self) -> bool {
            self.visible
        }
        fn unminimize(&self) {
            self.steps.borrow_mut().push("unminimize");
        }
        fn show(&self) {
            self.steps.borrow_mut().push("show");
        }
        fn focus(&self) {
            self.steps.borrow_mut().push("focus");
        }
    }

    #[test]
    fn a_visible_window_is_only_focused() {
        assert_eq!(Recorder::run(false, true), ["focus"]);
    }

    #[test]
    fn a_minimized_or_hidden_window_comes_back() {
        assert_eq!(Recorder::run(true, true), ["unminimize", "focus"]);
        assert_eq!(Recorder::run(false, false), ["show", "focus"]);
    }

    #[test]
    fn the_plugin_is_the_single_instance_plugin() {
        assert_eq!(plugin::<MockRuntime>().name(), "single-instance");
    }

    #[test]
    fn focusing_reaches_the_main_window() {
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        focus_main(app.handle());
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        let forward = TauriWindow(&window);
        forward.unminimize();
        forward.show();
        focus_main(app.handle());
        assert!(!forward.minimized());
        assert!(forward.visible());
    }
}
