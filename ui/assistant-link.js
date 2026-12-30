// Carries assistant state and actions between the main window and the assistant window.
export const TO_WINDOW = "assistant-state";
export const TO_HOST = "assistant-action";
export const WINDOW_CLOSED = "assistant-window-closed";
const CHANNEL = "storyloom-assistant";
const POLL_MS = 300;

export function assistantPage(session) {
  return `assistant.html?session=${session}`;
}

function tauriEvents(win) {
  return win.__TAURI__?.core && win.__TAURI__.event ? win.__TAURI__.event : null;
}

function channel(win) {
  return new win.BroadcastChannel(CHANNEL);
}

// The main window's side.
export function createHostLink(win, backend) {
  const events = backend.preview ? null : tauriEvents(win);
  if (events) {
    return {
      listen: (onAction, onClosed) => Promise.all([
        events.listen(TO_HOST, (event) => onAction(event.payload)),
        events.listen(WINDOW_CLOSED, (event) => onClosed(event.payload)),
      ]),
      send: (payload) => events.emit(TO_WINDOW, payload),
      open: (session, title) => backend.invoke("open_assistant_window", { session, title }),
      close: () => backend.invoke("close_assistant_window"),
      focusHost: () => backend.invoke("focus_main_window"),
    };
  }
  let bus = null;
  let popup = null;
  let poll = 0;
  let closed = () => {};
  const stopWatching = () => {
    win.clearInterval(poll);
    poll = 0;
    popup = null;
  };
  return {
    listen: async (onAction, onClosed) => {
      bus = channel(win);
      closed = onClosed;
      bus.onmessage = (event) => {
        if (event.data?.to === TO_HOST) onAction(event.data.payload);
      };
      win.addEventListener("pagehide", () => popup?.close());
    },
    send: (payload) => bus?.postMessage({ to: TO_WINDOW, payload }),
    open: async (session) => {
      popup = win.open(assistantPage(session), `storyloom-assistant-${session}`, "popup,width=440,height=640");
      if (!popup) throw new Error("popup-blocked");
      const watched = popup;
      poll = win.setInterval(() => {
        if (!watched.closed) return;
        stopWatching();
        closed(session);
      }, POLL_MS);
    },
    close: async () => {
      const open = popup;
      stopWatching();
      open?.close();
    },
    focusHost: async () => win.focus(),
  };
}

// The assistant window's side.
export function createWindowLink(win) {
  const events = tauriEvents(win);
  if (events) {
    return {
      listen: (onState) => events.listen(TO_WINDOW, (event) => onState(event.payload)),
      send: (payload) => events.emit(TO_HOST, payload),
    };
  }
  const bus = channel(win);
  return {
    listen: async (onState) => {
      bus.onmessage = (event) => {
        if (event.data?.to === TO_WINDOW) onState(event.data.payload);
      };
    },
    send: (payload) => bus.postMessage({ to: TO_HOST, payload }),
  };
}
