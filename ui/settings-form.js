import { CATALOG, format, MANIFEST, STRINGS } from "./i18n.js";

const LOG_LEVELS = ["error", "warn", "info", "debug", "trace"];

const SETTING_TYPES = {
  device: "string",
  temperature: "number",
  top_p: "number",
  max_tokens: "integer",
  context_length: "integer",
  image_steps: "integer",
  image_cfg: "number",
  image_width: "integer",
  image_height: "integer",
  image_seed: "integer",
  audio_voice: "string",
  audio_speed: "number",
  theme: "string",
  language: "string",
  last_chat_id: "string-or-null",
  window_width: "integer",
  window_height: "integer",
  window_x: "integer-or-null",
  window_y: "integer-or-null",
  window_maximized: "boolean",
  window_state: "string-or-null",
  disclaimer_ack: "boolean",
  use_mock: "boolean",
  conversation_style: "string",
  scene_descriptions: "boolean",
  media_frequency: "string",
  video_requires_accepted_image: "boolean",
  adapt: "boolean",
  art_style: "string",
  image_prompts: "object",
  top_k: "integer",
  memory_limit_gb: "integer",
  speculative_decoding: "boolean",
  speculative_draft_model: "string",
  autofit_min_context: "integer",
  omlx_prompt_cache_gib: "integer",
  guardrails: "string",
  guardrail_memory_gb: "integer",
  runtime_gguf: "string",
  runtime_mlx: "string",
  runtime_image: "string",
  runtime_audio: "string",
  runtime_vision: "string",
  chat_rail: "integer",
  chat_panel: "integer",
  profile_rail: "integer",
  profile_panel: "integer",
  model_rail: "integer",
  model_panel: "integer",
  settings_rail: "integer",
  settings_panel: "integer",
  search_results: "integer",
  help_nav: "integer",
  memory_rail: "integer",
  conversation_model_id: "string",
  conversation_setup_id: "string",
  conversation_chosen: "boolean",
  image_recognition_model_id: "string",
  image_recognition_setup_id: "string",
  image_generation_model_id: "string",
  image_generation_setup_id: "string",
  embedding_model_id: "string",
  audio_model_id: "string",
  embedding_setup_id: "string",
  embedding_query_prefix: "string",
  embedding_passage_prefix: "string",
  embedding_max_length: "number",
  embedding_pooling: "string",
  guard_model_id: "string",
  guard_temperature: "number",
  guard_max_tokens: "number",
  guard_context_length: "number",
  memory_instructions: "string",
  web_search_enabled: "boolean",
  duckduckgo_search_enabled: "boolean",
  brave_search_enabled: "boolean",
  brave_api_key: "string",
  helper_debug: "boolean",
  logging_enabled: "boolean",
  log_level: "string",
  log_disable_privacy: "boolean",
  log_max_mib: "integer",
  speech_engine: "string",
  speech_language: "string",
  gpu_id: "string",
  block_minor_profiles: "boolean",
  block_minor_images: "boolean",
  block_uncertain: "boolean",
  safety_notice_ack: "boolean",
};

function typeName(value) {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  return typeof value;
}

function matchesType(value, kind) {
  if (kind === "string") return typeof value === "string";
  if (kind === "number") return typeof value === "number" && Number.isFinite(value);
  if (kind === "integer") return typeof value === "number" && Number.isInteger(value);
  if (kind === "boolean") return typeof value === "boolean";
  if (kind === "object") return typeName(value) === "object";
  if (kind === "string-or-null") return value === null || typeof value === "string";
  if (kind === "integer-or-null") return value === null || (typeof value === "number" && Number.isInteger(value));
  return false;
}

const EXPECTED_TYPES = {
  string: "string",
  number: "number",
  integer: "integer",
  boolean: "boolean",
  object: "object",
  "string-or-null": "stringOrNull",
  "integer-or-null": "integerOrNull",
};

export function parseAdvancedSettings(text, copy = STRINGS[MANIFEST.default]) {
  let parsed;
  try {
    parsed = JSON.parse(text);
  } catch (err) {
    throw new Error(format(copy.advancedInvalid, { detail: err.message }));
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) {
    throw new Error(copy.advancedNotObject);
  }
  for (const [key, kind] of Object.entries(SETTING_TYPES)) {
    if (!Object.prototype.hasOwnProperty.call(parsed, key)) continue;
    const value = parsed[key];
    if (!matchesType(value, kind)) {
      const expected = copy.advancedTypes[EXPECTED_TYPES[kind]];
      const actual = copy.advancedValues[typeName(value)];
      throw new Error(format(copy.advancedWrongType, { key, expected, actual }));
    }
  }
  if (Object.hasOwn(parsed, "log_level") && !LOG_LEVELS.includes(parsed.log_level)) {
    throw new Error(format(copy.advancedLogLevel, { levels: LOG_LEVELS.join(", ") }));
  }
  return parsed;
}

export function formatAdvancedSettings(settings) {
  return JSON.stringify(settings, null, 2);
}

export function formatAdvancedJson(text, copy) {
  return formatAdvancedSettings(parseAdvancedSettings(text, copy));
}

export function mergeUiPrefs(settings, prefs) {
  return {
    ...settings,
    theme: prefs.theme ?? settings.theme,
    language: prefs.language ?? settings.language,
    device: prefs.device ?? settings.device,
    disclaimer_ack: prefs.disclaimer_ack ?? settings.disclaimer_ack,
    conversation_style: prefs.conversation_style ?? settings.conversation_style,
    scene_descriptions: prefs.scene_descriptions ?? settings.scene_descriptions,
    media_frequency: prefs.media_frequency ?? settings.media_frequency,
    art_style: prefs.art_style ?? settings.art_style,
    web_search_enabled: prefs.web_search_enabled ?? settings.web_search_enabled,
    duckduckgo_search_enabled: prefs.duckduckgo_search_enabled ?? settings.duckduckgo_search_enabled,
    brave_search_enabled: prefs.brave_search_enabled ?? settings.brave_search_enabled,
    brave_api_key: prefs.brave_api_key ?? settings.brave_api_key,
  };
}

// The menu shows a shipped locale id, or "system" when the app follows the OS.
export function languageChoice(value) {
  return CATALOG.parse(value) || "system";
}
