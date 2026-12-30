import { form } from "./form-controls.js";
import { SAMPLING_DEFAULTS, samplingValue } from "./setup-controls.js";

// One description of every model behavior number. The model pages, Settings
// model defaults, and the content guard all build their fields from it.
// `slider` holds the slider range when it differs from the number field.
export const BEHAVIOR_FIELDS = {
  context_length: { label: "contextLength", icon: "text", min: 1, step: 1, slider: false },
  temperature: { label: "temperature", icon: "text", min: 0, max: 2, step: 0.05, fallback: SAMPLING_DEFAULTS.temperature },
  top_p: { label: "topP", icon: "text", min: 0, max: 1, step: 0.01, fallback: SAMPLING_DEFAULTS.top_p },
  top_k: { label: "topK", icon: "text", min: 0, max: 200, step: 1, fallback: SAMPLING_DEFAULTS.top_k },
  max_tokens: { label: "maxTokens", icon: "text", min: 1, step: 1, slider: { max: 2048 }, fallback: SAMPLING_DEFAULTS.max_tokens },
  steps: { label: "imageSteps", icon: "image", min: 1, max: 150, step: 1, slider: { max: 100 } },
  cfg: { label: "imageGuidance", icon: "image", min: 0, max: 30, step: 0.1, slider: { max: 20 } },
  width: { label: "imageWidth", icon: "image", min: 64, max: 4096, step: 8, slider: { max: 2048, step: 32 } },
  height: { label: "imageHeight", icon: "image", min: 64, max: 4096, step: 8, slider: { max: 2048, step: 32 } },
  seed: { label: "imageSeed", icon: "image", step: 1, slider: { min: -1, max: 10000 } },
  speed: { label: "audioSpeed", icon: "audio", min: 0.5, max: 2, step: 0.05 },
  embedding_max_length: { label: "embeddingMaxLength", icon: "settings", min: 16, max: 8192, step: 1 },
};

// The core limits the content guard's reply and context length more tightly.
export const GUARD_FIELDS = {
  guard_temperature: { ...BEHAVIOR_FIELDS.temperature, label: "guardTemperature" },
  guard_max_tokens: { ...BEHAVIOR_FIELDS.max_tokens, label: "guardMaxTokens", max: 1024, slider: {} },
  guard_context_length: { ...BEHAVIOR_FIELDS.context_length, label: "guardContextLength", min: 1024, max: 32768 },
};

export const SETUP_SAMPLING = { temperature: "setup-temperature", top_p: "setup-top-p", top_k: "setup-top-k", max_tokens: "setup-tokens" };
export const DEFAULT_SAMPLING = { context_length: "default-context", temperature: "default-temperature", top_p: "default-top-p", top_k: "default-top-k", max_tokens: "default-tokens" };

// In Settings, 0 lets the app choose the context length and max tokens.
export function defaultField(name) {
  const field = BEHAVIOR_FIELDS[name];
  return name === "context_length" || name === "max_tokens" ? { ...field, min: 0 } : field;
}

export function behaviorField(name) {
  return typeof name === "string" ? BEHAVIOR_FIELDS[name] || GUARD_FIELDS[name] : name;
}

export function hasSlider(name) {
  return behaviorField(name).slider !== false;
}

// A setting row for one behavior number, with its slider when it has one.
export function behaviorRow(id, name, { label, icon, help, rowId, note = true, extra } = {}) {
  const field = behaviorField(name);
  const limits = { min: field.min, max: field.max, step: field.step };
  return form.slider(id, label || field.label, icon || field.icon, hasSlider(field) ? { ...limits, ...field.slider } : null, help, {
    id: rowId, inputLimits: limits, note, extra,
  });
}

export function behaviorValue(name, raw, fallback) {
  const field = behaviorField(name);
  const value = samplingValue(raw, fallback ?? field.fallback);
  const bounded = Math.min(field.max ?? Infinity, Math.max(field.min ?? -Infinity, value));
  return Number.isInteger(field.step) ? Math.round(bounded) : bounded;
}

export function showBehavior(get, id, value) {
  get(id).value = value;
  const slider = get(`${id}-slider`);
  if (slider) slider.value = value;
}

// Keeps a slider and its number field in step.
export function syncBehavior(get, id) {
  const input = get(id);
  const slider = get(`${id}-slider`);
  input.addEventListener("input", () => { slider.value = input.value; });
  slider.addEventListener("input", () => { input.value = slider.value; });
}
