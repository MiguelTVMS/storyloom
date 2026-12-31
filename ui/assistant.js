import { createHostLink } from "./assistant-link.js";
import { createAssistantView } from "./assistant-view.js";
import { localizeError } from "./core-errors.js";
import { fill, stringsFor } from "./i18n.js";

const PLACE_KEY = "drph.assistant";
const MARGIN = 12;
const STEP = 16;

export function assistantChat(chats) {
  return (chats || []).find((chat) => chat.helper) || null;
}

export function listedChats(chats) {
  return (chats || []).filter((chat) => !chat.helper);
}

// The chat the Chats screen opens: the current or last one, unless that is the assistant.
export function startingChat(chats, current, last) {
  const listed = listedChats(chats);
  const helper = assistantChat(chats)?.id;
  if (current && current !== helper) return current;
  if (last && listed.some((chat) => chat.id === last)) return last;
  return listed[0]?.id || null;
}

export function clampPlace(place, size, view) {
  const maxLeft = Math.max(0, view.width - size.width);
  const maxTop = Math.max(0, view.height - size.height);
  return {
    left: Math.round(Math.min(Math.max(0, place.left), maxLeft)),
    top: Math.round(Math.min(Math.max(0, place.top), maxTop)),
  };
}

export function readPlace(storage) {
  try {
    const place = JSON.parse(storage.getItem(PLACE_KEY));
    return Number.isFinite(place?.left) && Number.isFinite(place?.top) ? place : null;
  } catch (_err) {
    return null;
  }
}

export function bindAssistantDrag(win, panel, handle, storage) {
  let place = readPlace(storage);
  let drag = null;
  const view = () => ({ width: win.innerWidth, height: win.innerHeight });
  const size = () => {
    const box = panel.getBoundingClientRect();
    return { width: box.width, height: box.height };
  };

  function apply(next) {
    place = clampPlace(next, size(), view());
    panel.style.left = `${place.left}px`;
    panel.style.top = `${place.top}px`;
  }

  function show() {
    const box = size();
    const room = view();
    apply(place || { left: room.width - box.width - MARGIN * 2, top: room.height - box.height - MARGIN * 2 });
  }

  const save = () => storage.setItem(PLACE_KEY, JSON.stringify(place));

  handle.addEventListener("pointerdown", (event) => {
    if (panel.dataset?.pinned !== undefined || event.button !== 0 || event.target?.closest?.("button, input")) return;
    event.preventDefault();
    const box = panel.getBoundingClientRect();
    drag = { x: event.clientX - box.left, y: event.clientY - box.top };
    handle.setPointerCapture?.(event.pointerId);
    panel.classList.add("dragging");
  });
  handle.addEventListener("pointermove", (event) => {
    if (drag) apply({ left: event.clientX - drag.x, top: event.clientY - drag.y });
  });
  const drop = () => {
    if (!drag) return;
    drag = null;
    panel.classList.remove("dragging");
    save();
  };
  handle.addEventListener("pointerup", drop);
  handle.addEventListener("pointercancel", drop);
  handle.addEventListener("lostpointercapture", drop);
  handle.addEventListener("keydown", (event) => {
    if (event.target !== handle) return;
    const moves = { ArrowLeft: [-STEP, 0], ArrowRight: [STEP, 0], ArrowUp: [0, -STEP], ArrowDown: [0, STEP] };
    const move = moves[event.key];
    if (!move) return;
    event.preventDefault();
    apply({ left: place.left + move[0], top: place.top + move[1] });
    save();
  });
  handle.setAttribute("tabindex", "0");
  win.addEventListener("resize", () => {
    if (!panel.hidden) show();
  });
  return { show };
}

// Owns the assistant chat. The floating panel and the assistant window are two views of it,
// and only one of them is open at a time.
export function createAssistant({ doc, win, backend, hooks, link = createHostLink(win, backend) }) {
  const rail = doc.getElementById("nav-assistant");
  const panel = doc.getElementById("assistant-panel");
  let mode = "closed";
  let session = 0;
  let windows = Promise.resolve();
  let chat = null;
  let draft = "";
  let draftVersion = 0;
  let busy = false;
  let waiting = 0;
  let blocked = false;
  let pending = null;
  let stream = "";
  let phase = "";
  let notice = "";

  const copy = () => stringsFor(hooks.locale());
  const view = createAssistantView(doc, panel, { act: (type, values) => act(type, values), media: hooks.media });
  const drag = bindAssistantDrag(win, panel, view.header, win.localStorage);

  function snapshot() {
    return {
      id: chat?.id || "",
      name: chat?.name || "",
      messages: pending || chat?.messages || [],
      stream,
      phase,
      busy,
      blocked,
      notice: [notice, waiting && fill(copy().generationQueued, { count: waiting })].filter(Boolean).join(" · "),
      draft,
      draftVersion,
      locale: hooks.locale(),
      theme: hooks.theme(),
      model: hooks.model?.() || "",
    };
  }

  function paint() {
    rail.classList.toggle("active", mode !== "closed");
    rail.setAttribute("aria-expanded", String(mode !== "closed"));
    view.header.title = copy().assistantMove;
    if (mode === "panel") view.render(snapshot());
    if (mode === "window") Promise.resolve(link.send({ session, state: snapshot() })).catch(() => {});
  }

  function setDraft(text) {
    draft = text;
    draftVersion += 1;
  }

  function report(err) {
    notice = localizeError(String(err?.message || err), hooks.locale());
    paint();
  }

  function queue(task) {
    windows = windows.then(task).catch(() => {});
    return windows;
  }

  function dropWindow() {
    if (mode !== "window") return;
    mode = "closed";
    queue(() => link.close());
  }

  function openPanel() {
    dropWindow();
    mode = "panel";
    draftVersion += 1;
    panel.hidden = false;
    drag.show();
    paint();
    view.scrollToEnd();
    view.focus();
  }

  function close() {
    const wasPanel = mode === "panel";
    dropWindow();
    mode = "closed";
    panel.hidden = true;
    paint();
    if (wasPanel) rail.focus();
  }

  function openWindow() {
    if (mode === "window") return windows;
    panel.hidden = true;
    mode = "window";
    session += 1;
    const mine = session;
    paint();
    return queue(async () => {
      if (mode !== "window" || session !== mine) return;
      try {
        await link.open(mine, chat?.name || copy().helperChat);
      } catch (err) {
        if (mode !== "window" || session !== mine) return;
        mode = "closed";
        notice = err?.message === "popup-blocked" ? copy().assistantWindowBlocked : localizeError(String(err?.message || err), hooks.locale());
        openPanel();
      }
    });
  }

  function windowClosed(which) {
    if (mode !== "window" || which !== session) return;
    mode = "closed";
    paint();
  }

  function enqueueReply(command, values) {
    if (!chat || blocked) return;
    const id = chat.id;
    waiting += 1;
    paint();
    return hooks.enqueue(() => {
      waiting -= 1;
      return reply(id, command, values);
    });
  }

  async function reply(id, command, values) {
    const messages = chat?.id === id ? chat.messages : [];
    busy = true;
    notice = "";
    if (values.text) {
      pending = [...messages, { role: "user", text: values.text, created_at: Date.now() }];
    } else {
      const index = messages.findIndex((message) => message.id === values.message_id);
      const keep = index >= 0 && messages[index].role === "assistant" ? index : index + 1;
      pending = index >= 0 ? messages.slice(0, keep) : messages;
    }
    stream = "";
    phase = "";
    hooks.busy(true);
    paint();
    const onChunk = (chunk) => {
      stream += chunk;
      paint();
    };
    const onStatus = (next) => {
      phase = next;
      paint();
    };
    let unlisten = [];
    let completed = false;
    try {
      await hooks.before();
      unlisten = await hooks.listen(onChunk, onStatus);
      const updated = await backend.invoke(command, {
        id,
        ...values,
        onChunk: backend.preview ? onChunk : undefined,
        onStatus: backend.preview ? onStatus : undefined,
      });
      completed = true;
      if (updated?.id === id) chat = updated;
      pending = null;
      stream = "";
      await hooks.after(id);
    } catch (err) {
      if (!completed && values.text) setDraft([values.text, draft].filter(Boolean).join("\n"));
      report(err);
    } finally {
      unlisten.forEach((stop) => stop());
      busy = false;
      pending = null;
      stream = "";
      phase = "";
      hooks.busy(false);
      paint();
    }
  }

  async function change(command, values) {
    if (!chat) return;
    notice = "";
    try {
      const updated = await backend.invoke(command, { id: chat.id, ...values });
      if (updated?.id === chat.id) chat = updated;
      paint();
      await hooks.changed();
    } catch (err) {
      report(err);
    }
  }

  const actions = {
    draft: ({ text }) => { draft = text; },
    send: ({ text }) => {
      if (!chat || blocked || !String(text || "").trim()) return;
      setDraft("");
      return enqueueReply("send_chat_stream", { text });
    },
    regenerate: ({ id }) => enqueueReply("regenerate_chat_stream", { message_id: id }),
    stop: () => hooks.stop().catch(report),
    edit: ({ id, text }) => change("edit_message", { message_id: id, text }),
    rollback: ({ id }) => change("rollback_chat", { message_id: id }),
    rename: ({ name }) => change("rename_chat", { name }),
    link: async ({ href }) => {
      if (mode === "window") await link.focusHost();
      return hooks.openLink(href);
    },
    popout: () => openWindow(),
    dock: async () => {
      openPanel();
      await link.focusHost();
    },
    close: () => close(),
    ready: () => paint(),
    confirm: async ({ request, text }) => {
      const asked = session;
      await link.focusHost();
      const yes = Boolean(await hooks.confirm(text));
      await link.send({ session: asked, answer: { request, yes } });
    },
    download: ({ on }) => hooks.download(on),
  };

  function act(type, values = {}) {
    if (!Object.hasOwn(actions, type)) return undefined;
    return actions[type](values);
  }

  rail.addEventListener("click", () => (mode === "panel" ? close() : openPanel()));
  const ready = Promise.resolve(link.listen((message) => {
    if (mode === "window" && message?.session === session) act(message.type, message.values || {});
  }, windowClosed)).catch(report);
  // A reload of the main window leaves no assistant window behind.
  queue(() => link.close());
  paint();

  return {
    ready,
    view,
    mode: () => mode,
    openPanel,
    openWindow,
    close,
    update(chats) {
      chat = assistantChat(chats);
      rail.disabled = !chat;
      if (!chat && mode !== "closed") close();
      paint();
    },
    block(value) {
      blocked = Boolean(value);
      paint();
    },
    paint,
  };
}
