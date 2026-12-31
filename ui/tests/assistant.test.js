import { createGenerationQueue } from "../generation-queue.js";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { assistantChat, bindAssistantDrag, clampPlace, createAssistant, listedChats, readPlace, startingChat } from "../assistant.js";
import { assistantPage, createHostLink, createWindowLink, TO_HOST, TO_WINDOW, WINDOW_CLOSED } from "../assistant-link.js";
import { ASSISTANT_HELP, createAssistantView } from "../assistant-view.js";
import { bootAssistantWindow, startAssistantWindow } from "../assistant-window.js";
import { createPreviewBackend } from "../backend.js";
import { filterChats } from "../chat-view.js";
import { STRINGS } from "../i18n.js";

const en = STRINGS["en-US"];
const pt = STRINGS["pt-BR"];
const flush = () => new Promise((resolve) => setImmediate(resolve));
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function matchSimple(node, simple) {
  const parts = simple.match(/:not\([^)]+\)|\[[^\]]+\]|[.#]?[\w-]+|:disabled/g);
  return parts.every((part) => {
    if (part.startsWith(":not(")) return !matchSimple(node, part.slice(5, -1));
    if (part === ":disabled") return Boolean(node.disabled);
    if (part.startsWith("#")) return node.id === part.slice(1);
    if (part.startsWith(".")) return node.classList.contains(part.slice(1));
    if (part.startsWith("[")) {
      const [, name, op, value] = /^\[([\w-]+)(?:(\^?=)"?([^"\]]*)"?)?\]$/.exec(part);
      const actual = name === "id" ? node.id : node.getAttribute(name);
      if (actual === null || actual === undefined || (name === "id" && !actual)) return false;
      if (!op) return true;
      return op === "^=" ? actual.startsWith(value) : actual === value;
    }
    return node.tagName === part.toUpperCase();
  });
}

function matches(node, selector) {
  return selector.split(",").some((one) => {
    const chain = one.trim().split(/\s+/);
    if (!matchSimple(node, chain.pop())) return false;
    let current = node.parentElement;
    while (chain.length) {
      while (current && !matchSimple(current, chain[chain.length - 1])) current = current.parentElement;
      if (!current) return false;
      chain.pop();
      current = current.parentElement;
    }
    return true;
  });
}

function fakeDom() {
  const doc = {};
  function listen(target) {
    const events = new Map();
    target.addEventListener = (type, fn) => events.set(type, [...(events.get(type) || []), fn]);
    target.fire = async (type, event = {}) => {
      const full = {
        target, defaultPrevented: false, stopped: false,
        preventDefault() { this.defaultPrevented = true; },
        stopPropagation() { this.stopped = true; },
        ...event,
      };
      for (const fn of events.get(type) || []) await fn(full);
      return full;
    };
  }
  function el(tag, props = {}, children = []) {
    const classes = new Set();
    const attrs = {};
    const node = {
      tagName: tag.toUpperCase(), id: "", hidden: false, dataset: {}, style: {}, children: [], parentElement: null, text: "", title: "",
      get className() { return [...classes].join(" "); },
      set className(value) { classes.clear(); String(value).split(/\s+/).filter(Boolean).forEach((name) => classes.add(name)); },
      classList: { add: (name) => classes.add(name), remove: (name) => classes.delete(name), contains: (name) => classes.has(name), toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)) },
      get textContent() { return this.text + this.children.map((child) => child.textContent).join(""); },
      set textContent(value) { this.text = value; this.replaceChildren(); },
      set innerHTML(value) {
        this.replaceChildren();
        if (value.includes("<svg")) this.append(el("svg", { className: "icon", outerHTML: value }));
      },
      get isConnected() { return this === doc.body || Boolean(this.parentElement?.isConnected); },
      get options() { return this.children; },
      get childNodes() { return this.children; },
      showModal() { this.open = true; },
      close() { this.open = false; },
      setAttribute(name, value) { attrs[name] = String(value); },
      getAttribute(name) { return attrs[name] ?? null; },
      removeAttribute(name) { delete attrs[name]; },
      append(...nodes) { nodes.forEach((child) => { child.remove(); child.parentElement = this; this.children.push(child); }); },
      remove() {
        if (!this.parentElement) return;
        if (this.contains(doc.activeElement)) doc.activeElement = doc.body;
        this.parentElement.children = this.parentElement.children.filter((child) => child !== this);
        this.parentElement = null;
      },
      replaceChildren(...nodes) { [...this.children].forEach((child) => child.remove()); this.append(...nodes); },
      contains(other) { for (let at = other; at; at = at.parentElement) if (at === this) return true; return false; },
      matches(selector) { return matches(this, selector); },
      closest(selector) { for (let at = this; at; at = at.parentElement) if (at.matches(selector)) return at; return null; },
      querySelectorAll(selector) {
        const found = [];
        const walk = (at) => at.children.forEach((child) => { if (child.matches(selector)) found.push(child); walk(child); });
        walk(this);
        return found;
      },
      querySelector(selector) { return this.querySelectorAll(selector)[0] || null; },
      focus() { doc.activeElement = this; },
      select() { this.selected = true; },
      click() { this.clicks = (this.clicks || 0) + 1; this.onclick?.(); return this.fire("click"); },
      dispatchEvent(event) { this.dispatched = [...(this.dispatched || []), event.type]; },
      getBoundingClientRect() { return { left: parseFloat(this.style.left) || 0, top: parseFloat(this.style.top) || 0, bottom: 200, width: 400, height: 500 }; },
      setPointerCapture() {},
      scrollIntoView() {},
    };
    listen(node);
    for (const [key, value] of Object.entries(props)) {
      if (key === "data") Object.assign(node.dataset, value);
      else if (key === "attrs") Object.entries(value).forEach(([name, val]) => node.setAttribute(name, val));
      else node[key] = value;
    }
    node.append(...children);
    return node;
  }
  doc.body = el("body");
  doc.activeElement = doc.body;
  doc.createElement = (tag) => el(tag);
  doc.querySelectorAll = (selector) => doc.body.querySelectorAll(selector);
  doc.getElementById = (id) => {
    let hit = null;
    const walk = (at) => at.children.forEach((child) => { if (!hit && child.id === id) hit = child; walk(child); });
    walk(doc.body);
    return hit;
  };
  doc.querySelector = (selector) => doc.body.querySelector(selector);
  doc.createTextNode = (text) => el("#text", { text });
  doc.timers = [];
  doc.defaultView = { setTimeout: (fn, ms) => doc.timers.push({ fn, ms }), clearTimeout: (n) => { if (doc.timers[n - 1]) doc.timers[n - 1].fn = null; }, location: { search: "", hash: "" }, navigator: { clipboard: { writeText: async (text) => { doc.copied = text; } } } };
  listen(doc);
  listen(doc.defaultView);
  return { doc, el };
}


function storage() {
  const values = new Map();
  return { getItem: (key) => values.get(key) ?? null, setItem: (key, value) => values.set(key, value) };
}

function screen() {
  const { doc, el } = fakeDom();
  globalThis.document = doc;
  doc.documentElement = el("html");
  const win = doc.defaultView;
  Object.assign(win, { innerWidth: 1200, innerHeight: 800, localStorage: storage(), location: { search: "?session=1" } });
  const $ = (id) => doc.getElementById(id);
  return { doc, el, win, $ };
}

function pair() {
  const sent = [];
  const link = {
    opened: [], closed: 0, focused: 0, sent,
    listen: async (onAction, onClosed) => { link.action = onAction; link.gone = onClosed; },
    send: (payload) => { sent.push(payload); },
    open: async (session, title) => {
      if (link.fail) throw link.fail;
      link.opened.push([session, title]);
    },
    close: async () => { link.closed += 1; },
    focusHost: async () => { link.focused += 1; },
  };
  return link;
}

async function host(options = {}) {
  const ui = screen();
  const rail = ui.el("button", { id: "nav-assistant" });
  const panel = ui.el("div", { id: "assistant-panel", hidden: true });
  ui.doc.body.append(rail, panel);
  const backend = options.backend || createPreviewBackend({ delayMs: 0 });
  const calls = [];
  const link = pair();
  let assistant;
  const refresh = async () => assistant.update(await backend.invoke("list_chats"));
  const hooks = {
    locale: () => "en-US",
    theme: () => "ocean",
    media: () => null,
    enqueue: createGenerationQueue(() => {}),
    busy: (value) => calls.push(`busy:${value}`),
    before: async () => { calls.push("before"); },
    listen: async () => [() => calls.push("unlisten")],
    after: async (id) => { calls.push(`after:${id}`); await refresh(); },
    changed: refresh,
    stop: async () => { calls.push("stop"); },
    openLink: (href) => calls.push(href),
    confirm: async () => true,
    download: (on) => calls.push(`download:${on}`),
    ...options.hooks,
  };
  assistant = createAssistant({ doc: ui.doc, win: ui.win, backend, hooks, link });
  await assistant.ready;
  await refresh();
  const fromWindow = (type, values, session = link.opened.at(-1)[0]) => link.action({ session, type, values });
  return { ...ui, rail, panel, backend, calls, link, assistant, fromWindow, hooks };
}

describe("setup assistant", () => {
  test("stays out of the chat list", () => {
    const helper = { id: "h", name: "Setup", helper: true, messages: [] };
    const one = { id: "a", name: "A", messages: [] };
    const two = { id: "b", name: "B", messages: [] };
    const chats = [helper, one, two];
    assert.deepEqual(filterChats(chats, []), [one, two]);
    assert.deepEqual(listedChats(chats), [one, two]);
    assert.deepEqual(listedChats(null), []);
    assert.equal(assistantChat(chats), helper);
    assert.equal(assistantChat(undefined), null);
    assert.equal(startingChat(chats, "b", "a"), "b");
    assert.equal(startingChat(chats, null, "b"), "b");
    assert.equal(startingChat(chats, null, "h"), "a");
    assert.equal(startingChat(chats, "h", "h"), "a");
    assert.equal(startingChat([helper], null, "h"), null);
    assert.match(read("index.html"), /id="nav-assistant" class="nav-link"/);
    assert.match(read("assistant.html"), /id="assistant-window"/);
    assert.match(read("app.js"), /if \(chat\.helper\) \{\n\s+assistant\.openPanel\(\);/);
  });

  test("drags the panel inside the window and remembers where it was", async () => {
    assert.deepEqual(clampPlace({ left: -5, top: 900 }, { width: 400, height: 500 }, { width: 1000, height: 800 }), { left: 0, top: 300 });
    assert.deepEqual(clampPlace({ left: 50, top: 50 }, { width: 400, height: 500 }, { width: 300, height: 300 }), { left: 0, top: 0 });
    const store = storage();
    assert.equal(readPlace(store), null);
    store.setItem("drph.assistant", "{");
    assert.equal(readPlace(store), null);

    const ui = screen();
    const panel = ui.el("div");
    const handle = ui.el("header");
    const button = ui.el("button");
    handle.append(button);
    panel.append(handle);
    ui.doc.body.append(panel);
    const drag = bindAssistantDrag(ui.win, panel, handle, store);
    drag.show();
    assert.equal(panel.style.left, "776px");
    assert.equal(panel.style.top, "276px");
    await handle.fire("pointerdown", { target: button, button: 0, clientX: 800, clientY: 300 });
    await handle.fire("pointermove", { clientX: 0, clientY: 0 });
    await handle.fire("pointerup");
    assert.equal(panel.style.left, "776px");
    await handle.fire("pointerdown", { button: 0, clientX: 800, clientY: 300 });
    assert.ok(panel.classList.contains("dragging"));
    await handle.fire("pointermove", { clientX: 500, clientY: 200 });
    await handle.fire("pointerup");
    assert.equal(panel.style.left, "476px");
    assert.deepEqual(readPlace(store), { left: 476, top: 176 });
    await handle.fire("keydown", { key: "ArrowLeft" });
    await handle.fire("keydown", { key: "a" });
    await handle.fire("keydown", { target: button, key: "ArrowLeft" });
    assert.equal(readPlace(store).left, 460);
    ui.win.innerWidth = 700;
    await ui.win.fire("resize");
    assert.equal(panel.style.left, "300px");
    panel.hidden = true;
    await ui.win.fire("resize");
    assert.equal(panel.style.left, "300px");
  });

  test("opens the panel from the rail and talks to the assistant", async () => {
    const h = await host();
    assert.equal(h.assistant.mode(), "closed");
    await h.rail.fire("click");
    assert.equal(h.assistant.mode(), "panel");
    assert.equal(h.panel.hidden, false);
    assert.equal(h.rail.getAttribute("aria-expanded"), "true");
    assert.equal(h.$("assistant-title").textContent, "Assistant");
    assert.equal(h.$("assistant-empty").textContent, en.helperHidden);
    const input = h.$("assistant-input");
    assert.equal(h.doc.activeElement, input);

    await h.$("assistant-send").fire("click");
    input.value = "Help me";
    await input.fire("input");
    await input.fire("keydown", { key: "Enter", shiftKey: true });
    assert.equal(input.value, "Help me");
    await input.fire("keydown", { key: "Enter" });
    await flush();
    assert.equal(input.value, "");
    assert.ok(h.calls.includes("after:helper-chat"));
    assert.ok(h.calls.includes("unlisten"));
    const blocks = () => h.$("assistant-messages").querySelectorAll(".message-block");
    assert.ok(blocks().length >= 2);
    const first = blocks()[0].dataset.messageId;
    assert.equal(blocks()[0].dataset.assistantChat, "helper-chat");

    await h.$(`assistant-edit-${first}`).fire("click");
    h.$("assistant-edit-text").value = "Changed";
    await h.$("assistant-save-edit").fire("click");
    await flush();
    assert.match(blocks()[0].textContent, /Changed/);
    await h.$(`assistant-edit-${first}`).fire("click");
    await h.$("assistant-cancel-edit").fire("click");
    assert.equal(h.$("assistant-edit-text"), null);
    await h.$(`assistant-edit-${first}`).fire("click");
    await h.panel.fire("keydown", { key: "Escape" });
    assert.equal(h.$("assistant-edit-text"), null);
    assert.equal(h.assistant.mode(), "panel");

    await h.$(`assistant-regenerate-${first}`).fire("click");
    await flush();
    const last = blocks().at(-1).dataset.messageId;
    await h.$(`assistant-regenerate-${last}`).fire("click");
    await flush();
    await h.$(`assistant-rollback-${first}`).fire("click");
    await flush();
    assert.equal(blocks().length, 1);

    await h.$("assistant-rename").fire("click");
    const name = h.$("assistant-name");
    assert.equal(name.hidden, false);
    name.value = "Guide";
    await name.fire("keydown", { key: "Enter" });
    await flush();
    assert.equal(h.$("assistant-title").textContent, "Guide");
    await h.$("assistant-rename").fire("click");
    await h.$("assistant-rename").fire("click");
    await h.$("assistant-rename").fire("click");
    await name.fire("keydown", { key: "x" });
    await name.fire("keydown", { key: "Escape" });
    assert.equal(name.hidden, true);

    await h.$("assistant-help").fire("click");
    assert.equal(h.calls.at(-1), ASSISTANT_HELP);
    await h.panel.fire("keydown", { key: "x" });
    await h.panel.fire("keydown", { key: "Escape" });
    assert.equal(h.assistant.mode(), "closed");
    assert.equal(h.doc.activeElement, h.rail);
    await h.rail.fire("click");
    await h.rail.fire("click");
    assert.equal(h.panel.hidden, true);
    await h.rail.fire("click");
    await h.$("assistant-close").fire("click");
    assert.equal(h.assistant.mode(), "closed");
  });

  test("keeps the panel and the window from being open together", async () => {
    const h = await host();
    h.assistant.openPanel();
    h.$("assistant-input").value = "draft";
    await h.$("assistant-input").fire("input");
    await h.$("assistant-popout").fire("click");
    await h.assistant.openWindow();
    assert.equal(h.assistant.mode(), "window");
    assert.equal(h.panel.hidden, true);
    assert.deepEqual(h.link.opened, [[1, "Setup"]]);
    h.fromWindow("ready");
    assert.equal(h.link.sent.at(-1).state.draft, "draft");
    assert.equal(h.link.sent.at(-1).state.theme, "ocean");
    h.fromWindow("draft", { text: "from window" });
    h.fromWindow("unknown");
    h.fromWindow("close", {}, 99);

    h.fromWindow("link", { href: "storyloom://settings" });
    await flush();
    assert.equal(h.link.focused, 1);
    assert.equal(h.calls.at(-1), "storyloom://settings");
    h.fromWindow("confirm", { request: 4, text: "Download?" });
    await flush();
    assert.deepEqual(h.link.sent.at(-1), { session: 1, answer: { request: 4, yes: true } });
    h.fromWindow("download", { on: true });
    assert.equal(h.calls.at(-1), "download:true");

    const before = h.link.closed;
    await h.rail.fire("click");
    await flush();
    assert.equal(h.assistant.mode(), "panel");
    assert.equal(h.link.closed, before + 1);
    assert.equal(h.$("assistant-input").value, "from window");
    h.link.gone(1);
    assert.equal(h.assistant.mode(), "panel");

    await h.assistant.openWindow();
    h.fromWindow("dock");
    await flush();
    assert.equal(h.assistant.mode(), "panel");
    await h.assistant.openWindow();
    h.link.gone(2);
    assert.equal(h.assistant.mode(), "window");
    h.link.gone(3);
    assert.equal(h.assistant.mode(), "closed");
    assert.equal(h.panel.hidden, true);
    assert.equal(h.rail.getAttribute("aria-expanded"), "false");

    await h.assistant.openWindow();
    h.fromWindow("close");
    assert.equal(h.assistant.mode(), "closed");

    const opening = h.assistant.openWindow();
    h.assistant.close();
    await opening;
    assert.equal(h.link.opened.length, 4);
  });

  test("returns to the panel when the window cannot open", async () => {
    const h = await host();
    h.link.fail = new Error("popup-blocked");
    await h.assistant.openWindow();
    assert.equal(h.assistant.mode(), "panel");
    assert.equal(h.$("assistant-notice").textContent, en.assistantWindowBlocked);
    h.link.fail = new Error("no window");
    await h.assistant.openWindow();
    assert.equal(h.$("assistant-notice").textContent, "no window");
    h.link.open = async () => {
      h.assistant.close();
      throw new Error("late");
    };
    await h.assistant.openWindow();
    assert.equal(h.assistant.mode(), "closed");
  });

  test("shares the reply state and reports failures", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const invoke = backend.invoke.bind(backend);
    let release;
    let fail = null;
    backend.invoke = async (cmd, args) => {
      if (cmd === fail) throw new Error("fixture failure");
      if (cmd === "send_chat_stream") {
        args.onStatus("thinking");
        args.onChunk("Hello");
        await new Promise((resolve) => { release = resolve; });
      }
      return invoke(cmd, args);
    };
    const h = await host({ backend, hooks: { stop: async () => { throw new Error("stop failed"); } } });
    h.assistant.openPanel();
    const input = h.$("assistant-input");
    input.value = "Hi";
    await h.$("assistant-send").fire("click");
    await flush();
    assert.equal(h.$("assistant-stop").hidden, false);
    assert.equal(h.$("assistant-send").hidden, false);
    assert.equal(h.$("assistant-activity-label").textContent, en.thinking);
    assert.equal(h.$("assistant-stream").textContent, "Hello");
    await h.$("assistant-stop").fire("click");
    await flush();
    assert.equal(h.$("assistant-notice").textContent, "stop failed");
    await h.assistant.openWindow();
    assert.equal(h.link.sent.at(-1).state.stream, "Hello");
    const first = release;
    h.fromWindow("send", { text: "again" });
    assert.match(h.link.sent.at(-1).state.notice, /1 generation request queued/);
    assert.equal(release, first);
    first();
    await flush();
    assert.notEqual(release, first);
    assert.equal(h.link.sent.at(-1).state.busy, true);
    release();
    await flush();
    assert.equal(h.link.sent.at(-1).state.busy, false);

    fail = "send_chat_stream";
    h.fromWindow("send", { text: "Keep me" });
    await flush();
    assert.equal(h.link.sent.at(-1).state.draft, "Keep me");
    assert.equal(h.link.sent.at(-1).state.notice, "fixture failure");
    fail = "edit_message";
    h.fromWindow("edit", { id: "x", text: "y" });
    await flush();
    assert.equal(h.link.sent.at(-1).state.notice, "fixture failure");

    h.assistant.block(true);
    assert.equal(h.link.sent.at(-1).state.blocked, true);
    h.assistant.block(false);
    h.assistant.update([]);
    assert.equal(h.assistant.mode(), "closed");
    assert.equal(h.rail.disabled, true);
  });

  test("names an unnamed assistant window", async () => {
    const h = await host();
    await h.assistant.openWindow();
    h.assistant.update([{ id: "helper-chat", helper: true, name: "", messages: [] }]);
    h.fromWindow("regenerate", { id: "missing" });
    await flush();
    h.assistant.close();
    await h.assistant.openWindow();
    assert.equal(h.link.opened.at(-1)[1], en.helperChat);
  });

  test("draws links and media in assistant messages", async () => {
    const ui = screen();
    const root = ui.el("div");
    ui.doc.body.append(root);
    const acts = [];
    const view = createAssistantView(ui.doc, root, {
      act: (type, values) => acts.push([type, values]),
      media: (item) => (item.kind === "image" ? ui.el("img") : null),
    });
    await ui.$("assistant-rename").fire("click");
    await ui.$("assistant-send").fire("click");
    view.render({
      id: "h", name: "", locale: "pt-BR", draft: "", draftVersion: 0, stream: "", phase: "",
      messages: [
        { id: "1", role: "assistant", text: "See [Models](storyloom://models)", image_path: "a.png", audio_path: "b.wav" },
        { id: "2", role: "system", text: "note" },
        { id: "3", role: "assistant", text: "hidden", hidden: true },
      ],
    });
    assert.equal(ui.$("assistant-title").textContent, pt.assistantNav);
    assert.equal(ui.$("assistant-popout").getAttribute("aria-label"), pt.assistantPopout);
    assert.equal(root.querySelectorAll("img").length, 1);
    assert.equal(ui.$("assistant-regenerate-2"), null);
    const messages = ui.$("assistant-messages");
    await messages.fire("click");
    const event = await messages.fire("click", { target: root.querySelector("a") });
    assert.ok(event.defaultPrevented);
    assert.deepEqual(acts, [["link", { href: "storyloom://models" }]]);
  });

  test("connects the windows through Tauri", async () => {
    const listeners = {};
    const emitted = [];
    const invoked = [];
    const win = { __TAURI__: { core: {}, event: {
      listen: async (name, fn) => { listeners[name] = fn; },
      emit: async (name, payload) => { emitted.push([name, payload]); },
    } } };
    const backend = { preview: false, invoke: async (cmd, args) => { invoked.push([cmd, args]); } };
    const hostLink = createHostLink(win, backend);
    const got = [];
    await hostLink.listen((value) => got.push(value), (value) => got.push(value));
    listeners[TO_HOST]({ payload: "a" });
    listeners[WINDOW_CLOSED]({ payload: 3 });
    await hostLink.send("s");
    await hostLink.open(3, "Setup");
    await hostLink.close();
    await hostLink.focusHost();
    const windowLink = createWindowLink(win);
    await windowLink.listen((value) => got.push(value));
    listeners[TO_WINDOW]({ payload: "b" });
    await windowLink.send("c");
    assert.deepEqual(got, ["a", 3, "b"]);
    assert.deepEqual(emitted, [[TO_WINDOW, "s"], [TO_HOST, "c"]]);
    assert.deepEqual(invoked, [
      ["open_assistant_window", { session: 3, title: "Setup" }],
      ["close_assistant_window", undefined],
      ["focus_main_window", undefined],
    ]);
  });

  test("connects the windows in the browser preview", async () => {
    const channels = [];
    class Channel {
      constructor() { channels.push(this); }
      postMessage(data) { channels.filter((other) => other !== this).forEach((other) => other.onmessage?.({ data })); }
    }
    const ui = screen();
    let tick = null;
    const popup = { closed: false, close() { this.closed = true; } };
    let focused = 0;
    Object.assign(ui.win, {
      BroadcastChannel: Channel,
      open: (url) => { ui.url = url; return popup; },
      setInterval: (fn) => { tick = fn; return 1; },
      clearInterval: () => { tick = null; },
      focus: () => { focused += 1; },
    });
    const hostLink = createHostLink(ui.win, { preview: true });
    hostLink.send("early");
    const got = [];
    await hostLink.listen((value) => got.push(value), (value) => got.push(`closed:${value}`));
    const windowLink = createWindowLink(ui.win);
    await windowLink.listen((value) => got.push(value));
    hostLink.send("state");
    windowLink.send("action");
    channels.push(new Channel());
    channels.at(-1).postMessage({});
    await hostLink.open(7);
    assert.equal(ui.url, assistantPage(7));
    tick();
    popup.closed = true;
    tick();
    assert.deepEqual(got, ["state", "action", "closed:7"]);
    popup.closed = false;
    await hostLink.open(8);
    await ui.win.fire("pagehide");
    assert.equal(popup.closed, true);
    await hostLink.close();
    await hostLink.focusHost();
    assert.equal(focused, 1);
    ui.win.open = () => null;
    await assert.rejects(hostLink.open(9), /popup-blocked/);
  });

  test("shows the same chat in the assistant window", async () => {
    const ui = screen();
    const root = ui.el("div", { id: "assistant-window" });
    ui.doc.body.append(root);
    const sent = [];
    let deliver;
    const link = { listen: async (fn) => { deliver = fn; }, send: async (message) => { sent.push(message); } };
    const backend = { preview: true, invoke: async (cmd) => (cmd === "speech_plan" ? { needs_download: true, model_name: "Speech", size_bytes: 1024 } : {}) };
    await startAssistantWindow(ui.doc, ui.win, { backend, link });
    assert.deepEqual(sent[0], { session: 1, type: "ready", values: {} });
    const state = {
      id: "h", name: "Setup", locale: "pt-BR", theme: "ocean", draft: "oi", draftVersion: 1, stream: "", phase: "",
      messages: [{ id: "1", role: "assistant", text: "Olá", image_path: "a.png", audio_path: "b.wav" }],
    };
    deliver({ session: 2, state });
    assert.equal(ui.$("assistant-title").textContent, "");
    deliver({ session: 1, state });
    assert.equal(ui.doc.title, "Setup");
    assert.equal(ui.doc.documentElement.dataset.theme, "ocean");
    assert.equal(ui.doc.documentElement.lang, "pt-BR");
    assert.equal(ui.$("assistant-input").value, "oi");
    assert.equal(root.querySelector("img").alt, pt.imagePreview);
    assert.equal(root.querySelector("audio").controls, true);
    await root.fire("keydown", { key: "Escape" });
    await ui.$("assistant-dock").fire("click");
    assert.equal(sent.at(-1).type, "dock");

    ui.$("assistant-speech").fire("click");
    await flush();
    const ask = sent.at(-1);
    assert.equal(ask.type, "confirm");
    deliver({ session: 1, answer: { request: ask.values.request, yes: true } });
    await flush();
    assert.deepEqual(sent.filter((item) => item.type === "download").map((item) => item.values.on), [true, false]);
    assert.equal(ui.$("assistant-notice").textContent, pt.speechNoMicrophone);
    deliver({ session: 1, answer: { request: 50, yes: false } });

    ui.win.__TAURI__ = { core: { convertFileSrc: (path) => `asset://${path}` } };
    deliver({ session: 1, state: { ...state, name: "", messages: [{ id: "2", role: "assistant", text: "", image_path: "c.png" }] } });
    assert.equal(root.querySelector("img").src, "asset://c.png");
    assert.equal(ui.doc.title, pt.helperChat);
  });

  test("starts the assistant window only on its page", async () => {
    assert.equal(bootAssistantWindow({}), null);
    const ui = screen();
    ui.doc.body.append(ui.el("div", { id: "assistant-window" }));
    const emitted = [];
    ui.win.document = ui.doc;
    ui.win.__TAURI__ = { core: { invoke: async () => ({}) }, event: { listen: async () => {}, emit: async (name) => { emitted.push(name); } } };
    await bootAssistantWindow(ui.win);
    assert.deepEqual(emitted, [TO_HOST]);
  });
});
