import { fill } from "./i18n.js";
import { HELP_TOPICS, helpHeadings } from "./help.js";
import { setIconButton } from "./icons.js";
import { CHAT_SECTIONS, LOCAL_PROVIDER_FIELDS, MEMORY_SECTIONS, MODEL_SECTIONS, NETWORK_PROVIDER_FIELDS, PROFILE_SECTIONS, SETTINGS_PAGES, SETUP_FIELDS, TOOL_SECTIONS } from "./link-catalog.js";
import { appLink, fieldNamed, keyName, linkFromLocation, parseLink } from "./links.js";
import { MODEL_TOOLS, modelMatchesType } from "./model-view.js";
import { SCREENS } from "./screens.js";

export const HIGHLIGHT_MS = 2400;
const FOCUSABLE = "input:not(:disabled), select:not(:disabled), textarea:not(:disabled), button:not(:disabled)";

function isVisible(node) {
  for (let at = node; at; at = at.parentElement) if (at.hidden) return false;
  return true;
}

function usable(control) {
  return control && isVisible(control) && control.type !== "hidden" && control.type !== "file";
}

function rowOf(node) {
  if (node.matches(".memory-item, .gallery-card, .section, .tab-panel")) return node;
  return node.closest(".setting, .field") || node;
}

function withData(root, selector, key, value) {
  return [...root.querySelectorAll(selector)].find((node) => node.dataset[key] === String(value)) || null;
}

function focusTarget(node, row) {
  if (node.matches(FOCUSABLE) && usable(node)) return node;
  if (node.matches("h1, h2, h3, .screen-header, .tab-panel, .section, .memory-item, .stage, .side-panel")) return node;
  const inside = [...row.querySelectorAll(FOCUSABLE)].find((control) => usable(control) && !control.matches(".help-link") && !control.id.endsWith("-help"));
  return inside || node;
}

export function createHighlighter(doc, win, duration = HIGHLIGHT_MS) {
  let current = null;
  let timer = 0;
  function clear() {
    win.clearTimeout(timer);
    current?.classList.remove("link-highlight");
    current = null;
  }
  function show(node, finder) {
    clear();
    const row = rowOf(node);
    current = row;
    row.classList.add("link-highlight");
    const target = focusTarget(node, row);
    if (!target.matches(FOCUSABLE) && target.getAttribute("tabindex") === null) target.setAttribute("tabindex", "-1");
    row.scrollIntoView?.({ block: node.matches("h1, h2, h3") ? "start" : "center" });
    target.focus?.({ preventScroll: true });
    if (finder) {
      // A late render can replace the row, so move the highlight onto its replacement.
      win.setTimeout(() => {
        if (current !== row || row.isConnected) return;
        const next = finder();
        if (!next) return;
        show(next);
      }, 300);
    }
    timer = win.setTimeout(clear, duration);
    return row;
  }
  return { show, clear };
}

export async function copyText(doc, win, text) {
  try {
    await win.navigator.clipboard.writeText(text);
    return true;
  } catch (_err) {
    const area = doc.createElement("textarea");
    area.value = text;
    doc.body.append(area);
    area.select();
    const copied = Boolean(doc.execCommand?.("copy"));
    area.remove();
    if (!copied) throw new Error("clipboard unavailable");
    return true;
  }
}

// `app` opens the app's own screens. This module decides which part a link names and highlights it.
export function createLinkNavigator({ doc, win, app, copy, notify, isMac = false }) {
  const $ = (id) => doc.getElementById(id);
  const highlighter = createHighlighter(doc, win);
  let token = 0;

  const header = (id) => $(id).querySelector(".screen-header") || $(id);
  const missing = () => ({ error: "linkMissing" });
  const at = (node, finder) => ({ node, finder });
  const within = (node, fallback, finder) => (node && isVisible(node)
    ? at(node, finder)
    : { node: fallback, error: "linkUnavailable" });

  async function lookup(list, test) {
    const find = () => (app.state()[list] || []).find(test);
    if (find()) return find();
    await app.refresh();
    return find() || null;
  }

  function field(section, name) {
    const found = fieldNamed(section.fields, name);
    if (!found) return missing();
    const fallback = $(section.element);
    return within($(found[1]), isVisible(fallback) ? fallback : header(fallback.closest(".screen").id));
  }

  async function profileRoute([id, name, sub, item]) {
    if (!id) {
      app.show("profiles");
      return at(header("view-profiles"));
    }
    if (id === "new" && !name) {
      app.show("profiles");
      app.newProfile();
      return at($("profile-name"));
    }
    const profile = await lookup("profiles", (entry) => entry.id === id);
    if (!profile) return missing();
    if (name === "gallery" && sub === "item") return galleryRoute([id, item]);
    const key = keyName(name);
    const section = Object.hasOwn(PROFILE_SECTIONS, key) ? PROFILE_SECTIONS[key] : null;
    if (name && !section) return missing();
    app.show("profiles");
    await app.openProfile(profile);
    if (!section) return at(header("profile-main"));
    if (section.tab) app.showTab(section.tab);
    return sub ? field(section, sub) : at($(section.element));
  }

  async function galleryRoute([profileId, itemId]) {
    if (!profileId) {
      const open = app.state().profileId;
      return profileRoute(open ? [open, "gallery"] : []);
    }
    const profile = await lookup("profiles", (entry) => entry.id === profileId);
    if (!profile) return missing();
    app.show("profiles");
    await app.openProfile(profile);
    app.showTab("gallery");
    if (!itemId) return at($("profile-panel-gallery"));
    const finder = () => withData($("gallery-grid"), ".gallery-card", "referenceId", itemId);
    if (!finder()) return { ...at($("profile-panel-gallery")), error: "linkMissing" };
    app.selectGalleryItem(itemId);
    return at(finder(), finder);
  }

  // The setup assistant opens in its floating panel, which has only the messages and the composer.
  function assistantRoute(name, key, sub) {
    const panel = $("assistant-panel");
    if (!name) return at(panel);
    if (key === "message") {
      const finder = () => withData($("assistant-messages"), ".message-block", "messageId", sub);
      return finder() ? at(finder(), finder) : { ...at(panel), error: "linkMissing" };
    }
    if (key === "composer") {
      const found = sub ? fieldNamed(CHAT_SECTIONS.composer.fields, sub) : null;
      if (sub && !found) return missing();
      if (!found) return at($("assistant-composer"));
      return found[0] === "speech" ? at($("assistant-speech")) : { ...at($("assistant-composer")), error: "linkUnavailable" };
    }
    if (key === "settings" && fieldNamed(CHAT_SECTIONS.settings.fields, sub)?.[0] === "name") return at($("assistant-rename"));
    return { ...at(panel), error: "linkUnavailable" };
  }

  async function chatRoute([id, name, sub]) {
    if (!id) {
      app.show("chats");
      return at(header("view-chats"));
    }
    if (id === "new" && !name) {
      app.newChat();
      return within($("new-chat-form"), $("profile-main"));
    }
    const chat = await lookup("chats", (entry) => entry.id === id);
    if (!chat) return missing();
    const key = keyName(name);
    const section = Object.hasOwn(CHAT_SECTIONS, key) ? CHAT_SECTIONS[key] : null;
    if (name && !section && !(key === "message" && sub)) return missing();
    await app.openChat(chat);
    if (chat.helper) return assistantRoute(name, key, sub);
    if (!name) return at(header("view-chats"));
    if (!section) {
      const finder = () => withData($("messages"), ".message-block", "messageId", sub);
      return finder() ? at(finder(), finder) : { ...at(header("view-chats")), error: "linkMissing" };
    }
    app.revealChat(key);
    return sub ? field(section, sub) : within($(section.element), header("view-chats"));
  }

  async function memoryRoute([id, name, sub]) {
    if (!id) {
      await app.openBank(app.state().bankId);
      return at(header("memory-main"));
    }
    const bank = await lookup("banks", (entry) => entry.id === id);
    if (!bank) return missing();
    const key = keyName(name);
    const section = Object.hasOwn(MEMORY_SECTIONS, key) ? MEMORY_SECTIONS[key] : null;
    if (name && (!section || (sub && !section.item))) return missing();
    await app.openBank(bank.id);
    if (!section) return at(header("memory-main"));
    if (key === "name") app.renameBank();
    if (!sub) return at($(section.element));
    const finder = () => $(`${section.item}${sub}`)?.closest(".memory-item") || null;
    return finder() ? at(finder(), finder) : { ...at($(section.element)), error: "linkMissing" };
  }

  async function setupRoute(type, name, modelId) {
    const available = app.modelTypes();
    const wanted = keyName(type);
    if (!available.includes(wanted)) {
      if (wanted !== "image_recognition") return missing();
      await app.openSetupType("conversation");
      return { ...at(header("model-panel")), error: "linkUnavailable" };
    }
    const found = name ? fieldNamed(SETUP_FIELDS, name) : null;
    if (name && !found) return missing();
    await app.openSetupType(wanted, modelId);
    if (!found) return at(modelId ? $("model-config") : header("model-panel"));
    const picker = found[0] === "model_id" && (wanted === "conversation" || $("setup-model-field")?.hidden);
    const target = $(picker ? "conversation-models" : found[1]);
    if (target && !isVisible(target)) {
      const step = guidedStep(wanted);
      if (step) return { ...at(step), error: "linkUnavailable" };
    }
    return within(target, header("model-panel"));
  }

  // The guided Conversation setup opens its steps in order, so a link past them lands on the open step.
  function guidedStep(type) {
    if ($("conversation-model-step")?.hidden) return $("setup-source");
    const waiting = type === "conversation" ? $("conversation-details-step")?.hidden : $("setup-model-field")?.hidden;
    return waiting ? $("conversation-models") : null;
  }

  async function toolRoute(tool, sub) {
    const found = sub ? fieldNamed(TOOL_SECTIONS[tool], sub) : null;
    await app.openTool(tool);
    const panel = $(`${tool}-panel`);
    if (!sub) return at(header(panel.id));
    if (tool === "providers") {
      const local = found && (LOCAL_PROVIDER_FIELDS.includes(found) || found[1].startsWith("local-"));
      if (found) {
        if (local) await app.openProvider("local");
        if (NETWORK_PROVIDER_FIELDS.includes(found)) await app.openProvider("network");
        return within($(found[1]), header(panel.id));
      }
      if (!await app.openProvider(sub)) return { ...at(header(panel.id)), error: "linkMissing" };
      const finder = () => $(`provider-item-${sub}`);
      return at(finder(), finder);
    }
    if (found) return at($(found[1]));
    if (tool === "search") {
      await app.openSearchHit(sub);
      return app.state().searchHit === sub ? at($("search-detail")) : { ...at(header(panel.id)), error: "linkMissing" };
    }
    const finder = tool === "runners"
      ? () => withData($("runners"), ".setting", "runnerId", sub)
      : () => withData($("download-list"), ".download-row", "downloadId", sub) || withData(panel, ".model-file-row", "modelId", sub);
    if (tool === "hardware") return missing();
    return finder() ? at(finder(), finder) : { ...at(header(panel.id)), error: "linkMissing" };
  }

  async function modelRoute([id, name, sub]) {
    if (!id) {
      app.show("models");
      return at(header("model-panel"));
    }
    if (id === "setups") return setupRoute(name || app.state().modelType, sub);
    if (MODEL_TOOLS.includes(id)) return toolRoute(id, name);
    const model = await lookup("models", (entry) => entry.spec.id === id);
    if (!model) return missing();
    const key = keyName(name);
    const section = Object.hasOwn(MODEL_SECTIONS, key) ? MODEL_SECTIONS[key] : null;
    if (name && (!section || (sub && key !== "parts" && key !== "setup"))) return missing();
    if (key === "setup") {
      const state = app.state();
      const types = app.modelTypes().filter((type) => modelMatchesType(model, type));
      const type = types.find((candidate) => state.settings[`${candidate}_model_id`] === id) || types[0];
      if (!type) return missing();
      return setupRoute(type, sub, id);
    }
    await app.openModel(id);
    if (!section) return at(header("model-panel"));
    if (!sub) return within($(section.element), header("model-panel"));
    const role = keyName(sub);
    const finder = () => withData($("image-parts-list"), ".image-part", "partRole", role);
    if (!isVisible($("image-parts"))) return { ...at(header("model-panel")), error: "linkUnavailable" };
    return finder() ? at(finder(), finder) : { ...at($("image-parts")), error: "linkMissing" };
  }

  async function settingsRoute([page, name]) {
    const key = keyName(page);
    const moved = name ? fieldNamed(LOCAL_PROVIDER_FIELDS, name) : null;
    if (moved && ["appearance", "model", "runtime", "local"].includes(key)) return toolRoute("providers", moved[0]);
    if (key === "runtime" || key === "local") return toolRoute("providers", key === "runtime" ? "runtime" : "local_defaults");
    if (key === "network") {
      const field = name ? fieldNamed(NETWORK_PROVIDER_FIELDS, name) : null;
      if (name && !field) return { ...await toolRoute("providers", "network"), error: "linkMissing" };
      return toolRoute("providers", field ? field[0] : "network");
    }
    if (page && !Object.hasOwn(SETTINGS_PAGES, key)) return missing();
    app.show("settings");
    if (!page) return at($("settings-header"));
    await app.openSettings(key);
    const group = $(`settings-group-${key}`);
    if (!name) return at(group);
    const found = fieldNamed(SETTINGS_PAGES[key].fields, name);
    if (found) return within($(found[1]), $(SETTINGS_PAGES[key].fields[0][1]));
    const wanted = keyName(name);
    if (key === "responses") {
      const finder = () => [...group.querySelectorAll("[data-link-key]")].find((node) => node.getAttribute("data-link-key") === wanted) || null;
      if (finder()) return at(finder(), finder);
    }
    if (key === "advanced") {
      const area = $("advanced-json");
      const start = String(area.value || "").indexOf(`"${wanted}"`);
      if (start >= 0) return { ...at(area), select: [start, start + wanted.length + 2] };
    }
    return { ...at(group), error: "linkMissing" };
  }

  async function helpRoute([topic, section]) {
    if (!topic) {
      await app.openHelp(app.state().helpTopic, "");
      return at($("help-article"));
    }
    if (!HELP_TOPICS.some((entry) => entry.id === topic)) return missing();
    const headings = helpHeadings(await app.helpMarkdown(topic));
    const heading = headings.find((entry) => entry.id === section);
    await app.openHelp(topic, heading ? section : "");
    const article = $("help-article");
    const finder = () => [...article.querySelectorAll("h1, h2, h3")]
      .find((node) => node.id === (heading || headings[0])?.id) || article;
    return { ...at(finder(), finder), error: section && !heading ? "linkMissing" : undefined };
  }

  const routes = {
    chats: chatRoute, profiles: profileRoute, gallery: galleryRoute, memory: memoryRoute,
    models: modelRoute, settings: settingsRoute, help: helpRoute,
  };

  async function open(input, loose = false) {
    const parts = parseLink(input, loose);
    if (!parts) {
      notify(copy().linkInvalid);
      return false;
    }
    const mine = ++token;
    app.dismiss();
    try {
      const result = await routes[parts[0]](parts.slice(1));
      if (mine !== token) return false;
      if (result.node) highlighter.show(result.node, result.finder);
      if (result.select) {
        result.node.setSelectionRange?.(...result.select);
        const lines = String(result.node.value).slice(0, result.select[0]).split("\n").length - 1;
        result.node.scrollTop = lines * 20;
      }
      if (result.error) notify(copy()[result.error]);
      return !result.error;
    } catch (err) {
      notify(String(err?.message || err));
      return false;
    }
  }

  function current() {
    const state = app.state();
    const screen = SCREENS.find((name) => !$(`view-${name}`).hidden) || "chats";
    const parts = {
      chats: () => [state.chatId],
      profiles: () => {
        if (!state.profileId) return [];
        return [state.profileId, doc.querySelector("#profile-tabs .tab.active")?.dataset.tab];
      },
      memory: () => [state.bankId],
      models: () => {
        if (state.modelPanel === "providers") return ["providers", state.providerId];
        if (MODEL_TOOLS.includes(state.modelPanel)) return [state.modelPanel, state.modelPanel === "search" ? state.searchHit : ""];
        return state.detailMode === "file" ? [state.modelId] : ["setups", state.modelType];
      },
      settings: () => [doc.querySelector("#settings-categories .rail-link.active")?.dataset.category],
      help: () => [state.helpTopic, state.helpSection],
    }[screen]();
    return appLink(screen, ...parts.filter(Boolean));
  }

  function controlIn(host, fields) {
    const controls = [host, ...host.querySelectorAll("input, select, textarea, button")];
    const ids = new Set(controls.map((control) => control.id).filter(Boolean));
    return fields.find(([, element]) => ids.has(element) || (isGroup(element) && $(element)?.contains?.(host))) || null;
  }

  function isGroup(element) {
    return ["gallery-reference-group", "gallery-all-group", "network-found", "network-allowed", "network-jobs", "image-parts", "setup-source", "setup-recognition", "provider-types"].includes(element);
  }

  // The link that names the element under a context menu.
  function linkFor(host) {
    const state = app.state();
    const data = host.dataset || {};
    if (data.chatId) return appLink("chats", data.chatId);
    if (data.messageId && data.assistantChat) return appLink("chats", data.assistantChat, "message", data.messageId);
    if (data.messageId && state.chatId) return appLink("chats", state.chatId, "message", data.messageId);
    if (host.matches("#profile-list .list-item")) return appLink("profiles", data.itemId);
    if (data.referenceId && data.profileId) return appLink("gallery", data.profileId, data.referenceId);
    if (data.modelType) return appLink("models", "setups", data.modelType);
    if (data.partRole && data.modelId) return appLink("models", data.modelId, "parts", data.partRole);
    if (data.modelId) return appLink("models", data.modelId);
    if (data.downloadId) return appLink("models", "downloads", data.downloadId);
    if (data.repo) return appLink("models", "search", data.repo);
    if (host.id === "search-detail-body" && state.searchHit) return appLink("models", "search", state.searchHit);
    if (data.provider) return appLink("models", "providers", data.provider);
    if (data.runnerId) return appLink("models", "runners", data.runnerId);
    if (data.view) return appLink(data.view);
    if (data.panel) return appLink("models", data.panel);
    if (data.category) return appLink("settings", data.category);
    if (data.topic) return appLink("help", data.topic);
    if (data.section) return appLink("help", state.helpTopic, data.section);
    if (host.matches("#help-article h1, #help-article h2, #help-article h3")) {
      return host.tagName === "H1" ? appLink("help", state.helpTopic) : appLink("help", state.helpTopic, host.id);
    }
    if (host.matches("#bank-list .list-item")) return appLink("memory", host.id.slice(5));
    const memory = host.querySelector?.('[id^="delete-bank-"]');
    if (memory && state.bankId) {
      const [, kind, id] = /^delete-bank-(fact|summary)-(.+)$/.exec(memory.id);
      return appLink("memory", state.bankId, kind === "fact" ? "facts" : "summaries", id);
    }
    const page = host.closest('[id^="settings-group-"]');
    if (page) {
      const name = page.id.slice("settings-group-".length);
      const dynamic = host.querySelector("[data-link-key]") || (host.getAttribute("data-link-key") ? host : null);
      if (dynamic) return appLink("settings", name, dynamic.getAttribute("data-link-key"));
      const found = controlIn(host, SETTINGS_PAGES[name].fields);
      return found ? appLink("settings", name, found[0]) : null;
    }
    if (state.profileId && host.closest("#view-profiles")) {
      if (data.tab) return appLink("profiles", state.profileId, data.tab);
      for (const [name, section] of Object.entries(PROFILE_SECTIONS)) {
        const found = controlIn(host, section.fields);
        if (found) return appLink("profiles", state.profileId, name, found[0]);
      }
    }
    if (state.chatId && host.closest("#chat-settings")) {
      const found = controlIn(host, CHAT_SECTIONS.settings.fields);
      if (found) return appLink("chats", state.chatId, "settings", found[0]);
    }
    if (host.closest("#model-config")) {
      if (host.closest("#conversation-models")) return appLink("models", "setups", state.modelType, "model_id");
      const found = controlIn(host, SETUP_FIELDS);
      if (found) return appLink("models", "setups", state.modelType, found[0]);
    }
    if (host.closest("#providers-panel")) {
      const found = controlIn(host, TOOL_SECTIONS.providers);
      if (found) return appLink("models", "providers", found[0]);
    }
    return null;
  }

  async function copyLink(link) {
    await copyText(doc, win, link);
    notify(copy().linkCopied);
  }

  const dialog = $("link-dialog");
  const input = $("link-input");
  const error = $("link-dialog-error");

  function translate() {
    const text = copy();
    $("open-links-label").textContent = text.links;
    $("open-links").title = fill(text.linkOpenShortcut, { shortcut: isMac ? "⌘L" : "Ctrl+L" });
    $("link-dialog-title").textContent = text.linkTitle;
    $("link-dialog-note").textContent = text.linkNote;
    $("link-input-label").textContent = text.linkField;
    setIconButton($("link-close"), "cancel", text.closeNotice);
    setIconButton($("link-copy"), "copy", text.linkCopy);
    setIconButton($("link-go"), "open", text.linkOpen);
  }

  function showDialog() {
    if (dialog.open) return;
    app.dismiss();
    error.hidden = true;
    input.value = current();
    dialog.showModal();
    input.focus();
    input.select();
  }

  function closeDialog() {
    if (dialog.open) dialog.close();
  }

  function go() {
    const parts = parseLink(input.value, true);
    if (!parts) {
      error.textContent = copy().linkInvalid;
      error.hidden = false;
      input.focus();
      return null;
    }
    closeDialog();
    return open(appLink(...parts));
  }

  $("open-links").addEventListener("click", showDialog);
  $("link-close").addEventListener("click", closeDialog);
  $("link-go").addEventListener("click", go);
  $("link-copy").addEventListener("click", () => {
    const parts = parseLink(input.value, true);
    copyLink(parts ? appLink(...parts) : input.value).catch((err) => notify(String(err.message || err)));
  });
  dialog.querySelector(".help-link").addEventListener("click", closeDialog);
  input.addEventListener("input", () => { error.hidden = true; });
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter") return;
    event.preventDefault();
    go();
  });

  doc.addEventListener("click", (event) => {
    const anchor = event.target?.closest?.("a[href]");
    const href = anchor?.getAttribute("data-app-link") || anchor?.getAttribute("href") || "";
    if (!/^(?:storyloom|drph):\/\//i.test(href)) return;
    event.preventDefault();
    open(href);
  });

  doc.addEventListener("keydown", (event) => {
    if (!(isMac ? event.metaKey : event.ctrlKey) || event.shiftKey || event.altKey) return;
    if (String(event.key).toLowerCase() !== "l") return;
    event.preventDefault();
    showDialog();
  });

  doc.addEventListener("paste", (event) => {
    const target = event.target;
    if (target?.isContentEditable || target?.closest?.("input, textarea, select")) return;
    const text = String(event.clipboardData?.getData("text/plain") || "").trim();
    if (!/^(?:storyloom|drph):\/\/\S+$/i.test(text)) return;
    event.preventDefault();
    open(text);
  });

  win.addEventListener("hashchange", () => {
    const link = String(win.location.hash || "");
    if (link.startsWith("#/")) open(link);
  });

  translate();
  return {
    open,
    current,
    linkFor,
    copyLink,
    translate,
    showDialog,
    start: () => {
      const link = linkFromLocation(win.location);
      return link ? open(link, true) : Promise.resolve(false);
    },
  };
}
