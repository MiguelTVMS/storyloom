//! The setup assistant's own window. The main window owns the chat and decides when this opens.

use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WebviewWindowBuilder, WindowEvent};

const PREFIX: &str = "assistant-";
pub const CLOSED: &str = "assistant-window-closed";

fn label(session: u64) -> String {
    format!("{PREFIX}{session}")
}

/// The session of an assistant window, or `None` for any other window.
pub fn session(label: &str) -> Option<u64> {
    label.strip_prefix(PREFIX)?.parse().ok()
}

/// Opens a free-standing window for the assistant. Each session has its own label, so a window
/// that is still closing never blocks the next one.
pub fn open<R: Runtime>(app: &AppHandle<R>, session: u64, title: &str) -> Result<(), String> {
    close_all(app);
    let page = WebviewUrl::App(format!("assistant.html?session={session}").into());
    WebviewWindowBuilder::new(app, label(session), page)
        .title(title)
        .inner_size(440.0, 640.0)
        .min_inner_size(320.0, 360.0)
        .resizable(true)
        .focused(true)
        .build()
        .map(|_| ())
        .map_err(|err| err.to_string())
}

pub fn close_all<R: Runtime>(app: &AppHandle<R>) {
    for (name, window) in app.webview_windows() {
        if session(&name).is_some() {
            let _ = window.destroy();
        }
    }
}

/// Handles events of the assistant window and tells the main window when it is gone.
/// Returns `false` for other windows.
pub fn handle_event<R: Runtime>(app: &AppHandle<R>, label: &str, event: &WindowEvent) -> bool {
    let Some(session) = session(label) else {
        return false;
    };
    if matches!(event, WindowEvent::Destroyed) {
        let _ = app.emit(CLOSED, session);
    }
    true
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::channel;

    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri::Listener;

    use super::*;

    #[test]
    fn opens_one_assistant_window_and_reports_its_end() {
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        let handle = app.handle();
        let main = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .unwrap();
        open(handle, 1, "Setup").unwrap();
        assert!(handle.get_webview_window("assistant-1").is_some());
        open(handle, 2, "Setup").unwrap();
        assert!(handle.get_webview_window("assistant-2").is_some());
        close_all(handle);
        assert!(handle.get_webview_window(main.label()).is_some());

        let (sender, receiver) = channel();
        handle.listen(CLOSED, move |event| {
            let _ = sender.send(event.payload().to_string());
        });
        assert!(!handle_event(handle, "main", &WindowEvent::Destroyed));
        assert!(handle_event(
            handle,
            "assistant-2",
            &WindowEvent::Focused(true)
        ));
        assert!(receiver.try_recv().is_err());
        assert!(handle_event(handle, "assistant-2", &WindowEvent::Destroyed));
        assert_eq!(receiver.recv().unwrap(), "2");
        assert_eq!(session("assistant-x"), None);
    }
}
