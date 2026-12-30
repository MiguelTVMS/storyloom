import { conversationCopy } from "./conversation-copy.js";
import { helpLanguage } from "./help.js";
import { stringsFor } from "./i18n.js";
import { controlShown, explanations, helpColumn } from "./settings-help.js";

// [control id, label, Help section, Help topic] in page order. A label
// starting with "c." comes from the conversation catalog; the others come
// from the app catalog. The topic defaults to model-setups.
export const SETUP_CONTROLS = [
  ["open-search", "searchTypeModels", "how-to-use", "search"],
  ["download-model", "download", "resume-download", "downloads"],
  ["conversation-source", "modelSourceChoice", "model-source"],
  ["conversation-manage-providers", "c.manageProviders", "providers", "models"],
  ["conversation-add-provider", "openProviders", "providers", "models"],
  ["setup-model-choice", "model", "model-options"],
  ["conversation-search", "c.searchType", "conversation-model"],
  ["conversation-refresh", "c.refresh", "api-providers"],
  ["conversation-search-provider", "searchThisProvider", "how-to-choose", "search"],
  ["conversation-choices", "model", "conversation-model"],
  ["conversation-none", "c.none", "no-model"],
  ["conversation-find-model", "c.openSearch", "conversation-model"],
  ["conversation-open-network", "c.openNetwork", "models-by-computer"],
  ["conversation-manual", "c.manual", "conversation-model"],
  ["conversation-vision", "c.seesImages", "conversation-images"],
  ["conversation-picks", "conversationPicks", "conversation-picks"],
  ["recommended-model", "recommendedModel", "recommended-models"],
  ["install-recommended", "installRecommended", "recommended-models"],
  ["browse-recommended", "findOtherModels", "recommended-models"],
  ["setup-gpu", "setupGpu", "gpu"],
  ["model-thinking", "modelThinking", "thinking"],
  ["setup-context", "workingContext", "working-context"],
  ["use-recommended-context", "useRecommendedContext", "recommended-context"],
  ["setup-temperature", "temperature", "temperature"],
  ["setup-top-p", "topP", "top-p"],
  ["setup-top-k", "topK", "top-k"],
  ["setup-tokens", "maxTokens", "max-tokens"],
  ["media-steps", "imageSteps", "image-steps"],
  ["media-cfg", "imageGuidance", "image-guidance"],
  ["media-width", "imageWidth", "image-size"],
  ["media-height", "imageHeight", "image-size"],
  ["media-seed", "imageSeed", "image-seed"],
  ["media-reset", "useRecommendedContext", "image-steps"],
  ["media-language", "speechLanguage", "audio-settings"],
  ["speech-model", "speechModel", "speech-to-text-model"],
  ["media-voice", "audioVoice", "audio-settings"],
  ["media-speed", "audioSpeed", "audio-settings"],
  ["type-embedding-query-prefix", "embeddingQueryPrefix", "embedding-settings"],
  ["type-embedding-passage-prefix", "embeddingPassagePrefix", "embedding-settings"],
  ["type-embedding-max-length", "embeddingMaxLength", "embedding-settings"],
  ["type-embedding-pooling", "embeddingPooling", "embedding-settings"],
  ["type-guard-temperature", "guardTemperature", "guard-settings"],
  ["type-guard-max-tokens", "guardMaxTokens", "guard-settings"],
  ["type-guard-context-length", "guardContextLength", "guard-settings"],
  ["setup-summarization", "summarization", "summarization"],
  ["setup-extraction", "memoryExtraction", "memory-extraction"],
  ["setup-history", "historyFallback", "history-fallback"],
  ["setup-recognition", "setupRecognition", "conversation-images"],
  ["conversation-recognition-open", "openRecognition", "conversation-images"],
  ["setup-compression", "compressionPrompt", "compression-prompt"],
  ["image-parts", "imageParts", "image-parts", "models"],
  ["save-setup", "saveSetup", "how-to-use"],
  ["reindex-embeddings", "reindex", "embedding-settings"],
];

const FILE_CONTROLS = [
  ["download-model", "download", "resume-download", "downloads"],
  ["model-info", "modelInfo", "model-file", "models"],
  ["image-parts", "imageParts", "image-parts", "models"],
];

// Each Models page: [label, Help topic, Help section, stage, controls].
export const MODEL_HELP_PAGES = {
  assistant: ["assistantModel", "model-setups", "how-to-use", "assistant-model-panel", [
    ["assistant-model", "assistantModel", "how-to-use"],
  ]],
  conversation: ["modelTypeConversation", "model-setups", "how-to-use", "model-panel", SETUP_CONTROLS],
  image_recognition: ["modelTypeImageRecognition", "model-setups", "how-to-use", "model-panel", SETUP_CONTROLS],
  image_generation: ["capabilityImageGeneration", "model-setups", "image-steps", "model-panel", SETUP_CONTROLS],
  audio: ["modelTypeAudio", "model-setups", "audio-settings", "model-panel", SETUP_CONTROLS],
  embedding: ["capabilityEmbedding", "model-setups", "embedding-settings", "model-panel", SETUP_CONTROLS],
  guard: ["modelTypeGuard", "model-setups", "guard-settings", "model-panel", SETUP_CONTROLS],
  file: ["modelFile", "models", "model-file", "model-panel", FILE_CONTROLS],
  providers: ["providers", "models", "providers", "providers-panel", [
    ["provider-list", "registeredProviders", "providers", "models"],
    ["provider-add", "addProvider", "providers", "models"],
    ["provider-search", "searchThisProvider", "how-to-choose", "search"],
    ["provider-remove", "removeProvider", "providers", "models"],
    ["provider-enabled", "providerEnabled", "provider-settings", "models"],
    ["provider-label", "providerLabel", "provider-settings", "models"],
    ["provider-types", "providerTypes", "provider-types", "models"],
    ["provider-venice-prompt", "venicePrompt", "provider-settings", "models"],
    ["conversation-address", "c.address", "api-providers"],
    ["conversation-method", "c.method", "sign-in-methods"],
    ["conversation-sign-in", "c.signIn", "sign-in-methods"],
    ["conversation-cancel-login", "c.cancel", "sign-in-methods"],
    ["conversation-sign-out", "c.signOut", "sign-in-methods"],
    ["conversation-tool-login", "c.signIn", "cli-tools"],
    ["provider-tool-refresh", "c.refresh", "cli-tools"],
    ["device", "device", "appearance", "settings"],
    ["runtime-gguf", "runtimeGguf", "runtime", "settings"],
    ["runtime-mlx", "runtimeMlx", "runtime", "settings"],
    ["runtime-vision", "runtimeVision", "runtime", "settings"],
    ["runtime-image", "runtimeImage", "runtime", "settings"],
    ["runtime-audio", "runtimeAudio", "runtime", "settings"],
    ["default-memory", "memoryLimit", "model-defaults", "settings"],
    ["default-speculative", "speculativeDecoding", "model-defaults", "settings"],
    ["default-draft", "draftModel", "model-defaults", "settings"],
    ["autofit-min-context", "autofitMinContext", "local-defaults", "settings"],
    ["omlx-prompt-cache", "omlxCache", "local-defaults", "settings"],
    ["guardrails", "guardrails", "local-defaults", "settings"],
    ["guardrail-memory", "guardrailMemory", "local-defaults", "settings"],
    ["network-switch", "networkSharing", "local-network", "settings"],
    ["network-name", "networkName", "local-network", "settings"],
    ["network-refresh", "networkRefresh", "local-network", "settings"],
    ["network-found", "networkFound", "local-network", "settings"],
    ["network-address", "networkManual", "local-network", "settings"],
    ["network-allowed", "networkAllowed", "local-network", "settings"],
    ["network-jobs", "networkJobs", "local-network", "settings"],
  ]],
  downloads: ["downloadsLabel", "downloads", "how-to-use", "downloads-panel", [
    ["model-filters", "modelCapabilities", "how-to-choose", "downloads"],
    ["download-list", "downloadsLabel", "how-to-use", "downloads"],
    ["downloaded-models", "downloadedModels", "how-to-use", "downloads"],
    ["missing-models", "missingModels", "how-to-use", "downloads"],
  ]],
  search: ["searchLabel", "search", "how-to-use", "search-panel", [
    ["search-back", "searchBack", "how-to-use", "search"],
    ["search-query", "search", "how-to-use", "search"],
    ["search-provider", "searchProvider", "how-to-choose", "search"],
    ["search-format", "modelFormat", "how-to-choose", "search"],
    ["search-sort", "searchSort", "how-to-choose", "search"],
    ["search-advanced", "advancedFilters", "advanced-filters", "search"],
    ["search-filters", "advancedFilters", "advanced-filters", "search"],
    ["search-results", "searchLabel", "how-to-use", "search"],
    ["search-choice", "searchUse", "search-results", "search"],
    ["search-option", "downloadOption", "download-options", "search"],
    ["search-detail-facts", "searchDetails", "what-it-is", "search"],
    ["search-readme", "searchReadme", "readme", "search"],
    ["search-downloads", "downloadsLabel", "how-to-use", "downloads"],
  ]],
  runners: ["runners", "models", "runners", "runners-panel", [
    ["runners", "runners", "runners", "models"],
    ["enable-mocks", "mockModels", "runners", "models"],
  ]],
  hardware: ["hardware", "models", "hardware", "hardware-panel", [
    ["hardware", "hardware", "hardware", "models"],
    ["hardware-picks", "conversationPicks", "conversation-picks"],
  ]],
};

export const MODEL_HELP_CONTROLS = [...new Map(Object.values(MODEL_HELP_PAGES).flatMap((page) => page[4]).map((control) => [control[0], control])).values()];

const DOWNLOAD_BUTTONS = ["download-model", "pause-download", "stop-download", "resume-download", "cancel-download"];

function shown(find, id, stage) {
  if (id === "download-model") return DOWNLOAD_BUTTONS.some((button) => controlShown(find(button), stage));
  return controlShown(find(id), stage);
}

export function modelHelpPage(panel, mode, type) {
  if (panel !== "model") return panel;
  return mode === "file" ? "file" : type;
}

export function setupHelp(language, find, page = "conversation") {
  const locale = helpLanguage(language);
  const copy = stringsFor(locale);
  const conversation = conversationCopy(locale);
  const text = explanations(locale);
  const [label, topic, section, stage, controls] = MODEL_HELP_PAGES[page];
  return {
    key: page,
    stage,
    title: copy[label],
    intro: text.models[page],
    topic,
    section,
    entries: controls.filter(([id]) => shown(find, id, stage)).map(([id, key, where, owner]) => ({
      id,
      label: key.startsWith("c.") ? conversation[key.slice(2)] : copy[key],
      text: text.setup[id],
      topic: owner || "model-setups",
      section: where,
    })),
  };
}

// Explains the Models page and the controls on it now.
export function createSetupHelp(find) {
  const column = helpColumn(find, "setup-help");
  let page = "conversation";
  return {
    render(language, next = page) {
      page = next;
      const locale = helpLanguage(language);
      const [, topic, section] = MODEL_HELP_PAGES[page];
      const link = find("model-page-help");
      link.setAttribute("data-help-topic", topic);
      link.setAttribute("data-help-section", section);
      column.show(locale, () => setupHelp(locale, find, page));
    },
  };
}
