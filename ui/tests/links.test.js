import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { describe, test } from "node:test";
import { fileURLToPath } from "node:url";

import { lastPreview } from "../chat-view.js";
import { contextTargets, findContextTarget } from "../context-menu.js";
import { handleHelpMcp } from "../help-mcp.js";
import { renderMarkdown } from "../help.js";
import { CATALOG, STRINGS } from "../i18n.js";
import { LINK_CATALOG, linkCatalogSource } from "../../scripts/link-catalog.mjs";
import * as catalog from "../link-catalog.js";
import { copyText, createHighlighter, createLinkNavigator, HIGHLIGHT_MS } from "../link-navigation.js";
import { appLink, encodePart, fillLinkedMessage, findLinks, labelOf, linkFromLocation, linkParts, parseLink, staticLinks } from "../links.js";
import { SCREENS } from "../screens.js";
import { SETTINGS_CATEGORIES } from "../settings-categories.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const html = renderedPage();
const en = STRINGS["en-US"];
const pt = STRINGS["pt-BR"];
const HELP = "# Models {#models}\n\n## Parts {#image-parts}\n\nText";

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
      classList: { add: (name) => classes.add(name), remove: (name) => classes.delete(name), contains: (name) => classes.has(name) },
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

function page() {
  const { doc, el } = fakeDom();
  const add = (parent, tag, id, props = {}) => { const node = el(tag, { id, ...props }); parent.append(node); return node; };
  const field = (parent, id, tag = "input") => add(add(parent, "label", "", { className: "setting" }), tag, id);
  const screens = Object.fromEntries(SCREENS.map((name) => [name, add(doc.body, "section", `view-${name}`, { className: "screen" })]));
  const stage = (screen, id) => { const node = add(screens[screen], "div", id, { className: "stage" }); add(node, "header", "", { className: "screen-header" }); return node; };

  const chatStage = stage("chats", "chat-stage");
  add(screens.chats, "div", "new-chat-form", { hidden: true });
  const chatSettings = add(chatStage, "div", "chat-settings", { hidden: true });
  catalog.CHAT_SECTIONS.settings.fields.forEach(([, id]) => field(chatSettings, id, "select"));
  const messages = add(chatStage, "div", "messages");
  add(messages, "div", "", { className: "message-block", data: { messageId: "m1" } });
  const composer = add(chatStage, "div", "composer-box");
  add(composer, "textarea", "chat-message");
  add(composer, "button", "request-image");
  add(composer, "button", "speech-chat");
  const character = add(screens.chats, "aside", "character-panel", { className: "side-panel" });
  add(character, "input", "history-search");

  const list = add(screens.profiles, "div", "profile-list");
  add(list, "button", "", { className: "list-item", data: { itemId: "p1" } });
  const profile = stage("profiles", "profile-main");
  const tabs = add(profile, "div", "profile-tabs");
  add(tabs, "button", "profile-tab-writing", { className: "tab active", data: { tab: "writing" } });
  for (const section of Object.values(catalog.PROFILE_SECTIONS)) {
    const box = add(profile, section.element === "profile-details" ? "aside" : "div", section.element, { className: section.tab ? "tab-panel" : "section" });
    section.fields.forEach(([, id]) => {
      if (id.endsWith("-group")) add(box, "section", id);
      else field(box, id);
    });
  }
  const grid = add(doc.getElementById("gallery-all-group"), "div", "gallery-grid");
  const card = add(grid, "div", "", { className: "gallery-card", data: { referenceId: "g1", profileId: "p1" } });
  add(card, "button", "", { className: "gallery-item" });

  const banks = add(screens.memory, "div", "bank-list");
  add(banks, "button", "bank-b1", { className: "list-item" });
  const memory = stage("memory", "memory-main");
  add(memory, "input", "bank-name", { hidden: true });
  add(memory, "select", "bank-profile");
  for (const [key, section] of Object.entries(catalog.MEMORY_SECTIONS)) {
    if (!section.item) continue;
    const box = add(memory, "section", section.element, { className: "section" });
    add(add(box, "div", "", { className: "memory-item" }), "button", `${section.item}${key === "facts" ? "f1" : "s1"}`);
  }

  const model = stage("models", "model-panel");
  add(model, "section", "model-info", { className: "section" });
  add(model, "div", "download-controls");
  const parts = add(add(model, "section", "image-parts", { className: "section" }), "div", "image-parts-list");
  add(parts, "div", "", { className: "setting image-part", data: { modelId: "img", partRole: "vae" } });
  const config = add(model, "section", "model-config", { className: "section" });
  catalog.SETUP_FIELDS.filter(([, id]) => id !== "image-parts").forEach(([, id]) => field(config, id));
  doc.getElementById("reindex-embeddings").hidden = true;
  const downloads = stage("models", "downloads-panel");
  catalog.TOOL_SECTIONS.downloads.forEach(([, id]) => add(downloads, "div", id));
  add(doc.getElementById("download-list"), "div", "", { className: "download-row", data: { downloadId: "d1" } });
  add(doc.getElementById("downloaded-models"), "div", "", { className: "download-row model-file-row", data: { modelId: "img" } });
  const search = stage("models", "search-panel");
  catalog.TOOL_SECTIONS.search.forEach(([, id]) => add(search, "input", id));
  add(add(search, "div", "search-detail"), "div", "search-detail-body");
  const runners = stage("models", "runners-panel");
  add(add(runners, "div", "runners"), "div", "", { className: "setting", data: { runnerId: "llama.cpp" } });
  add(runners, "button", "enable-mocks");
  stage("models", "hardware-panel");
  const providers = stage("models", "providers-panel");
  catalog.TOOL_SECTIONS.providers.filter(([, id]) => id !== "network-name").forEach(([, id]) => field(providers, id));
  add(providers, "button", "provider-item-network", { data: { provider: "network" } });
  add(providers, "button", "provider-item-venice", { data: { provider: "venice" } });

  const categories = add(screens.settings, "nav", "settings-categories");
  add(categories, "button", "settings-category-model", { className: "rail-link active", data: { category: "model" } });
  add(screens.settings, "header", "settings-header", { className: "screen-header" });
  for (const [name, section] of Object.entries(catalog.SETTINGS_PAGES)) {
    const box = add(screens.settings, "section", `settings-group-${name}`);
    section.fields.forEach(([, id]) => {
      field(box, id, id === "advanced-json" ? "textarea" : "input");
    });
  }
  doc.getElementById("advanced-json").value = '{\n  "theme": "ocean",\n  "image_steps": 4\n}';
  doc.getElementById("advanced-json").setSelectionRange = (a, b) => { doc.selection = [a, b]; };
  field(doc.getElementById("settings-group-responses"), "response-style-0", "textarea").setAttribute("data-link-key", "sms_style");

  const article = add(screens.help, "article", "help-article", { className: "help-article" });
  const fillHelp = () => { article.replaceChildren(); add(article, "h1", "models"); add(article, "h2", "image-parts"); };
  fillHelp();

  add(add(doc.body, "button", "open-links"), "span", "open-links-label");
  const dialog = add(doc.body, "dialog", "link-dialog");
  for (const id of ["link-dialog-title", "link-dialog-note", "link-input-label", "link-dialog-error"]) add(dialog, "p", id);
  const input = add(dialog, "input", "link-input");
  for (const id of ["link-close", "link-copy", "link-go"]) add(dialog, "button", id);
  add(dialog, "button", "", { className: "help-link" });
  return { doc, el, add, dialog, input, fillHelp };
}

function harness(options = {}) {
  const built = page();
  const { doc } = built;
  const calls = [];
  const notices = [];
  const $ = doc.getElementById;
  const state = {
    chats: [{ id: "c1" }], profiles: [{ id: "p1" }], banks: [{ id: "b1" }],
    models: [
      { spec: { id: "img", name: "Image", format: "image" }, installed: true },
      { spec: { id: "snd", name: "Sound", format: "audio" }, installed: true },
    ],
    settings: { image_generation_model_id: "img" },
    chatId: "c1", profileId: "p1", bankId: "b1", modelId: "img", modelType: "conversation", modelPanel: "model", detailMode: "setup",
    searchHit: "", helpTopic: "models", helpSection: "",
  };
  const show = (name) => SCREENS.forEach((screen) => { $(`view-${screen}`).hidden = screen !== name; });
  const record = (name, effect) => async (...args) => { calls.push([name, ...args]); effect?.(...args); };
  const app = {
    state: () => state,
    refresh: async () => { calls.push(["refresh"]); if (state.later) { state.profiles.push(state.later); state.later = null; } },
    dismiss: () => calls.push(["dismiss"]),
    show,
    newChat: () => { $("new-chat-form").hidden = false; show("chats"); },
    openChat: record("chat", () => show("chats")),
    revealChat: (section) => { if (section === "settings") $("chat-settings").hidden = false; },
    newProfile: () => calls.push(["new-profile"]),
    openProfile: record("profile"),
    showTab: (name) => calls.push(["tab", name]),
    selectGalleryItem: (id) => calls.push(["gallery", id]),
    openBank: record("bank", () => show("memory")),
    renameBank: () => { $("bank-name").hidden = false; },
    modelTypes: () => ["conversation", "image_generation", "embedding"],
    openModel: record("model", () => show("models")),
    openSetupType: record("setup", () => show("models")),
    openTool: record("tool", () => show("models")),
    openProvider: async (id) => { calls.push(["provider", id]); return ["local", "network", "venice"].includes(id); },
    openSearchHit: record("hit", (repo) => { state.searchHit = repo === "org/repo" ? repo : ""; }),
    openSettings: record("settings"),
    helpMarkdown: async () => HELP,
    openHelp: record("help", () => { show("help"); built.fillHelp(); }),
  };
  show("chats");
  const nav = createLinkNavigator({ doc, win: doc.defaultView, app, copy: () => en, notify: (text) => notices.push(text), ...options });
  const lit = () => doc.querySelector(".link-highlight");
  return { ...built, $, state, app, nav, calls, notices, lit, show };
}

describe("app links", () => {
  test("writes and reads stable addresses", () => {
    assert.equal(appLink("models", "hf:a/b (1)"), "storyloom://models/hf%3Aa%2Fb%20%281%29");
    assert.equal(encodePart("x*"), "x%2A");
    assert.deepEqual(parseLink("storyloom://models/hf%3Aa%2Fb"), ["models", "hf:a/b"]);
    assert.deepEqual(parseLink(" <STORYLOOM://Settings/appearance/> "), ["settings", "appearance"]);
    assert.deepEqual(parseLink("[Theme](storyloom://settings/appearance/theme)"), ["settings", "appearance", "theme"]);
    assert.deepEqual(parseLink("http://localhost:8080/index.html#/help/links"), ["help", "links"]);
    assert.deepEqual(parseLink("storyloom://chats/%E0"), ["chats", "%E0"]);
    assert.equal(parseLink("settings/appearance"), null);
    assert.deepEqual(parseLink("settings/appearance", true), ["settings", "appearance"]);
    assert.equal(parseLink("not a link", true), null);
    assert.equal(parseLink("storyloom://nowhere"), null);
    assert.equal(parseLink(""), null);
    assert.equal(linkFromLocation({ search: "?link=storyloom://help", hash: "" }), "storyloom://help");
    assert.equal(linkFromLocation({ search: "", hash: "#/help" }), "#/help");
    assert.equal(linkFromLocation({}), "");
  });

  test("keeps the catalog in step with the page and the helper", () => {
    assert.deepEqual(Object.keys(catalog.SETTINGS_PAGES), Object.keys(SETTINGS_CATEGORIES));
    const dynamic = /^(response-|network-(?!switch)|provider-(enabled|label|types))/;
    const sections = [catalog.SETTINGS_PAGES, catalog.PROFILE_SECTIONS, catalog.CHAT_SECTIONS, catalog.MEMORY_SECTIONS].flatMap(Object.values);
    const fields = [...sections.flatMap((section) => section.fields), ...catalog.SETUP_FIELDS, ...Object.values(catalog.TOOL_SECTIONS).flat()];
    for (const [key, id, label] of fields) {
      assert.equal(key, key.toLowerCase().replace(/-/g, "_"));
      if (!dynamic.test(id)) assert.ok(html.includes(`id="${id}"`), id);
      assert.ok(labelOf(en, label) && labelOf(pt, label), label);
    }
    for (const section of [...Object.values(catalog.PROFILE_SECTIONS), ...Object.values(catalog.CHAT_SECTIONS), ...Object.values(catalog.MEMORY_SECTIONS), ...Object.values(catalog.MODEL_SECTIONS)]) {
      assert.ok(html.includes(`id="${section.element}"`), section.element);
      assert.ok(en[section.label] && pt[section.label], section.label);
    }
    const stored = readFileSync(LINK_CATALOG, "utf8");
    assert.equal(stored, linkCatalogSource(), "run node scripts/link-catalog.mjs");
    const keyed = JSON.parse(stored).links;
    for (const id of CATALOG.locales) {
      const shown = staticLinks(id, () => "").filter((item) => item.kind !== "help");
      assert.deepEqual(keyed.map(({ kind, label, link }) => ({
        kind,
        label: label.map((part) => CATALOG.text(id, `app.${part}`)).join(" › "),
        link,
      })), shown);
    }
  });

  test("turns links in replies into anchors", () => {
    assert.deepEqual(linkParts("[Theme](drph://settings/appearance/theme)"), [
      { link: "storyloom://settings/appearance/theme", text: "Theme" },
    ]);
    const text = "Open [**Theme**](storyloom://settings/appearance/theme), go to storyloom://profiles/p1. <storyloom://help> `storyloom://chats` storyloom://nowhere";
    const links = linkParts(text).filter((part) => part.link);
    assert.deepEqual(links.map((part) => part.text), ["Theme", "storyloom://profiles/p1", "storyloom://help", "storyloom://chats"]);
    assert.deepEqual(linkParts(""), []);
    const { doc, el } = fakeDom();
    globalThis.document = doc;
    const node = fillLinkedMessage(doc, el("div"), text, true);
    const anchor = node.querySelector("a.app-link");
    assert.equal(anchor.getAttribute("data-app-link"), "storyloom://settings/appearance/theme");
    assert.match(node.textContent, /Open Theme, go to storyloom:\/\/profiles\/p1\. /);
    assert.equal(fillLinkedMessage(doc, el("div"), "plain", true).textContent, "plain");
    assert.equal(lastPreview({ messages: [{ text: "See [Theme](storyloom://settings/appearance/theme)" }] }), "See Theme");
    assert.match(renderMarkdown("[Theme](storyloom://settings/appearance/theme)"), /<a href="storyloom:\/\/settings\/appearance\/theme">Theme<\/a>/);
    assert.doesNotMatch(renderMarkdown("[Bad](javascript:alert(1))"), /<a /);
  });

  test("looks up links through the local MCP", () => {
    const call = (args) => JSON.parse(handleHelpMcp({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "find_link", arguments: args } }).result.content[0].text);
    const theme = call({ query: "appearance theme", language: "en-US" });
    assert.equal(theme.format[0], "storyloom://screen");
    assert.ok(theme.links.some((item) => item.link === "storyloom://settings/appearance/theme"));
    assert.equal(call({ query: "idioma", kind: "settings", language: "pt-BR" }).links[0].link, "storyloom://settings/appearance/language");
    assert.equal(call({ kind: "help", query: "setup links" }).links[0].link, "storyloom://help/links/setup-links");
    assert.equal(call({}).links.length, 40);
    assert.equal(findLinks([], { query: "x" }).total, 0);
  });

  test("opens the setup assistant in its panel", async () => {
    const h = harness();
    h.state.chats.push({ id: "helper-chat", helper: true });
    const panel = h.add(h.doc.body, "div", "assistant-panel");
    const messages = h.add(panel, "div", "assistant-messages");
    const block = h.add(messages, "div", "", { className: "message-block", data: { messageId: "a1", assistantChat: "helper-chat" } });
    const composer = h.add(panel, "div", "assistant-composer");
    h.add(composer, "button", "assistant-speech");
    h.add(panel, "button", "assistant-rename");
    const cases = [
      ["storyloom://chats/helper-chat", "assistant-panel", true],
      ["storyloom://chats/helper-chat/composer", "assistant-composer", true],
      ["storyloom://chats/helper-chat/composer/speech", "assistant-speech", true],
      ["storyloom://chats/helper-chat/composer/request_image", "assistant-composer", false],
      ["storyloom://chats/helper-chat/settings/name", "assistant-rename", true],
      ["storyloom://chats/helper-chat/history", "assistant-panel", false],
      ["storyloom://chats/helper-chat/message/none", "assistant-panel", false],
    ];
    for (const [link, id, ok] of cases) {
      assert.equal(await h.nav.open(link), ok, link);
      assert.equal(h.lit().id, id, link);
    }
    assert.equal(await h.nav.open("storyloom://chats/helper-chat/composer/none"), false);
    assert.equal(await h.nav.open("storyloom://chats/helper-chat/message/a1"), true);
    assert.equal(h.lit(), block);
    assert.equal(h.nav.linkFor(block), "storyloom://chats/helper-chat/message/a1");
  });

  test("opens and highlights each kind of target", async () => {
    const h = harness();
    const cases = [
      ["storyloom://chats", "screen-header"],
      ["storyloom://chats/new", "new-chat-form"],
      ["storyloom://chats/c1", "screen-header"],
      ["storyloom://chats/c1/settings", "chat-settings"],
      ["storyloom://chats/c1/settings/media_frequency", "chat-media"],
      ["storyloom://chats/c1/message/m1", "message-block"],
      ["storyloom://chats/c1/history", "history-search"],
      ["storyloom://chats/c1/composer", "composer-box"],
      ["storyloom://chats/c1/character", "character-panel"],
      ["storyloom://profiles", "screen-header"],
      ["storyloom://profiles/new", "profile-name"],
      ["storyloom://profiles/p1", "screen-header"],
      ["storyloom://profiles/p1/personality", "profile-panel-personality"],
      ["storyloom://profiles/p1/physical/hair-color", "profile-hair-color"],
      ["storyloom://profiles/p1/gallery/item/g1", "gallery-card"],
      ["storyloom://gallery", "profile-panel-gallery"],
      ["storyloom://gallery/p1", "profile-panel-gallery"],
      ["storyloom://gallery/p1/g1", "gallery-card"],
      ["storyloom://memory", "screen-header"],
      ["storyloom://memory/b1", "screen-header"],
      ["storyloom://memory/b1/name", "bank-name"],
      ["storyloom://memory/b1/facts", "bank-facts"],
      ["storyloom://memory/b1/facts/f1", "memory-item"],
      ["storyloom://memory/b1/summaries/s1", "memory-item"],
      ["storyloom://models", "screen-header"],
      ["storyloom://models/img", "screen-header"],
      ["storyloom://models/img/info", "model-info"],
      ["storyloom://models/img/parts", "image-parts"],
      ["storyloom://models/img/parts/vae", "image-part"],
      ["storyloom://models/img/setup", "model-config"],
      ["storyloom://models/img/setup/top_p", "setup-top-p"],
      ["storyloom://models/setups", "screen-header"],
      ["storyloom://models/setups/embedding/temperature", "setup-temperature"],
      ["storyloom://models/downloads", "screen-header"],
      ["storyloom://models/downloads/missing", "missing-models"],
      ["storyloom://models/downloads/d1", "download-row"],
      ["storyloom://models/downloads/img", "model-file-row"],
      ["storyloom://models/search/org%2Frepo", "search-detail"],
      ["storyloom://models/search/query", "search-query"],
      ["storyloom://models/runners/llama.cpp", "setting"],
      ["storyloom://models/runners/mocks", "enable-mocks"],
      ["storyloom://models/providers/enabled", "provider-enabled"],
      ["storyloom://models/providers/runtime", "local-runtime"],
      ["storyloom://models/providers/venice", "provider-item-venice"],
      ["storyloom://settings/runtime", "local-runtime"],
      ["storyloom://settings/network", "provider-item-network"],
      ["storyloom://settings/network/model_sharing", "network-switch"],
      ["storyloom://models/providers/network_jobs", "network-jobs"],
      ["storyloom://settings/local", "local-defaults"],
      ["storyloom://settings/appearance/device", "device"],
      ["storyloom://models/hardware", "screen-header"],
      ["storyloom://settings", "settings-header"],
      ["storyloom://settings/model", "settings-group-model"],
      ["storyloom://settings/model/temperature", "default-temperature"],
      ["storyloom://settings/responses/sms-style", "response-style-0"],
      ["storyloom://settings/safety/block_minor_profiles", "block-minor-profiles"],
      ["storyloom://settings/safety/block_minor_images", "block-minor-images"],
      ["storyloom://settings/safety/block_uncertain", "block-uncertain"],
      ["storyloom://settings/advanced/image_steps", "advanced-json"],
      ["storyloom://help", "help-article"],
      ["storyloom://help/models", "models"],
      ["storyloom://help/models/image-parts", "image-parts"],
    ];
    for (const [link, expected] of cases) {
      assert.equal(await h.nav.open(link), true, `${link} ${h.notices.at(-1)}`);
      const lit = h.lit();
      const named = lit.id === expected || lit.classList.contains(expected) || lit.querySelector(`#${expected}`);
      assert.ok(named, `${link} lit ${lit.id || lit.className}`);
    }
    assert.ok(h.doc.selection);
    h.calls.length = 0;
    assert.equal(await h.nav.open("storyloom://profiles/p1/options/media_frequency"), true);
    assert.ok(h.calls.some(([kind, name]) => kind === "tab" && name === "options"));
    await h.nav.open("storyloom://settings/appearance/theme");
    assert.equal(h.doc.activeElement, h.$("theme"));
    h.state.later = { id: "p2" };
    assert.equal(await h.nav.open("storyloom://profiles/p2"), true);
    h.state.profileId = null;
    assert.equal(await h.nav.open("storyloom://gallery"), true);
  });

  test("reports missing and hidden targets", async () => {
    const h = harness();
    const missing = [
      "storyloom://chats/nope", "storyloom://chats/c1/nope", "storyloom://chats/c1/message/nope", "storyloom://chats/c1/settings/nope",
      "storyloom://profiles/nope", "storyloom://profiles/p1/nope", "storyloom://gallery/nope", "storyloom://gallery/p1/nope",
      "storyloom://memory/nope", "storyloom://memory/b1/nope", "storyloom://memory/b1/name/x", "storyloom://memory/b1/facts/nope",
      "storyloom://models/nope", "storyloom://models/img/nope", "storyloom://models/img/info/x", "storyloom://models/img/parts/nope", "storyloom://models/snd/setup",
      "storyloom://models/setups/nope", "storyloom://models/setups/conversation/nope", "storyloom://models/search/nope",
      "storyloom://models/runners/nope", "storyloom://models/hardware/nope", "storyloom://models/providers/nope",
      "storyloom://settings/nope", "storyloom://settings/network/nope", "storyloom://settings/model/nope", "storyloom://settings/responses/nope", "storyloom://settings/advanced/nope",
      "storyloom://help/nope", "storyloom://help/models/nope",
    ];
    for (const link of missing) {
      h.notices.length = 0;
      assert.equal(await h.nav.open(link), false, link);
      assert.deepEqual(h.notices, [en.linkMissing], link);
    }
    for (const link of ["storyloom://settings/network/machine_name", "storyloom://models/setups/image_recognition", "storyloom://models/setups/conversation/reindex_embeddings"]) {
      h.notices.length = 0;
      assert.equal(await h.nav.open(link), false, link);
      assert.deepEqual(h.notices, [en.linkUnavailable], link);
    }
    const config = h.$("model-config");
    const modelStep = h.add(config, "div", "conversation-model-step", { hidden: true });
    h.add(modelStep, "div", "conversation-models");
    const detailStep = h.add(config, "div", "conversation-details-step", { hidden: true });
    await h.nav.open("storyloom://models/setups/conversation/model_id");
    assert.ok(h.lit().querySelector("#setup-source"));
    modelStep.hidden = false;
    await h.nav.open("storyloom://models/setups/conversation/reindex_embeddings");
    assert.equal(h.lit().id, "conversation-models");
    detailStep.hidden = false;
    h.$("image-parts").hidden = true;
    assert.equal(await h.nav.open("storyloom://models/img/parts/vae"), false);
    assert.equal(await h.nav.open("storyloom://models/img/parts"), false);
    h.$("profile-panel-options").hidden = true;
    assert.equal(await h.nav.open("storyloom://profiles/p1/options/memory_bank_id"), false);
    assert.equal(await h.nav.open("https://example.com"), false);
    assert.equal(h.notices.at(-1), en.linkInvalid);
    h.app.openProfile = async () => { throw new Error("boom"); };
    assert.equal(await h.nav.open("storyloom://profiles/p1"), false);
    assert.equal(h.notices.at(-1), "boom");
    const first = h.nav.open("storyloom://chats");
    const second = h.nav.open("storyloom://profiles");
    assert.equal(await first, false);
    assert.equal(await second, true);
  });

  test("highlights briefly and follows a replaced row", () => {
    const { doc, el } = fakeDom();
    const one = el("div", { className: "gallery-card" });
    const two = el("div", { className: "gallery-card" });
    doc.body.append(one);
    const highlighter = createHighlighter(doc, doc.defaultView);
    highlighter.show(one, () => two);
    assert.equal(doc.activeElement, one);
    one.remove();
    doc.body.append(two);
    doc.timers.shift().fn();
    assert.ok(two.classList.contains("link-highlight"));
    const expiry = doc.timers.find((timer) => timer.ms === HIGHLIGHT_MS && timer.fn);
    expiry.fn();
    assert.ok(!two.classList.contains("link-highlight"));
    highlighter.show(two, () => null);
    doc.timers.at(-2).fn();
    two.remove();
    doc.timers.at(-2).fn();
    highlighter.clear();
  });

  test("names the current place and context targets", () => {
    const h = harness();
    assert.equal(h.nav.current(), "storyloom://chats/c1");
    h.show("profiles");
    assert.equal(h.nav.current(), "storyloom://profiles/p1/writing");
    h.state.profileId = null;
    assert.equal(h.nav.current(), "storyloom://profiles");
    h.state.profileId = "p1";
    h.show("memory");
    assert.equal(h.nav.current(), "storyloom://memory/b1");
    h.show("models");
    assert.equal(h.nav.current(), "storyloom://models/setups/conversation");
    h.state.detailMode = "file";
    assert.equal(h.nav.current(), "storyloom://models/img");
    h.state.modelPanel = "search";
    h.state.searchHit = "org/repo";
    assert.equal(h.nav.current(), "storyloom://models/search/org%2Frepo");
    h.state.modelPanel = "providers";
    h.state.providerId = "venice";
    assert.equal(h.nav.current(), "storyloom://models/providers/venice");
    h.state.modelPanel = "hardware";
    assert.equal(h.nav.current(), "storyloom://models/hardware");
    h.show("settings");
    assert.equal(h.nav.current(), "storyloom://settings/model");
    h.show("help");
    h.state.helpSection = "image-parts";
    assert.equal(h.nav.current(), "storyloom://help/models/image-parts");
    SCREENS.forEach((name) => { h.$(`view-${name}`).hidden = true; });
    assert.equal(h.nav.current(), "storyloom://chats/c1");

    const q = (selector) => h.doc.querySelector(selector);
    const row = (id) => h.$(id).parentElement;
    const article = h.$("help-article");
    const checks = [
      [h.el("button", { data: { chatId: "c1" } }), "storyloom://chats/c1"],
      [q(".message-block"), "storyloom://chats/c1/message/m1"],
      [q("#profile-list .list-item"), "storyloom://profiles/p1"],
      [q(".gallery-card"), "storyloom://gallery/p1/g1"],
      [h.el("tr", { data: { modelType: "embedding" } }), "storyloom://models/setups/embedding"],
      [q(".image-part"), "storyloom://models/img/parts/vae"],
      [q(".model-file-row"), "storyloom://models/img"],
      [q("#download-list .download-row"), "storyloom://models/downloads/d1"],
      [h.el("button", { data: { repo: "o/r" } }), "storyloom://models/search/o%2Fr"],
      [h.$("search-detail-body"), "storyloom://models/search/org%2Frepo"],
      [q("#runners .setting"), "storyloom://models/runners/llama.cpp"],
      [h.el("button", { data: { view: "help" } }), "storyloom://help"],
      [h.el("button", { data: { panel: "downloads" } }), "storyloom://models/downloads"],
      [q("#settings-categories .rail-link"), "storyloom://settings/model"],
      [h.el("button", { data: { topic: "chats" } }), "storyloom://help/chats"],
      [h.el("button", { data: { section: "x" } }), "storyloom://help/models/x"],
      [article.querySelector("h1"), "storyloom://help/models"],
      [article.querySelector("h2"), "storyloom://help/models/image-parts"],
      [h.$("bank-b1"), "storyloom://memory/b1"],
      [row("delete-bank-fact-f1"), "storyloom://memory/b1/facts/f1"],
      [row("delete-bank-summary-s1"), "storyloom://memory/b1/summaries/s1"],
      [row("response-style-0"), "storyloom://settings/responses/sms_style"],
      [h.$("response-style-0"), "storyloom://settings/responses/sms_style"],
      [row("theme"), "storyloom://settings/appearance/theme"],
      [h.$("settings-group-appearance"), "storyloom://settings/appearance/theme"],
      [h.add(h.$("settings-group-search"), "div", "empty-row"), null],
      [h.$("profile-tab-writing"), "storyloom://profiles/p1/writing"],
      [row("profile-story"), "storyloom://profiles/p1/personality/story"],
      [h.$("gallery-grid"), "storyloom://profiles/p1/gallery/all_media"],
      [h.add(h.$("profile-main"), "div", "blank"), null],
      [row("chat-style"), "storyloom://chats/c1/settings/conversation_style"],
      [h.add(h.$("chat-settings"), "div", "blank2"), null],
      [row("setup-top-k"), "storyloom://models/setups/conversation/top_k"],
      [h.add(h.$("model-config"), "div", "blank3"), null],
      [h.$("provider-item-venice"), "storyloom://models/providers/venice"],
      [row("device"), "storyloom://models/providers/device"],
      [h.add(h.$("providers-panel"), "div", "blank4"), null],
      [h.$("hardware-panel"), null],
    ];
    for (const [host, expected] of checks) assert.equal(h.nav.linkFor(host), expected, expected);
  });

  test("copies links from context menus", async () => {
    const h = harness();
    const targets = contextTargets(h.doc, { linkFor: h.nav.linkFor, copyLink: h.nav.copyLink, currentChat: () => "c1" });
    const found = findContextTarget(h.doc, targets, h.$("profile-tab-writing"), en);
    assert.equal(found.actions[0].label, en.linkCopy);
    assert.equal(found.target.name(found.host, en), "");
    await found.actions[0].run();
    assert.equal(h.doc.copied, "storyloom://profiles/p1/writing");
    assert.equal(h.notices.at(-1), en.linkCopied);
    assert.ok(!targets.at(-2).actions(h.add(h.doc.body, "div", "x", { className: "setting" }), en).length);
  });

  test("falls back when the clipboard is unavailable", async () => {
    const { doc } = fakeDom();
    const win = { navigator: {} };
    doc.execCommand = () => true;
    assert.equal(await copyText(doc, win, "a"), true);
    doc.execCommand = () => false;
    await assert.rejects(copyText(doc, win, "a"), /clipboard/);
  });

  test("accepts pasted, typed, clicked, and address-bar links", async () => {
    const h = harness();
    const settle = () => new Promise((resolve) => setImmediate(resolve));
    assert.equal(h.$("open-links-label").textContent, "Links");
    assert.equal(await h.nav.start(), false);
    h.doc.defaultView.location.hash = "#/settings/appearance/theme";
    assert.equal(await h.nav.start(), true);
    h.doc.defaultView.location.hash = "#/profiles/p1";
    await h.doc.defaultView.fire("hashchange");
    await settle();
    assert.equal(h.$("view-profiles").hidden, false);
    h.doc.defaultView.location.hash = "#other";
    await h.doc.defaultView.fire("hashchange");

    await h.$("open-links").fire("click");
    assert.ok(h.dialog.open);
    assert.equal(h.input.value, "storyloom://profiles/p1/writing");
    h.nav.showDialog();
    h.input.value = "what";
    await h.input.fire("keydown", { key: "a" });
    await h.input.fire("keydown", { key: "Enter" });
    assert.equal(h.$("link-dialog-error").textContent, en.linkInvalid);
    await h.input.fire("input");
    assert.ok(h.$("link-dialog-error").hidden);
    await h.$("link-copy").fire("click");
    await settle();
    assert.equal(h.doc.copied, "what");
    h.input.value = "memory/b1";
    await h.$("link-copy").fire("click");
    await settle();
    assert.equal(h.doc.copied, "storyloom://memory/b1");
    await h.$("link-go").fire("click");
    await settle();
    assert.ok(!h.dialog.open);
    assert.equal(h.$("view-memory").hidden, false);

    await h.doc.fire("keydown", { key: "l" });
    assert.ok(!h.dialog.open);
    await h.doc.fire("keydown", { key: "k", ctrlKey: true });
    assert.ok(!h.dialog.open);
    await h.doc.fire("keydown", { key: "L", ctrlKey: true });
    assert.ok(h.dialog.open);
    await h.$("link-close").fire("click");
    assert.ok(!h.dialog.open);
    h.nav.showDialog();
    await h.dialog.querySelector(".help-link").fire("click");
    assert.ok(!h.dialog.open);

    const anchor = h.el("a", { attrs: { href: "storyloom://help/models" } });
    h.doc.body.append(anchor);
    assert.ok((await h.doc.fire("click", { target: anchor })).defaultPrevented);
    await settle();
    assert.equal(h.$("view-help").hidden, false);
    const other = h.el("a", { attrs: { href: "advanced-settings.md" } });
    assert.ok(!(await h.doc.fire("click", { target: other })).defaultPrevented);
    assert.ok(!(await h.doc.fire("click", { target: {} })).defaultPrevented);

    const paste = (target, text) => h.doc.fire("paste", { target, clipboardData: { getData: () => text } });
    assert.ok(!(await paste(h.input, "storyloom://chats/c1")).defaultPrevented);
    assert.ok(!(await paste(h.doc.body, "hello")).defaultPrevented);
    assert.ok(!(await h.doc.fire("paste", { target: h.doc.body })).defaultPrevented);
    assert.ok((await paste(h.doc.body, "storyloom://chats/c1")).defaultPrevented);
    await settle();
    assert.equal(h.$("view-chats").hidden, false);

    h.doc.defaultView.navigator = {};
    await h.$("link-copy").fire("click");
    await settle();
    assert.match(h.notices.at(-1), /clipboard/);

    const mac = harness({ isMac: true });
    assert.match(mac.$("open-links").title, /⌘L/);
    await mac.doc.fire("keydown", { key: "l", metaKey: true });
    assert.ok(mac.dialog.open);
  });
});
