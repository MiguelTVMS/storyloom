import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { bindContextMenus, contextTargets, controlAction, findContextTarget, isContextKey, liveHost, menuPosition, nextIndex } from "../context-menu.js";
import { setIconButton } from "../icons.js";
import { STRINGS } from "../i18n.js";
import { createNotifications } from "../notifications.js";

const en = STRINGS["en-US"];
const pt = STRINGS["pt-BR"];
const flush = () => new Promise((resolve) => setImmediate(resolve));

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
      classList: { add: (name) => classes.add(name), contains: (name) => classes.has(name) },
      get textContent() { return this.text + this.children.map((child) => child.textContent).join(""); },
      set textContent(value) { this.text = value; this.replaceChildren(); },
      set innerHTML(value) {
        this.replaceChildren();
        if (value.includes("<svg")) this.append(el("svg", { className: "icon", outerHTML: value }));
      },
      get isConnected() { return this === doc.body || Boolean(this.parentElement?.isConnected); },
      get options() { return this.children; },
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
      getBoundingClientRect() { return { left: 20, top: 30, bottom: 200, width: 200, height: 120 }; },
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
  doc.getElementById = (id) => doc.body.querySelector(`#${id}`);
  doc.defaultView = { innerWidth: 1000, innerHeight: 800, Event: class { constructor(type) { this.type = type; } }, setTimeout: (fn) => fn() };
  listen(doc);
  listen(doc.defaultView);
  return { doc, el };
}

function app(copy = en) {
  const { doc, el } = fakeDom();
  const calls = [];
  const button = (id, label, props = {}) => {
    const node = el("button", { id, ...props });
    setIconButton(node, "open", label);
    node.addEventListener("click", () => calls.push(id));
    return node;
  };
  const settings = el("div", { id: "chat-settings", hidden: true }, [
    el("input", { id: "chat-name" }), button("rename-chat", copy.rename),
  ]);
  const toggle = button("toggle-chat-settings", copy.chatSettings, { onclick() { settings.hidden = false; } });
  doc.body.append(
    settings, toggle, button("delete-chat", copy.deleteChat),
    el("input", { id: "profile-id", type: "hidden", value: "p1" }), button("copy-profile", copy.copy), button("delete-profile", copy.deleteProfile),
    el("input", { id: "bank-id", type: "hidden", value: "b1" }), button("rename-bank", copy.rename), button("copy-bank", copy.copyBank), button("delete-bank", copy.deleteBank),
    el("div", { id: "download-controls" }, [button("download-model", copy.download), button("pause-download", copy.pause, { hidden: true })]),
  );
  let chat = "c1";
  const hooks = {
    copy: () => copy,
    onError: (message) => calls.push(`error:${message}`),
    currentChat: () => chat,
    openChat: async (id) => { chat = id; calls.push(`chat:${id}`); },
    openProfile: (id) => { doc.getElementById("profile-id").value = id; calls.push(`profile:${id}`); },
    openBank: async (id) => { doc.getElementById("bank-id").value = id; calls.push(`bank:${id}`); },
    deleteGallery: async (id) => { calls.push(`gallery:${id}`); },
    useAsProfilePhoto: async (profileId, id) => { calls.push(`avatar:${profileId}:${id}`); },
    holdNotice: (id) => calls.push(`hold:${id}`),
    releaseNotice: (id) => calls.push(`release:${id}`),
  };
  const api = bindContextMenus(doc, hooks);
  const menu = () => doc.getElementById("context-menu");
  const labels = () => (menu() ? menu().children.map((item) => item.children[1].textContent) : []);
  const rightClick = async (target, at = { clientX: 50, clientY: 60 }) => doc.fire("contextmenu", { target, ...at });
  const key = (name, extra = {}) => doc.fire("keydown", { target: doc.activeElement, key: name, ...extra });
  const pick = async (host, label) => {
    await rightClick(host);
    const item = menu().children.find((child) => child.children[1].textContent === label);
    assert.ok(item, `${label} in ${labels()}`);
    await item.fire("click");
  };
  const add = (node) => { doc.body.append(node); return node; };
  return { doc, el, calls, button, hooks, api, menu, labels, rightClick, key, pick, add };
}

describe("context menus", () => {
  test("places and walks the menu", () => {
    assert.equal(isContextKey({ key: "ContextMenu" }), true);
    assert.equal(isContextKey({ key: "F10", shiftKey: true }), true);
    assert.equal(isContextKey({ key: "F10" }), false);
    assert.deepEqual(menuPosition(990, 790, 200, 100, 1000, 800), { left: 792, top: 692 });
    assert.deepEqual(menuPosition(0, 0, 200, 100, 1000, 800), { left: 8, top: 8 });
    const items = [{}, { disabled: true }, {}];
    assert.equal(nextIndex(items, 0, "ArrowDown"), 2);
    assert.equal(nextIndex(items, 0, "ArrowUp"), 2);
    assert.equal(nextIndex(items, 2, "Home"), 0);
    assert.equal(nextIndex(items, 0, "End"), 2);
    assert.equal(nextIndex([{ disabled: true }], 0, "ArrowDown"), -1);
  });

  test("opens chat actions for the clicked chat", async () => {
    const ui = app();
    const chat = (id) => ui.add(ui.el("button", { className: "chat-item", data: { chatId: id } }, [
      ui.el("strong", { className: "chat-item-name", textContent: id }),
    ]));
    const first = chat("c1");
    const second = chat("c2");
    const event = await ui.rightClick(second.children[0]);
    assert.equal(event.defaultPrevented, true);
    assert.equal(ui.menu().getAttribute("role"), "menu");
    assert.equal(ui.menu().getAttribute("aria-label"), "Actions: c2");
    assert.deepEqual(ui.labels(), ["Open", "Rename", "Chat settings", "Delete"]);
    assert.equal(ui.menu().style.left, "50px");
    await ui.pick(second, "Delete");
    assert.deepEqual(ui.calls, ["chat:c2", "delete-chat"]);
    await ui.pick(first, "Rename");
    assert.equal(ui.doc.getElementById("chat-settings").hidden, false);
    assert.equal(ui.doc.activeElement.id, "chat-name");
    await ui.pick(first, "Chat settings");
    await ui.pick(first, "Open");
    assert.equal(ui.calls.at(-1), "chat:c1");
    await ui.rightClick(first, { clientX: 0, clientY: 0 });
    assert.equal(ui.menu().style.left, "20px");
  });

  test("works from the keyboard", async () => {
    const ui = app();
    const row = ui.add(ui.el("div", { className: "memory-item" }, [
      ui.el("p", { className: "memory-text", textContent: "Fact" }),
      ui.el("div", { className: "memory-actions" }, [ui.button("edit-fact", en.edit), ui.button("delete-fact", en.delete)]),
    ]));
    const edit = row.querySelector("#edit-fact");
    edit.focus();
    assert.equal((await ui.key("a")).defaultPrevented, false);
    const opened = await ui.key("F10", { shiftKey: true });
    assert.equal(opened.stopped, true);
    assert.equal(ui.doc.activeElement, ui.menu().children[0]);
    assert.equal((await ui.rightClick(edit)).defaultPrevented, true);
    assert.equal((await ui.rightClick(ui.menu())).defaultPrevented, true);
    assert.equal((await ui.key("ContextMenu")).defaultPrevented, true);
    await ui.key("ArrowDown");
    assert.equal(ui.doc.activeElement, ui.menu().children[1]);
    await ui.key("ArrowUp");
    assert.equal(ui.doc.activeElement, ui.menu().children[0]);
    await ui.key("Escape");
    assert.equal(ui.menu(), null);
    assert.equal(ui.doc.activeElement, edit);
    await ui.doc.fire("keyup", { key: "F10" });
    await ui.doc.fire("keyup", { key: "a" });
    await ui.key("ContextMenu");
    assert.deepEqual(ui.labels(), ["Edit", "Delete"]);
    await ui.key("Tab");
    assert.equal(ui.menu(), null);
    ui.add(ui.el("div", { tabIndex: 0 })).focus();
    assert.equal((await ui.key("ContextMenu")).defaultPrevented, false);
  });

  test("closes on outside input, scrolling, and window changes", async () => {
    const ui = app();
    const host = ui.add(ui.el("dialog", { id: "chat-media-viewer" }, [
      ui.el("div", { className: "media-viewer-controls" }, [ui.button("media-zoom-fit", en.fitImage)]),
    ]));
    const other = ui.add(ui.el("div"));
    await ui.rightClick(host);
    assert.deepEqual(ui.labels(), ["Fit"]);
    await ui.doc.fire("pointerdown", { target: ui.menu() });
    await ui.doc.fire("scroll", { target: other });
    await ui.doc.fire("scroll", { target: ui.doc.body });
    assert.ok(ui.menu());
    host.getBoundingClientRect = () => ({ left: 20, top: 0, bottom: 100 });
    await ui.doc.fire("scroll", {});
    assert.equal(ui.menu(), null);
    await ui.rightClick(host);
    host.getBoundingClientRect = () => ({ left: 0, top: 0, bottom: 100 });
    await ui.doc.fire("scroll", { target: ui.doc.body });
    assert.equal(ui.menu(), null);
    await ui.rightClick(host);
    await ui.doc.fire("pointerdown", { target: other });
    assert.equal(ui.menu(), null);
    await ui.rightClick(host);
    await ui.doc.defaultView.fire("resize");
    assert.equal(ui.menu(), null);
    await ui.rightClick(host);
    await ui.doc.defaultView.fire("blur");
    assert.equal(ui.menu(), null);
    await ui.rightClick(host);
    assert.equal((await ui.rightClick(other)).defaultPrevented, false);
    assert.equal(ui.menu(), null);
  });

  test("leaves text fields and the app modal alone", async () => {
    const ui = app();
    const network = ui.add(ui.el("dialog", { id: "app-modal" }, [
      ui.el("label", { className: "setting" }, [ui.el("input", { type: "checkbox" })]),
    ]));
    assert.equal((await ui.rightClick(network.children[0])).defaultPrevented, false);
    const field = ui.add(ui.el("div", { className: "message-block" }, [
      ui.el("textarea"), ui.el("input", {}), ui.el("div", { isContentEditable: true }),
      ui.el("div", { className: "message-actions" }, [ui.button("edit-1", en.edit)]),
    ]));
    for (const node of field.children.slice(0, 3)) assert.equal((await ui.rightClick(node)).defaultPrevented, false);
    const targets = contextTargets(ui.doc, ui.hooks);
    assert.equal(findContextTarget(ui.doc, targets, null, en), null);
    assert.ok(findContextTarget(ui.doc, targets, { parentElement: field }, en));
  });

  test("offers message and media actions", async () => {
    const ui = app();
    const messages = ui.add(ui.el("div", { id: "messages" }));
    const block = () => ui.el("div", { className: "message-block", data: { messageId: "m1" } }, [
      ui.el("button", { className: "chat-media-button", attrs: { "aria-label": en.openImage }, onclick: () => ui.calls.push("media") }, [ui.el("img")]),
      ui.button("audio", en.openAudio, { className: "chat-media-button" }),
      ui.el("div", { className: "message-actions" }, [ui.button("edit-m1", en.edit), ui.button("accept-m1", en.acceptImage)]),
    ]);
    messages.append(block());
    await ui.rightClick(messages.children[0]);
    assert.deepEqual(ui.labels(), ["Open image", "Open audio", "Edit", "Accept image"]);
    assert.equal(ui.menu().getAttribute("aria-label"), "Actions: Message");
    await ui.rightClick(ui.doc.getElementById("audio"));
    assert.deepEqual(ui.labels(), ["Open"]);
    await ui.rightClick(messages.children[0].querySelector("img"));
    assert.deepEqual(ui.labels(), ["Open", "Accept image"]);
    messages.replaceChildren(block());
    await ui.menu().children[1].fire("click");
    assert.equal(ui.calls.at(-1), "accept-m1");
    await ui.rightClick(messages.children[0].querySelector("img"));
    messages.replaceChildren();
    await ui.key("Escape");
    messages.append(block());
    await ui.rightClick(messages.children[0]);
    messages.replaceChildren();
    await ui.menu().children[2].fire("click");
    assert.equal(ui.calls.at(-1), "accept-m1");

    const editing = ui.add(ui.el("div", { className: "message-block", data: { messageId: "m2" } }, [
      ui.el("div", { className: "message-edit" }, [ui.el("div", { className: "row" }, [ui.button("save-edit", en.save)])]),
    ]));
    await ui.pick(editing, "Save");
    const orphan = ui.add(ui.button("orphan", en.openImage, { className: "chat-media-button" }));
    await ui.rightClick(orphan);
    orphan.remove();
    await ui.key("Escape");
  });

  test("offers profile, bank, and photo actions", async () => {
    const ui = app();
    const list = ui.add(ui.el("div", { id: "profile-list" }, ["p1", "p2"].map((id) => ui.el("button", { className: "list-item", data: { itemId: id } }, [ui.el("strong", { className: "list-item-name", textContent: id })]))));
    await ui.pick(list.children[0], "Open");
    assert.deepEqual(ui.calls, []);
    await ui.pick(list.children[1], "Copy");
    await ui.pick(list.children[1], "Delete");
    assert.deepEqual(ui.calls, ["profile:p2", "copy-profile", "delete-profile"]);
    ui.doc.getElementById("delete-profile").hidden = true;
    await ui.pick(list.children[1], "Delete");
    assert.equal(ui.calls.at(-1), "delete-profile");

    const banks = ui.add(ui.el("div", { id: "bank-list" }, ["bank-b1", "bank-b2"].map((id) => ui.el("button", { id, className: "list-item" }, [ui.el("span", { className: "list-item-name", textContent: id })]))));
    await ui.pick(banks.children[0], "Rename");
    await ui.pick(banks.children[1], "Copy");
    await ui.pick(banks.children[0], "Open");
    await ui.pick(banks.children[0], "Delete");
    assert.deepEqual(ui.calls.slice(3), ["rename-bank", "bank:b2", "copy-bank", "bank:b1", "delete-bank"]);

    const manage = ui.add(ui.el("div", { id: "profile-photo-manage", hidden: true }, [ui.el("input", { id: "profile-avatar", type: "file" })]));
    const photo = ui.add(ui.button("profile-photo", en.managePhoto, { onclick() { manage.hidden = !manage.hidden; } }));
    await ui.pick(photo, en.uploadPhoto);
    await ui.pick(photo, en.uploadPhoto);
    assert.equal(manage.hidden, false);
    assert.equal(ui.doc.getElementById("profile-avatar").clicks, 2);
    const fromGallery = ui.el("button", { id: "profile-avatar-gallery" });
    manage.append(fromGallery);
    await ui.pick(photo, en.chooseGalleryPhoto);
    assert.equal(fromGallery.clicks, 1);
    const avatar = ui.add(ui.el("img", { id: "character-avatar-image", attrs: { tabindex: "0" } }));
    await ui.pick(avatar, "Open");
    assert.equal(avatar.clicks, 1);
  });

  test("offers gallery and viewer actions", async () => {
    const ui = app();
    const card = (id, actions) => ui.el("div", { className: "gallery-card", data: { referenceId: id } }, [
      ui.el("button", { className: "gallery-item", attrs: { "aria-label": id } }),
      ui.el("div", { className: "gallery-card-actions" }, actions.map(([action, disabled]) => ui.button("", "long", { data: { galleryAction: action }, disabled }))),
    ]);
    const group = ui.add(ui.el("section", { id: "gallery-grid", attrs: { "data-gallery-group": "all" } }, [
      card("avatar", [["add"]]), card("g1", [["remove", true]]),
    ]));
    await ui.rightClick(group.children[0]);
    assert.deepEqual(ui.labels(), ["Open", "Use as reference"]);
    await ui.rightClick(group.children[1]);
    assert.deepEqual(ui.labels(), ["Open", "Remove reference", "Delete"]);
    const disabled = ui.menu().children[1];
    assert.equal(disabled.getAttribute("aria-disabled"), "true");
    await disabled.fire("pointermove");
    await disabled.fire("click");
    assert.ok(ui.menu());
    await ui.menu().children[2].fire("pointermove");
    assert.equal(ui.doc.activeElement, ui.menu().children[2]);
    await ui.pick(group.children[1], "Delete");
    assert.equal(ui.calls.at(-1), "gallery:g1");

    for (const [index, kind] of [[0, "image"], [1, "video"]]) Object.assign(group.children[index].dataset, { profileId: "p1", kind });
    for (const node of group.children) {
      await ui.rightClick(node);
      assert.ok(!ui.labels().includes(en.useAsProfilePhoto));
    }
    group.children[1].dataset.kind = "image";
    await ui.pick(group.children[1], en.useAsProfilePhoto);
    assert.equal(ui.calls.at(-1), "avatar:p1:g1");

    const viewer = ui.add(ui.el("dialog", { id: "chat-media-viewer" }, [
      ui.el("h2", { textContent: "Photo" }),
      ui.el("div", { className: "media-viewer-header-actions" }, [ui.button("", en.helpOpen), ui.button("delete-gallery-item", en.deleteGallery), ui.button("close-chat-media", en.closeMedia)]),
      ui.el("div", { className: "media-viewer-controls" }, [ui.button("media-zoom-fit", en.fitImage)]),
    ]));
    await ui.rightClick(viewer);
    assert.equal(ui.menu().parentElement, viewer);
    assert.deepEqual(ui.labels(), ["Fit", "Open help", "Delete", "Close"]);
    await ui.pick(viewer, "Close");
    assert.equal(ui.calls.at(-1), "close-chat-media");
  });

  test("offers model, download, and search actions", async () => {
    const ui = app();
    const table = ui.add(ui.el("div", { id: "models" }, [
      ui.el("button", { className: "rail-link active", data: { modelType: "conversation" }, textContent: "Chat" }),
      ui.el("button", { className: "rail-link", data: { modelType: "image" }, textContent: "Image" }),
    ]));
    const [active, idle] = table.children;
    await ui.rightClick(active);
    assert.deepEqual(ui.labels(), ["Open", "Download"]);
    await ui.rightClick(idle);
    assert.deepEqual(ui.labels(), ["Open"]);

    const link = ui.el("a", { attrs: { href: "https://example.com" } });
    const file = ui.add(ui.el("div", { className: "download-row model-file-row", data: { modelId: "m" } }, [
      ui.el("strong", { textContent: "Model" }),
      ui.el("div", { className: "download-controls" }, [ui.button("open-m", en.openModel)]),
      ui.el("div", { className: "model-file-detail" }, [link]),
      ui.el("div", { className: "setting image-part" }, [ui.el("span", { className: "setting-name", textContent: "VAE" })]),
    ]));
    await ui.rightClick(file.querySelector(".image-part"));
    assert.deepEqual(ui.labels(), ["Open", "Open in Model Search"]);
    await ui.pick(file, "Open in Model Search");
    assert.equal(link.clicks, 1);
    const part = ui.add(ui.el("div", { className: "setting image-part" }, [
      ui.el("span", { className: "setting-name", textContent: "Encoder" }),
      ui.el("button", { textContent: "Use file" }),
      ui.el("div", { className: "image-part-matches" }, [ui.el("button", { textContent: "Download: a.bin · 2 GB" })]),
    ]));
    await ui.rightClick(part);
    assert.deepEqual(ui.labels(), ["Use file", "Download: a.bin"]);

    const download = () => ui.el("div", { className: "download-row", data: { downloadId: "d" } }, [
      ui.el("strong", { textContent: "D" }), ui.el("div", { className: "download-controls" }, [ui.button("pause-d", en.pause)]),
    ]);
    const list = ui.add(ui.el("div", {}, [download()]));
    await ui.rightClick(list.children[0]);
    list.replaceChildren(download());
    await ui.menu().children[0].fire("click");
    assert.equal(ui.calls.at(-1), "pause-d");
    await ui.rightClick(list.children[0]);
    list.children[0].querySelector("button").disabled = true;
    await ui.menu().children[0].fire("click");
    assert.equal(ui.calls.filter((call) => call === "pause-d").length, 1);

    const hit = ui.add(ui.el("button", { className: "search-hit", data: { repo: "r" } }, [ui.el("strong", { textContent: "R" })]));
    await ui.pick(hit, "Open");
    assert.equal(hit.clicks, 1);
    const provider = ui.add(ui.el("button", { className: "provider-item", data: { provider: "local" } }, [ui.el("strong", { textContent: "Local" })]));
    await ui.pick(provider, "Open");
    assert.equal(provider.clicks, 1);
    const detail = ui.add(ui.el("div", { id: "search-detail-body" }, [ui.el("h3", { id: "search-detail-name", textContent: "R" }), ui.button("search-download", "Download 2 GB")]));
    await ui.pick(detail, "Download");
    assert.equal(ui.calls.at(-1), "search-download");
  });

  test("holds a notice while its menu is open", async () => {
    const ui = app(pt);
    const notice = ui.add(ui.el("div", { className: "app-notification", data: { id: "n1" } }, [
      ui.el("span", { className: "app-notification-text", textContent: "Pronto" }),
      ui.button("stop-image", pt.stopImage), ui.button("close-n1", pt.closeNotice),
    ]));
    await ui.rightClick(notice);
    assert.equal(ui.menu().getAttribute("aria-label"), "Ações: Pronto");
    assert.deepEqual(ui.labels(), ["Parar", "Fechar"]);
    await ui.menu().children[1].fire("click");
    assert.deepEqual(ui.calls, ["hold:n1", "release:n1", "close-n1"]);

    const timers = new Set();
    let next = 0;
    const notices = createNotifications(ui.doc, {
      setTimeout: () => { timers.add(++next); return next; },
      clearTimeout: (timer) => timers.delete(timer),
    });
    notices.temporary("Hello");
    notices.setRunning("job", { text: "Job" });
    notices.hold("job");
    notices.hold("temporary-1");
    notices.hold("temporary-1");
    assert.equal(timers.size, 0);
    notices.release("temporary-1");
    notices.release("temporary-1");
    assert.equal(timers.size, 1);
  });

  test("offers the existing controls of settings rows", async () => {
    const ui = app();
    const row = (children, name = "Setting") => ui.add(ui.el("div", { className: "setting" }, [ui.el("span", { className: "setting-name", textContent: name }), ...children]));
    const toggle = ui.el("input", { id: "switch", type: "checkbox", checked: false });
    const switches = row([ui.button("help", "Open help: Settings", { className: "help-link" }), toggle, ui.el("span", { hidden: true }, [ui.button("gone", "Gone")])]);
    await ui.rightClick(toggle);
    assert.deepEqual(ui.labels(), ["Turn on", "Open help"]);
    await ui.pick(switches, "Turn on");
    assert.equal(toggle.clicks, 1);
    toggle.checked = true;
    await ui.rightClick(switches);
    assert.equal(ui.labels()[0], "Turn off");

    const select = ui.el("select", { selectedIndex: 0 }, [ui.el("option", { textContent: "Ocean" }), ui.el("option", { textContent: "Porcelain" })]);
    const choices = row([select]);
    await ui.rightClick(select);
    assert.equal(ui.menu().children[0].getAttribute("role"), "menuitemradio");
    assert.equal(ui.menu().children[0].getAttribute("aria-checked"), "true");
    await ui.pick(choices, "Ocean");
    assert.equal(select.dispatched, undefined);
    await ui.pick(choices, "Porcelain");
    assert.equal(select.selectedIndex, 1);
    assert.deepEqual(select.dispatched, ["input", "change"]);

    const file = ui.el("input", { id: "file", type: "file" });
    const picker = row([ui.el("label", { attrs: { for: "file" }, textContent: "Choose file" }), file, ui.el("label", { attrs: { for: "switch" }, textContent: "Switch" })]);
    await ui.pick(picker, "Choose file");
    assert.equal(picker.children[1].clicks, 1);

    const plain = ui.add(ui.el("div", { className: "setting" }, [
      ui.el("span", { className: "setting-text" }, [ui.el("span", { className: "note", textContent: "Mocks" })]),
      ui.el("button", { textContent: en.useMocks }), ui.el("input", { type: "checkbox" }), ui.el("button"),
    ]));
    await ui.rightClick(plain);
    assert.equal(ui.menu().getAttribute("aria-label"), "Actions: Mocks");
    assert.deepEqual(ui.labels(), [en.useMocks, "Turn on"]);
    const text = row([ui.el("input", { type: "number" }), ui.button("h2", "Help", { className: "help-link" })]);
    assert.equal((await ui.rightClick(text)).defaultPrevented, false);
    await ui.rightClick(plain);
    plain.remove();
    assert.equal(ui.api.close().target.selector, ".setting");
  });

  test("offers helper debug and advanced actions", async () => {
    const ui = app();
    const section = ui.add(ui.el("fieldset", { className: "helper-debug-section" }, [
      ui.el("legend", { textContent: "Helper" }),
      ui.el("div", { className: "helper-debug-row" }, [ui.el("input", { attrs: { "aria-label": "Memory" } }), ui.button("helper-memory-save-1", en.helperDebugSaveMemory)]),
      ui.el("div", { className: "helper-debug-row" }, [ui.button("helper-debug-add-memory", en.helperDebugAddMemory)]),
      ui.el("div", { className: "helper-debug-actions" }, [ui.button("helper-debug-clear-memory", en.helperDebugClearMemory)]),
    ]));
    await ui.rightClick(section);
    assert.deepEqual(ui.labels(), ["Clear"]);
    await ui.rightClick(section.children[1]);
    assert.deepEqual(ui.labels(), ["Save"]);
    await ui.rightClick(section.children[2]);
    assert.equal(ui.menu().getAttribute("aria-label"), `Actions: ${en.helperDebug}`);
    const advanced = ui.add(ui.el("section", { id: "settings-group-advanced" }, [
      ui.el("div", { className: "group-top" }),
      ui.el("div", { className: "group-top" }, [ui.el("a", { id: "advanced-doc-link", attrs: { href: "a.md" } }), ui.el("button", { id: "format-settings", title: en.formatJson })]),
    ]));
    assert.equal((await ui.rightClick(advanced.children[0])).defaultPrevented, false);
    await ui.rightClick(advanced.children[1]);
    assert.deepEqual(ui.labels(), [en.formatJson, "Open guide"]);
  });

  test("offers Local network actions across redraws", async () => {
    const ui = app();
    const row = (name, control) => ui.el("div", { className: "setting" }, [ui.el("span", { className: "setting-name", textContent: name }), control]);
    const draw = () => [
      row("Studio", ui.button("network-allow-studio", en.networkAllow)),
      row("Text", ui.el("select", { id: "speech-model", selectedIndex: 0 }, [
        ui.el("option", { value: "", textContent: en.networkThisMachine }),
        ui.el("option", { value: "studio", textContent: "Studio" }),
      ])),
      row("Mock Chat", ui.button("network-list-stop-1", en.networkStop)),
      ui.el("div", { id: "network-problem-start", className: "network-problem" }, [ui.el("p", { textContent: "Problem" }), ui.button("network-problem-help-start", en.helpOpen)]),
    ];
    const panel = ui.add(ui.el("section", { id: "network-provider" }, draw()));
    await ui.rightClick(panel.children[0]);
    assert.deepEqual(ui.labels(), [en.networkAllow]);
    panel.replaceChildren(...draw());
    await ui.menu().children[0].fire("click");
    assert.equal(ui.calls.at(-1), "network-allow-studio");
    await ui.rightClick(ui.doc.getElementById("speech-model"));
    assert.deepEqual(ui.labels(), [en.networkThisMachine, "Studio"]);
    panel.replaceChildren(...draw());
    await ui.menu().children[1].fire("click");
    assert.equal(ui.doc.getElementById("speech-model").selectedIndex, 1);
    await ui.pick(ui.doc.getElementById("network-list-stop-1"), "Stop");
    await ui.pick(ui.doc.getElementById("network-problem-start"), en.helpOpen);
    assert.deepEqual(ui.calls.slice(-2), ["network-list-stop-1", "network-problem-help-start"]);

    const card = () => ui.el("div", { id: "network-pending-studio", className: "network-card" }, [
      ui.el("div", { className: "group-top" }, [ui.el("strong", { textContent: "Allow Studio?" }), ui.button("network-help-studio", en.helpOpen)]),
      ui.el("div", { className: "network-actions" }, [ui.button("network-reject-studio", en.networkReject), ui.button("network-confirm-studio", en.networkConfirm)]),
    ]);
    const job = () => ui.el("div", { id: "network-job-1", className: "app-notification" }, [
      ui.el("span", { className: "app-notification-text", textContent: "Job" }), ui.button("network-stop-1", en.networkStop),
    ]);
    const overlay = ui.add(ui.el("div", { id: "app-notifications" }, [card(), job()]));
    await ui.rightClick(overlay.children[0]);
    assert.deepEqual(ui.labels(), [en.networkReject, en.networkConfirm, en.helpOpen]);
    overlay.replaceChildren(card(), job());
    await ui.menu().children[1].fire("click");
    await ui.rightClick(overlay.children[1]);
    overlay.replaceChildren(job());
    await ui.menu().children[0].fire("click");
    assert.deepEqual(ui.calls.slice(-2), ["network-confirm-studio", "network-stop-1"]);
    assert.ok(!ui.calls.some((call) => call.startsWith("hold:")));
  });

  test("reports failures and restores focus after a redraw", async () => {
    const ui = app();
    const chat = () => ui.el("button", { className: "chat-item", data: { chatId: "c9" } });
    const list = ui.add(ui.el("div", {}, [chat()]));
    ui.hooks.openChat = async () => { list.replaceChildren(chat()); };
    await ui.rightClick(list.children[0]);
    assert.equal(ui.menu().getAttribute("aria-label"), "Actions");
    await ui.menu().children[0].fire("click");
    await flush();
    assert.equal(ui.doc.activeElement, list.children[0]);
    ui.hooks.openChat = async () => { throw new Error("broken"); };
    await ui.rightClick(list.children[0]);
    await ui.menu().children[0].fire("click");
    await flush();
    assert.equal(ui.calls.at(-1), "error:broken");
    ui.hooks.openChat = async () => { throw "plain"; };
    await ui.rightClick(list.children[0]);
    await ui.menu().children[0].fire("click");
    await flush();
    assert.equal(ui.calls.at(-1), "error:plain");
    const hidden = ui.el("div", { hidden: true }, [ui.el("button", { textContent: "x" })]);
    assert.equal(controlAction(hidden.children[0], hidden, en), null);
    assert.equal(liveHost(ui.doc, { selector: "div" }, hidden), null);
  });

  test("is wired into the app, both themes, and both Help languages", () => {
    const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
    assert.match(read("app.js"), /bindContextMenus\(document/);
    assert.match(read("styles.css"), /\[data-theme="ocean"\] \.context-menu/);
    for (const lang of ["en-US", "pt-BR"]) {
      for (const topic of ["chats", "settings"]) assert.match(read(`help/${lang}/${topic}.md`), /\{#context-menus\}/);
    }
  });
});
