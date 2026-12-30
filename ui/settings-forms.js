import { PROTECTIONS } from "./protections.js";
import { behaviorRow, DEFAULT_SAMPLING, defaultField } from "./behavior-fields.js";
import { form } from "./form-controls.js";
import { saveButton } from "./settings-draft.js";

const { action, alert, box, check, heading, help, input, literal, node, note, option, rows, select, setting, snippet, text, textarea } = form;

const tip = (section) => help("settings", section);
// The page header already shows this title and its help, so the heading only names the group.
const page = (name, headingId, title, children) => box(`settings-group-${name}`, "group", [
  text("h3", headingId, title, { class: "visually-hidden" }), children,
], { "aria-labelledby": headingId }, "section");
const toggle = (id, icon, label, { checked = false, ...options } = {}) => setting({ icon, label, kind: "check", control: check(id, { checked }), ...options });
const choice = (id, icon, label, options, extra = {}) => setting({ icon, label, control: select(id, options.map(([value, key]) => option(value, key))), ...extra });
const detail = (id, icon, buttons) => setting({
  icon, kind: "mcp-detail", tag: "div", labelId: `${id}-label`, noteId: `${id}-note`,
  control: snippet(id, `${id}-label`, buttons.map((button) => action(button, undefined, ""))),
});

export const SETTINGS_FORM = [
  page("search", "settings-search-heading", "webSearch", rows(undefined, [
    toggle("web-search-switch", "search", "webSearchEnabled", { note: "webSearchEnabledNote", checked: true }),
    toggle("duckduckgo-search-switch", "search", "duckDuckGoSearch", { note: "duckDuckGoSearchNote", checked: true }),
    box("brave-search-box", "setting-box", [
      toggle("brave-search-switch", "search", "braveSearch", { note: "braveSearchNote" }),
      setting({ icon: "key", label: "braveSearchKey", labelId: "brave-key-label", control: input("brave-api-key", { type: "password", autocomplete: "off", spellcheck: "false" }) }),
    ]),
  ])),
  page("appearance", "settings-appearance-heading", "appearance", rows(undefined, [
    text("h3", undefined, "interfaceGroup", { class:"preference-heading" }),
    choice("theme", "theme", "theme", [["system", "themeSystem"], ["ocean", "themeDark"], ["porcelain", "themeLight"]], { tag:"div", labelId: "appearance-label", note:"themeHint" }),
    choice("ui-spacing", "text", "uiSpacing", [["spaced", "spacingSpaced"], ["normal", "spacingNormal"], ["cozy", "spacingCozy"]], {tag:"div", note:"spacingHint"}),
    choice("toast-position", "bell", "toastPosition", [["bottom-right", "bottomRight"], ["bottom-left", "bottomLeft"], ["top-right", "topRight"], ["top-left", "topLeft"]]),
    setting({ icon: "language", label: "language", control: select("language", [option("system", "followOs")]) }),
    text("h3", undefined, "readingGroup", { class:"preference-heading" }),
    choice("reading-size", "text", "readingSize", [14,16,18,20,22].map(n => [String(n), "size"+n]), {note:"readingNote"}),
    toggle("reading-time", "time", "readingTime", {checked:true, note:"readingTimeNote"}),
  ])),
  page("conversation", "conversation-defaults-heading", "conversationDefaults", rows(undefined, [
    text("h3", undefined, "newChatsGroup", { class:"preference-heading" }),
    choice("settings-style", "text", "conversationStyle", [["short", "styleShort"], ["long", "styleLong"]], { note:"chatStyleHint" }),
    toggle("settings-scenes", "scene", "sceneDescriptions", { checked: true, note:"sceneHint" }),
    text("h3", undefined, "mediaGroup", { class:"preference-heading" }),
    choice("settings-media", "image", "mediaFrequency", [["off", "mediaOff"], ["sometimes", "mediaSometimes"], ["most", "mediaMost"], ["always", "mediaAlways"]], { note: "videoRule", noteId: "settings-video-rule" }),
    setting({ icon: "image", label: "artStyle", note:"artHint", control: input("settings-art-style", { value: "photorealistic" }) }),
  ])),
  page("responses", "response-settings-heading", "responseSettings", [
    note("response-settings-note", "responseNote"),
    box("response-settings", "response-settings"),
    alert("response-settings-error"),
  ]),
  page("model", "model-defaults-heading", "modelDefaultsHeading", rows(undefined, [
    ...Object.entries(DEFAULT_SAMPLING).map(([name, id]) => behaviorRow(id, defaultField(name))),
  ])),
  page("memory", "memory-instructions-heading", "memoryInstructionsHeading", [
    note("memory-instructions-note", "memoryInstructionsNote"),
    textarea("memory-instructions", 8, { "aria-labelledby": "memory-instructions-heading" }),
  ]),
  page("mcp", "mcp-heading", undefined, [
    rows(undefined, toggle("mcp-switch", "link", undefined, { labelId: "mcp-access-label", noteId: "mcp-access-note" })),
    alert("mcp-problem"),
    box("mcp-details", "stack mcp-details", [
      heading("mcp-connection-heading", undefined, tip("mcp-connection"), { className: "section-title" }),
      note("mcp-disclosure"),
      rows(undefined, [
        detail("mcp-url", "link", ["mcp-copy-url"]),
        detail("mcp-header", "key", ["mcp-copy-header", "mcp-new-token"]),
        setting({
          icon: "tools", kind: "mcp-detail", tag: "div", labelId: "mcp-setup-label", noteId: "mcp-setup-note", labelFor: "mcp-client",
          control: [
            select("mcp-client", [
              literal("claude", "Claude Code"),
              literal("codex", "Codex"),
              literal("grok", "Grok Build"),
              literal("other", "", { id: "mcp-client-other" }),
            ]),
            node("span", { id: "mcp-hint", class: "note mcp-hint" }),
            snippet("mcp-setup", "mcp-setup-label", [action("mcp-copy-setup", undefined, "")]),
          ],
        }),
      ]),
    ], { hidden: true }),
  ]),
  page("safety", "settings-safety-heading", "categorySafety", [
    rows(undefined, PROTECTIONS.map(({ id, icon, label }) => toggle(id, icon, label, { checked: true, note: label + "Note" }))),
    note("safety-hint", "safetyHint"),
    heading("provider-grants-title", "providerPermissions", tip("provider-permissions"), { className: "section-title" }),
    note("provider-grants-note", "providerPermissionsNote"),
    box("provider-grants", "stack", [], { "aria-labelledby": "provider-grants-title", "aria-live": "polite" }),
  ]),
  page("advanced", "advanced-heading", "advanced", [
    note("advanced-hint", "advancedHint"),
    note("settings-limits-note", "limitsNote"),
    textarea("advanced-json", 16, { spellcheck: "false", "aria-labelledby": "advanced-heading", "aria-describedby": "advanced-error" }),
    alert("advanced-error"),
    box(undefined, "group-top", [
      text("a", "advanced-doc-link", "advancedDoc", { href: "reference/en-US/advanced-settings.md" }),
      node("button", { id: "format-settings", type: "button" }, node("span", { "data-icon": "format" }), text("span", "format-settings-label", "formatJson")),
    ]),
    rows(undefined, toggle("helper-debug-switch", "tools", "helperDebug", { labelId: "helper-debug-label", note: "helperDebugNote", noteId: "helper-debug-note" })),
    box("helper-debug-area", "stack", [
      heading("helper-debug-heading", "helperDebug", tip("helper-debug"), { className: "section-title" }),
      box("helper-debug", "stack"),
    ], { hidden: true }),
  ]),
];

export const SETTINGS_FOOTER = [saveButton("save-settings", "saveSettings")];
