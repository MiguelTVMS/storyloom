import { PROTECTIONS } from "./protections.js";
import { PHYSICAL_FIELDS } from "./profile-traits.js";

// Stable names used in app links. Each field is [link name, element id, i18n label].

export const SETTINGS_PAGES = {
  search: { label: "webSearch", fields: [
    ["web_search_enabled", "web-search-switch", "webSearchEnabled"],
    ["duckduckgo_search_enabled", "duckduckgo-search-switch", "duckDuckGoSearch"],
    ["brave_search_enabled", "brave-search-switch", "braveSearch"],
    ["brave_api_key", "brave-api-key", "braveSearchKey"],
  ] },
  appearance: { label: "appearance", fields: [
    ["theme", "theme", "theme"],
    ["language", "language", "language"],
  ] },
  conversation: { label: "conversationDefaults", fields: [
    ["conversation_style", "settings-style", "conversationStyle"],
    ["scene_descriptions", "settings-scenes", "sceneDescriptions"],
    ["media_frequency", "settings-media", "mediaFrequency"],
    ["art_style", "settings-art-style", "artStyle"],
  ] },
  responses: { label: "responseSettings", fields: [
    ["selected_format", "response-format", "responseType"],
    ["selected_length", "response-length", "responseLength"],
  ] },
  model: { label: "categoryModelDefaults", fields: [
    ["context_length", "default-context", "contextLength"],
    ["temperature", "default-temperature", "temperature"],
    ["top_p", "default-top-p", "topP"],
    ["top_k", "default-top-k", "topK"],
    ["max_tokens", "default-tokens", "maxTokens"],
  ] },
  memory: { label: "categoryMemoryInstructions", fields: [
    ["memory_instructions", "memory-instructions", "memoryInstructionsHeading"],
  ] },
  mcp: { label: "mcpTitle", fields: [
    ["mcp_access", "mcp-switch", "mcpAccess"],
    ["mcp_address", "mcp-url", "mcpAddress"],
    ["mcp_header", "mcp-header", "mcpHeader"],
    ["mcp_setup", "mcp-client", "mcpSetup"],
  ] },
  safety: { label: "categorySafety", fields: PROTECTIONS.map(({ key, id, label }) => [key, id, label]) },
  advanced: { label: "categoryAdvanced", fields: [
    ["advanced_json", "advanced-json", "advanced"],
    ["format_json", "format-settings", "formatJson"],
    ["helper_debug", "helper-debug-switch", "helperDebug"],
  ] },
};

export const PROFILE_SECTIONS = {
  identity: { element: "profile-identity", label: "profileName", fields: [
    ["avatar_path", "profile-photo", "avatar"],
    ["name", "profile-name", "profileName"],
    ["kind", "profile-kind", "profileKind"],
  ] },
  physical: { element: "profile-panel-physical", tab: "physical", label: "tabPhysical", fields:
    PHYSICAL_FIELDS.map(({ key, id, label }) => [key, id, label]) },
  personality: { element: "profile-panel-personality", tab: "personality", label: "tabPersonality", fields: [
    ["description", "profile-description", "description"],
    ["tone", "profile-tone", "tone"],
    ["relationship", "profile-relationship", "relationship"],
    ["story", "profile-story", "story"],
    ["limits", "profile-limits", "limits"],
  ] },
  writing: { element: "profile-panel-writing", tab: "writing", label: "tabWriting", fields: [
    ["speaking_style", "profile-style", "style"],
    ["example_lines", "profile-examples", "examples"],
  ] },
  gallery: { element: "profile-panel-gallery", tab: "gallery", label: "tabGallery", fields: [
    ["references", "gallery-reference-group", "galleryReference"],
    ["all_media", "gallery-all-group", "galleryAll"],
    ["upload", "gallery-upload", "galleryAddImages"],
    ["prompt", "gallery-prompt", "galleryNewPrompt"],
    ["count", "gallery-count", "galleryCount"],
  ] },
  options: { element: "profile-panel-options", tab: "options", label: "tabConversation", fields: [
    ["memory_bank_id", "profile-bank", "memoryBank"],
    ["conversation_style", "persona-style", "conversationStyle"],
    ["scene_descriptions", "persona-scenes", "sceneDescriptions"],
    ["media_frequency", "persona-media", "mediaFrequency"],
    ["art_style", "profile-art-style", "artStyle"],
  ] },
  summary: { element: "profile-details", label: "profileSummary", fields: [] },
};

export const CHAT_SECTIONS = {
  settings: { element: "chat-settings", label: "chatSettings", fields: [
    ["name", "chat-name", "chatName"],
    ["conversation_style", "chat-style", "conversationStyle"],
    ["scene_descriptions", "chat-scenes", "sceneDescriptions"],
    ["media_frequency", "chat-media", "mediaFrequency"],
  ] },
  composer: { element: "composer-box", label: "message", fields: [
    ["request_image", "request-image", "requestImage"],
    ["speech", "speech-chat", "speechStart"],
  ] },
  character: { element: "character-panel", label: "character", fields: [] },
  history: { element: "history-search", label: "searchHistory", fields: [] },
};

export const MEMORY_SECTIONS = {
  name: { element: "bank-name", label: "bankName", fields: [] },
  profile: { element: "bank-profile", label: "useOnProfile", fields: [] },
  facts: { element: "bank-facts", label: "bankFacts", item: "delete-bank-fact-", fields: [] },
  summaries: { element: "bank-summaries", label: "bankSummaries", item: "delete-bank-summary-", fields: [] },
};

export const SETUP_FIELDS = [
  ["model_id", "setup-model-choice", "model"],
  ["source", "setup-source", "modelSourceChoice"],
  ["image_recognition", "setup-recognition", "setupRecognition"],
  ["gpu_id", "setup-gpu", "setupGpu"],
  ["thinking", "model-thinking", "modelThinking"],
  ["context_length", "setup-context", "workingContext"],
  ["temperature", "setup-temperature", "temperature"],
  ["top_p", "setup-top-p", "topP"],
  ["top_k", "setup-top-k", "topK"],
  ["max_tokens", "setup-tokens", "maxTokens"],
  ["summarization", "setup-summarization", "summarization"],
  ["memory_extraction", "setup-extraction", "memoryExtraction"],
  ["history_fallback", "setup-history", "historyFallback"],
  ["compression_prompt", "setup-compression", "compressionPrompt"],
  ["image_steps", "media-steps", "imageSteps"],
  ["image_cfg", "media-cfg", "imageGuidance"],
  ["image_width", "media-width", "imageWidth"],
  ["image_height", "media-height", "imageHeight"],
  ["image_seed", "media-seed", "imageSeed"],
  ["speech_language", "media-language", "speechLanguage"],
  ["speech_model", "speech-model", "speechModel"],
  ["audio_voice", "media-voice", "audioVoice"],
  ["audio_speed", "media-speed", "audioSpeed"],
  ["install_recommended", "install-recommended", "installRecommended"],
  ["embedding_query_prefix", "type-embedding-query-prefix", "embeddingQueryPrefix"],
  ["embedding_passage_prefix", "type-embedding-passage-prefix", "embeddingPassagePrefix"],
  ["embedding_max_length", "type-embedding-max-length", "embeddingMaxLength"],
  ["embedding_pooling", "type-embedding-pooling", "embeddingPooling"],
  ["guard_temperature", "type-guard-temperature", "guardTemperature"],
  ["guard_max_tokens", "type-guard-max-tokens", "guardMaxTokens"],
  ["guard_context_length", "type-guard-context-length", "guardContextLength"],
  ["reindex_embeddings", "reindex-embeddings", "reindex"],
  ["parts", "image-parts", "imageParts"],
];

const TYPE_SETUP_FIELDS = {
  conversation: ["source", "image_recognition", "gpu_id", "thinking", "context_length", "temperature", "top_p", "top_k", "max_tokens", "summarization", "memory_extraction", "history_fallback", "compression_prompt"],
  image_recognition: ["gpu_id", "temperature", "max_tokens"],
  image_generation: ["gpu_id", "image_steps", "image_cfg", "image_width", "image_height", "image_seed", "parts"],
  audio: ["speech_language", "speech_model", "audio_voice", "audio_speed"],
  embedding: ["install_recommended", "embedding_query_prefix", "embedding_passage_prefix", "embedding_max_length", "embedding_pooling", "reindex_embeddings"],
  guard: ["install_recommended", "guard_temperature", "guard_max_tokens", "guard_context_length"],
};

export function setupFieldsFor(type) {
  const shown = TYPE_SETUP_FIELDS[type] || [];
  return SETUP_FIELDS.filter(([key]) => key === "model_id" || key === "source" || shown.includes(key));
}

export const MODEL_SECTIONS = {
  info: { element: "model-info", label: "modelInfo" },
  download: { element: "download-controls", label: "download" },
  parts: { element: "image-parts", label: "imageParts" },
  setup: { element: "model-config", label: "modelConfig" },
};

export const MODEL_PARTS = [
  ["model", "imagePartModel"],
  ["transformer", "imagePartTransformer"],
  ["text_encoder", "imagePartEncoder"],
  ["vae", "imagePartVae"],
  ["vision_projector", "imagePartProjector"],
];

// Settings of the Local provider. Older links to them under Settings still open here.
export const LOCAL_PROVIDER_FIELDS = [
    ["device", "device", "device"],
    ["memory_limit_gb", "default-memory", "memoryLimit"],
    ["speculative_decoding", "default-speculative", "speculativeDecoding"],
    ["speculative_draft_model", "default-draft", "draftModel"],
    ["runtime_gguf", "runtime-gguf", "runtimeGguf"],
    ["runtime_mlx", "runtime-mlx", "runtimeMlx"],
    ["runtime_vision", "runtime-vision", "runtimeVision"],
    ["runtime_image", "runtime-image", "runtimeImage"],
    ["runtime_audio", "runtime-audio", "runtimeAudio"],
    ["autofit_min_context", "autofit-min-context", "autofitMinContext"],
    ["omlx_prompt_cache_gib", "omlx-prompt-cache", "omlxCache"],
    ["guardrails", "guardrails", "guardrails"],
    ["guardrail_memory_gb", "guardrail-memory", "guardrailMemory"],
];

// Settings of the Local network provider. Older links to them under Settings still open here.
export const NETWORK_PROVIDER_FIELDS = [
    ["model_sharing", "network-switch", "networkSharing"],
    ["machine_name", "network-name", "networkName"],
    ["refresh_machines", "network-refresh", "networkRefresh"],
    ["found_machines", "network-found", "networkFound"],
    ["manual_address", "network-address", "networkManual"],
    ["allowed_machines", "network-allowed", "networkAllowed"],
    ["network_jobs", "network-jobs", "networkJobs"],
];

export const TOOL_SECTIONS = {
  providers: [
    ["add", "provider-add", "addProvider"],
    ["enabled", "provider-enabled", "providerEnabled"],
    ["label", "provider-label", "providerLabel"],
    ["types", "provider-types", "providerTypes"],
    ["runtime", "local-runtime", "runtimeHeading"],
    ["local_defaults", "local-defaults", "localDefaultsHeading"],
    ...LOCAL_PROVIDER_FIELDS,
    ...NETWORK_PROVIDER_FIELDS,
  ],
  downloads: [
    ["downloaded", "downloaded-models", "downloadedModels"],
    ["missing", "missing-models", "missingModels"],
    ["queue", "download-list", "downloadsLabel"],
  ],
  search: [
    ["query", "search-query", "search"],
    ["format", "search-format", "modelFormat"],
    ["provider", "search-provider", "searchProvider"],
    ["sort", "search-sort", "searchSort"],
    ["filters", "search-advanced", "advancedFilters"],
  ],
  runners: [
    ["mocks", "enable-mocks", "useMocks"],
  ],
  hardware: [],
};

export const TOOL_LABELS = { providers: "providers", downloads: "downloadsLabel", search: "searchLabel", runners: "runners", hardware: "hardware" };

export const LINK_FORMAT = [
  "storyloom://screen",
  "storyloom://settings/<page>/<setting>",
  "storyloom://profiles/<profile-id>/<section>/<field>",
  "storyloom://gallery/<profile-id>/<item-id>",
  "storyloom://chats/<chat-id>/<section>/<field>",
  "storyloom://chats/<chat-id>/message/<message-id>",
  "storyloom://memory/<bank-id>/<section>/<item-id>",
  "storyloom://models/<model-id>/parts/<part>",
  "storyloom://models/<model-id>/<info|download>",
  "storyloom://models/<model-id>/setup/<setting>",
  "storyloom://models/setups/<type>/<setting>",
  "storyloom://models/<providers|downloads|search|runners|hardware>/<item>",
  "storyloom://help/<topic>/<section>",
];
