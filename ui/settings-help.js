import { PROTECTIONS } from "./protections.js";
import { escapeHtml, helpLanguage } from "./help.js";
import { fill, stringsFor } from "./i18n.js";
import { CATALOG, namespaceFor } from "./locale-catalog.js";

// Each control is [control id, label, Help section]. The label is a key in the
// app catalog, and the explanations catalog holds the usage help for it.
export const EXPLAINED_SETTINGS = {
  search: { section: "web-search", label: "webSearch", controls: [
    ["web-search-switch", "webSearchEnabled"],
    ["duckduckgo-search-switch", "duckDuckGoSearch", "duckduckgo-search"],
    ["brave-search-switch", "braveSearch", "brave-search"],
    ["brave-api-key", "braveSearchKey", "brave-search"],
  ] },
  appearance: { section: "appearance", label: "appearance", controls: [
    ["theme", "theme"], ["language", "language", "language"],
  ] },
  conversation: { section: "conversation", label: "conversation", controls: [
    ["settings-style", "conversationStyle"], ["settings-scenes", "sceneDescriptions"],
    ["settings-media", "mediaFrequency"], ["settings-art-style", "artStyle"],
  ] },
  responses: { section: "response-types", label: "responseSettings", controls: [
    ["response-format", "responseType"], ["response-length", "responseLength"],
    ["response-style-0", "responseStyle"], ["response-0-short", "responseTargets"],
  ] },
  model: { section: "model-defaults", label: "categoryModelDefaults", controls: [
    ["default-context", "contextLength"], ["default-temperature", "temperature"], ["default-top-p", "topP"],
    ["default-top-k", "topK"], ["default-tokens", "maxTokens"],
  ] },
  memory: { section: "memory-instructions", label: "categoryMemoryInstructions", controls: [
    ["memory-instructions", "memoryInstructionsHeading"],
  ] },
  mcp: { section: "mcp-access", label: "mcpTitle", controls: [
    ["mcp-switch", "mcpAccess"], ["mcp-url", "mcpAddress", "mcp-connection"],
    ["mcp-header", "mcpHeader", "mcp-connection"], ["mcp-client", "mcpSetup", "mcp-connection"],
  ] },
  safety: { section: "image-safety-rules", label: "categorySafety",
    controls: PROTECTIONS.map(({ id, label }) => [id, label]) },
  advanced: { section: "advanced", label: "categoryAdvanced", controls: [
    ["advanced-json", "advanced"], ["advanced-doc-link", "advancedDoc"], ["format-settings", "formatJson"],
    ["helper-debug-switch", "helperDebug", "helper-debug"],
  ] },
};

// Other parts of the page that belong to one explained control.
const ALIASES = [
  [/^response-style-\d+$/, "response-style-0"],
  [/^response-\d+-/, "response-0-short"],
  [/^helper-debug-area$/, "helper-debug-switch"],
  [/^conversation-pick-/, "conversation-choices"],
  [/^conversation-field-/, "conversation-method"],
  [/^conversation-use-manual$/, "conversation-manual"],
  [/^setup-context-row$/, "setup-context"],
  [/^(pause|stop|resume|cancel)-download$/, "download-model"],
  [/^search$/, "search-query"],
  [/^search-download$/, "search-option"],
  [/^provider-item-/, "provider-list"],
  [/^provider-add-button$/, "provider-add"],
  [/^provider-type-/, "provider-types"],
  [/^conversation-open-provider$/, "conversation-manage-providers"],
];

const ROWS = ["setting", "field", "conversation-search", "conversation-sign-in", "setup-help-row", "search-field", "group-top"];
const TOPIC_LABELS = { settings: "settings", models: "models", "model-setups": "setups", downloads: "downloadsLabel", search: "searchLabel" };

export const explanations = (locale) => namespaceFor(locale, "explanations");

export const SETTINGS_HELP_COPY = Object.fromEntries(CATALOG.locales.map((locale) => [locale, explanations(locale).column]));

export function controlShown(node, stage) {
  if (!node) return false;
  for (let at = node; at && at.id !== stage; at = at.parentElement) {
    if (at.hidden) return false;
  }
  return true;
}

export function settingsHelp(language, category, find = () => ({})) {
  const page = EXPLAINED_SETTINGS[category];
  const locale = helpLanguage(language);
  const copy = stringsFor(locale);
  const text = explanations(locale).settings[category];
  const stage = `settings-group-${category}`;
  const entries = page.controls.filter(([id]) => controlShown(find(id), stage)).map(([id, label, section]) => ({
    id, label: copy[label], text: text[label], topic: "settings", section: section || page.section,
  }));
  entries.push({ id: "save-settings", label: copy.saveSettings, text: explanations(locale).column.save, topic: "settings", section: "how-to-use" });
  return { key: category, stage: "settings-stage", title: copy[page.label], intro: text.page, topic: "settings", section: page.section, entries };
}

function entryMarkup(entry, active) {
  return `<section class="settings-help-entry${active ? " active" : ""}" data-help-control="${escapeHtml(entry.id)}"` +
    `${active ? ' aria-current="true"' : ""}><h3>${escapeHtml(entry.label)}</h3><p>${escapeHtml(entry.text)}</p></section>`;
}

function alias(id) {
  const slider = /^(.+)-slider$/.exec(id);
  if (slider) return slider[1];
  return ALIASES.find(([pattern]) => pattern.test(id))?.[1] || id;
}

const isRow = (node) => ROWS.some((name) => String(node.className || "").split(/\s+/).includes(name));

// The contextual help column on the right of a screen.
function createHelpColumn(find, prefix) {
  let state = null;
  let active = "";
  let drawn = "";

  function draw() {
    const { locale, help } = state;
    const current = help.entries.find((entry) => entry.id === active) || help.entries[0];
    active = current?.id || "";
    const next = JSON.stringify([locale, help, active]);
    if (next === drawn) return;
    drawn = next;
    const text = explanations(locale).column;
    const copy = stringsFor(locale);
    find(prefix).lang = locale;
    find(`${prefix}-heading`).textContent = text.title;
    find(`${prefix}-splitter`).setAttribute("aria-label", text.resize);
    const link = find(`${prefix}-link`);
    const target = current || help;
    link.setAttribute("data-help-topic", target.topic);
    link.setAttribute("data-help-section", target.section);
    const name = fill(copy.helpOpenTopic, { topic: copy[TOPIC_LABELS[target.topic]] });
    link.setAttribute("aria-label", name);
    link.setAttribute("title", name);
    const list = find(`${prefix}-list`);
    const top = list.scrollTop;
    list.innerHTML = `<section class="settings-help-page"><h3>${escapeHtml(help.title)}</h3><p>${escapeHtml(help.intro)}</p></section>` +
      (current ? entryMarkup(current, true) : "") +
      help.entries.filter((entry) => entry !== current).map((entry) => entryMarkup(entry, false)).join("");
    list.scrollTop = top;
  }

  function entryFor(target) {
    const ids = new Set(state.help.entries.map((entry) => entry.id));
    const stage = find(state.help.stage);
    for (let node = target; node && node !== stage; node = node.parentElement) {
      if (node.id && ids.has(alias(node.id))) return alias(node.id);
      if (isRow(node)) {
        const inside = state.help.entries.find((entry) => node.contains(find(entry.id)));
        if (inside) return inside.id;
      }
    }
    return "";
  }

  function choose(id) {
    if (!id || id === active) return;
    active = id;
    find(`${prefix}-list`).scrollTop = 0;
    draw();
  }

  function follow(event) {
    if (!state) return;
    choose(entryFor(event.target));
  }

  function scrolled(event) {
    const view = event.target;
    if (!state || !String(view.className || "").split(/\s+/).includes("panel-view")) return;
    const box = view.getBoundingClientRect();
    const visible = (entry) => {
      const rect = find(entry.id).getBoundingClientRect();
      return rect.bottom > box.top && rect.top < box.bottom;
    };
    const current = state.help.entries.find((entry) => entry.id === active);
    if (current && view.contains(find(current.id)) && visible(current)) return;
    choose(state.help.entries.find((entry) => view.contains(find(entry.id)) && visible(entry))?.id);
  }

  return {
    show(locale, read) {
      const help = read();
      if (state?.help.key !== help.key) {
        active = "";
        find(`${prefix}-list`).scrollTop = 0;
      }
      state = { locale, read, help };
      draw();
    },
    refresh() {
      if (!state) return;
      state.help = state.read();
      draw();
    },
    bind(stages, Observer = globalThis.MutationObserver) {
      const observer = new Observer(() => this.refresh());
      for (const id of stages) {
        const stage = find(id);
        for (const type of ["focusin", "pointerover", "click"]) stage.addEventListener(type, follow);
        stage.addEventListener("scroll", scrolled, true);
        observer.observe(stage, { subtree: true, childList: true, attributes: true, attributeFilter: ["hidden"] });
      }
    },
  };
}

const columns = new WeakMap();

export function helpColumn(find, prefix) {
  if (!columns.has(find)) columns.set(find, {});
  const owned = columns.get(find);
  owned[prefix] ??= createHelpColumn(find, prefix);
  return owned[prefix];
}

export function renderSettingsHelp(find, category) {
  const locale = helpLanguage(find("settings-help").lang);
  find("settings-page-help").setAttribute("data-help-section", EXPLAINED_SETTINGS[category].section);
  helpColumn(find, "settings-help").show(locale, () => settingsHelp(locale, category, find));
}
