import { behaviorRow, SETUP_SAMPLING } from "./behavior-fields.js";
import { form } from "./form-controls.js";
import { HUB_SORTS } from "./hub-filters.js";
import { providerPicker } from "./provider-picker.js";
import { saveButton } from "./settings-draft.js";

const {
  action, actions, aria, box, card, check, chip, field, group, help, hint, input, linkNote, literal, node, note,
  option, placeholder, rows, searchField, select, setting, status, text, textButton, textarea,
} = form;

const tip = (section) => help("model-setups", section);
const step = (id, headingId, section, children, hidden = false) => group(id, undefined, children, { headingId, tag: "div", help: tip(section), hidden });
const toggle = (id, icon, label, section, { attrs, ...options } = {}) => setting({ icon, label, kind: "check", tag: "div", help: tip(section), control: check(id, attrs), ...options });
const pick = (id, icon, label, section, control, options = {}) => setting({
  icon, label, labelId: `${id}-label`, noteId: `${id}-default`, tag: "div", help: tip(section), control, ...options,
});
const typed = (type, name, control, id) => pick(`type-${type}-${name}`, "settings", undefined, `${type}-settings`, control(`type-${type}-${name}`), { id });
const prefix = (id) => input(id, { maxlength: 200, spellcheck: "false" });
const behavior = (id, name, section, options = {}) => behaviorRow(id, name, { help: tip(section), ...options });
const typedNumber = (key, id) => behavior(`type-${key.replaceAll("_", "-")}`, key, `${key.split("_")[0]}-settings`, { rowId: id });

function picksCard(id) {
  return card(id, "conversationPicks", [
    note(`${id}-summary`),
    box(`${id}-list`, "conversation-picks-list", [], { role: "list", "aria-labelledby": `${id}-heading` }),
  ], { className: "setup-card conversation-picks", help: tip("conversation-picks"), hidden: true });
}

export const ASSISTANT_MODEL = [select("assistant-model", [], aria("assistantModel"))];

export const MODEL_SETUP_FORM = [
  note("recognition-covered", undefined, { hidden: true }),
  card("setup-choice", "setupChoice", [
    box("conversation-setup", "conversation-setup", [
      step(undefined, "conversation-source-heading", "model-source", rows("setup-source")),
      step("conversation-model-step", "conversation-model-heading", "conversation-model", [
        rows("setup-model-rows", [
          setting({
            id: "setup-model-field", icon: "models", label: "model", labelId: "setup-model-label", help: tip("model-options"),
            control: [select("setup-model-choice", [], { class: "model-picker", "aria-describedby": "model-option-note" })],
          }),
          linkNote("model-option-note", "note", "data-option", true),
        ], { wide: true }),
        rows("conversation-models", [], { wide: true }),
      ]),
      step("conversation-details-step", "conversation-details-heading", "conversation-details", rows("conversation-details"), true),
    ]),
    note("setup-empty", "noTypeModel", { hidden: true }),
  ], { help: tip("setup-layout") }),
  picksCard("conversation-picks"),
  group("recommended-model", undefined, box(undefined, "card recommended-card", [
    node("p", { id: "recommended-name", class: "setting-name" }),
    note("recommended-repo"),
    note("recommended-applies"),
    linkNote("recommended-terms", "license-terms", "data-terms"),
    actions([
      action("install-recommended", "installRecommended", "icon-button primary", { "aria-describedby": "recommended-name recommended-terms" }),
      action("browse-recommended", "findOtherModels"),
    ]),
    status("recommended-result"),
  ]), { tag: "div", headingId: "recommended-heading", help: tip("recommended-models"), hidden: true }),
  card("setup-behavior", "setupBehavior", [
    rows("setup-gpu-rows", setting({
      id: "setup-gpu-field", icon: "models", label: "setupGpu", hidden: true, help: tip("gpu"),
      control: select("setup-gpu", [], { "aria-labelledby": "setup-gpu-label" }),
    }), { wide: true }),
    rows("model-thinking-field", toggle("model-thinking", "text", "modelThinking", "thinking", {
      note: "modelThinkingNote", noteId: "model-thinking-note", attrs: { "aria-describedby": "model-thinking-note" },
    }), { hidden: true }),
    hint("setup-context-row", "setup-context-limit", undefined, tip("context-limit")),
    behavior("setup-context", "context_length", "recommended-context", {
      rowId: "setup-context-field", label: "workingContext", extra: [action("use-recommended-context", "useRecommendedContext", "icon-button quiet")],
    }),
    rows("setup-sampling", [
      ...Object.entries(SETUP_SAMPLING).map(([name, id]) => behavior(id, name, name.replaceAll("_", "-"))),
    ]),
    rows("setup-image", [
      behavior("media-steps", "steps", "image-steps", { rowId: "media-steps-row" }),
      behavior("media-cfg", "cfg", "image-guidance", { rowId: "media-cfg-row" }),
      behavior("media-width", "width", "image-size"),
      behavior("media-height", "height", "image-size"),
      behavior("media-seed", "seed", "image-seed", { rowId: "media-seed-row" }),
      actions(action("media-reset", "useRecommendedContext", "icon-button quiet", { hidden: true })),
    ], { hidden: true }),
    rows("setup-audio", [
      pick("media-language", "language", "speechLanguage", "audio-settings", select("media-language"), { noteId: undefined }),
      pick("speech-model", "mic", "speechModel", "speech-to-text-model", select("speech-model", [], { class: "model-picker", "aria-describedby": "speech-model-note" }), {
        id: "speech-model-row", noteId: "speech-model-note",
      }),
      pick("media-voice", "audio", "audioVoice", "audio-settings", [input("media-voice", { list: "media-voices" }), node("datalist", { id: "media-voices" })], { id: "media-voice-row" }),
      behavior("media-speed", "speed", "audio-settings", { rowId: "media-speed-row" }),
    ], { hidden: true }),
    hint("setup-embedding-row", "embedding-hint", "embeddingHint", tip("embedding-settings"), true),
    rows("setup-embedding-settings", [
      typed("embedding", "query-prefix", prefix),
      typed("embedding", "passage-prefix", prefix),
      typedNumber("embedding_max_length", "embedding-max-length-row"),
      typed("embedding", "pooling", (id) => select(id), "embedding-pooling-row"),
    ], { hidden: true }),
    hint("setup-guard-row", "guard-hint", undefined, tip("guard-settings"), true),
    rows("setup-guard-settings", [
      ...["guard_temperature", "guard_max_tokens", "guard_context_length"].map((key) => typedNumber(key)),
    ], { hidden: true }),
    note("setup-limits-note", "limitsNote"),
  ], { help: tip("setup-layout") }),
  card("setup-duties", "setupDuties", [
    rows("setup-tasks", [
      toggle("setup-summarization", "text", "summarization", "summarization"),
      toggle("setup-extraction", "memory", "memoryExtraction", "memory-extraction"),
      toggle("setup-history", "history", "historyFallback", "history-fallback"),
    ]),
    rows("setup-recognition", [], { wide: true, hidden: true }),
    field("setup-compression-field", "compressionPrompt", textarea("setup-compression", 4), tip("compression-prompt")),
  ], { help: tip("setup-layout") }),
  actions([
    saveButton("save-setup", "saveSetup"),
    action("reindex-embeddings", "reindex", "icon-button primary"),
  ], "setup-actions", "setup-actions"),
];

export const MODEL_FILTERS = [
  ["all", "modelFilterAll"], ["text", "capabilityText"], ["image", "capabilityImage"], ["tools", "capabilityTools"],
  ["image_generation", "capabilityImageGeneration"], ["embedding", "capabilityEmbedding"],
].map(([capability, key]) => chip(key, { class: "chip model-filter", "data-capability": capability, "aria-pressed": String(capability === "all") }));

export const SEARCH_FORM = [
  box(undefined, "row search-row", [
    searchField(input("search-query", { type: "search", "aria-labelledby": "search-label", ...placeholder("conversation.searchType") })),
    action("search", "search", "primary icon-button"),
    providerPicker("search-provider", aria("searchProvider")),
    select("search-format", [option("", "searchBothFormats"), literal("gguf", "GGUF"), literal("mlx", "MLX")], aria("modelFormat")),
    select("search-sort", HUB_SORTS.map(([value, key]) => option(value, key)), aria("searchSort")),
    textButton("search-advanced", undefined, "quiet", { "aria-expanded": "false", "aria-controls": "search-filters" }),
  ]),
  box("search-filters", "search-filters", [], { role: "group", "aria-labelledby": "search-advanced", hidden: true }),
  note("hf-note", "hfNote"),
  box("search-problems", "search-problems", [], { role: "status", hidden: true }),
];

export const SEARCH_DOWNLOAD_FORM = [
  box(undefined, "setting", [
    text("span", "search-option-label", "downloadOption"),
    select("search-option", [], { "aria-labelledby": "search-option-label" }),
  ], {}, "label"),
  action("search-download", "download", "primary icon-button"),
];

export const MOCK_FORM = [setting({
  name: false, note: "mockNote", noteId: "mock-note", tag: "div", control: action("enable-mocks", "useMocks"),
})];

export const HARDWARE_FORM = [node("dl", { id: "hardware", class: "facts inline" }), picksCard("hardware-picks")];
