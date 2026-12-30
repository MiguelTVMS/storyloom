import { fill } from "./i18n.js";

export const SAMPLING_DEFAULTS = {
  temperature: 0.7,
  top_p: 0.9,
  top_k: 40,
  max_tokens: 64,
};

export function recommendedContext(limit, automatic) {
  const value = Number(limit);
  if (!Number.isFinite(value) || value <= 0) return null;
  const chosen = Number(automatic);
  const context = Number.isFinite(chosen) && chosen > 0 ? chosen : 8192;
  return Math.max(1, Math.floor(Math.min(value, context)));
}

// Keeps a working context within the model's context limit.
export function boundedContext(value, limit) {
  const max = Number(limit);
  return Number.isFinite(max) && max > 0 ? Math.min(value, max) : value;
}

export function limitContextField(input, limit) {
  const max = Number(limit);
  if (Number.isFinite(max) && max > 0) input.max = String(max);
  else input.removeAttribute("max");
  const value = Number(input.value);
  if (value > 0 && boundedContext(value, limit) < value) input.value = boundedContext(value, limit);
}

export function samplingValue(raw, fallback) {
  if (raw === "" || raw == null) return fallback;
  const value = Number(raw);
  return Number.isFinite(value) ? value : fallback;
}

export function contextNote(limit, copy, automatic) {
  const recommended = recommendedContext(limit, automatic);
  if (!recommended) return copy.contextLimitUnknown;
  return fill(copy.contextLimit, { limit, recommended });
}
