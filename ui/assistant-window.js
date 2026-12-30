import { createBackend } from "./backend.js";
import { bindContextMenus } from "./context-menu.js";
import { createWindowLink } from "./assistant-link.js";
import { createAssistantView } from "./assistant-view.js";
import { localizeError } from "./core-errors.js";
import { stringsFor } from "./i18n.js";
import { formatSize } from "./model-view.js";
import { createSpeech, startRecording } from "./speech.js";
import { applyReading } from "./appearance.js";
import { savedSpacing, applyTheme } from "./theme.js";

// The assistant in its own window. The main window keeps the chat and runs every action.
export async function startAssistantWindow(doc, win, { backend = createBackend(win), link = createWindowLink(win) } = {}) {
  doc.documentElement.dataset.spacing = savedSpacing(win.localStorage?.getItem("drph.spacing"));
  const read = () => applyReading(doc.documentElement, win.localStorage?.getItem("drph.size"), win.localStorage?.getItem("drph.timestamps"));
  read();
  win.addEventListener?.("storage", (event) => {
    if (event.key === "drph.size" || event.key === "drph.timestamps") read();
    if (event.key === "drph.spacing") doc.documentElement.dataset.spacing = savedSpacing(event.newValue);
  });
  const session = Number(new URLSearchParams(win.location.search).get("session"));
  const root = doc.getElementById("assistant-window");
  const answers = new Map();
  let locale = "en-US";
  let requests = 0;
  let spoken = "";
  let last = null;
  const copy = () => stringsFor(locale);
  const act = (type, values = {}) => link.send({ session, type, values });
  const source = (path) => (win.__TAURI__?.core?.convertFileSrc ? win.__TAURI__.core.convertFileSrc(path) : path);
  const view = createAssistantView(doc, root, {
    detached: true,
    act,
    media: (item) => {
      const node = doc.createElement(item.kind === "image" ? "img" : item.kind);
      node.className = "chat-image";
      node.src = source(item.path);
      if (item.kind === "image") node.alt = copy().imagePreview;
      else node.controls = true;
      return node;
    },
  });
  const paint = () => {
    if (last) view.render(spoken ? { ...last, notice: spoken } : last);
  };
  const speech = createSpeech({
    backend,
    copy,
    status: (text) => {
      spoken = text ? localizeError(String(text), locale) : "";
      paint();
    },
    confirm: (text) => new Promise((resolve) => {
      requests += 1;
      answers.set(requests, resolve);
      act("confirm", { request: requests, text });
    }),
    record: (onLimit) => startRecording(win, onLimit),
    formatSize: (bytes) => formatSize(bytes, locale),
    onDownload: (on) => act("download", { on }),
    announceDownload: () => {},
  });
  speech.bind(view.speech, view.input, view.typed);
  bindContextMenus(doc, { copy, onError: () => {} });

  await link.listen((message) => {
    if (message?.session !== session) return;
    if (message.answer) {
      answers.get(message.answer.request)?.(message.answer.yes);
      answers.delete(message.answer.request);
      return;
    }
    const first = !last;
    last = message.state;
    if (last.locale !== locale) {
      locale = last.locale;
      speech.translate();
    }
    doc.documentElement.lang = locale;
    applyTheme(doc.documentElement, last.theme, false);
    doc.title = last.name || copy().helperChat;
    paint();
    if (first) view.focus();
  });
  await act("ready");
  return view;
}

export function bootAssistantWindow(env) {
  if (!env.document?.getElementById?.("assistant-window")) return null;
  return startAssistantWindow(env.document, env);
}

bootAssistantWindow(globalThis);
