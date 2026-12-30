export const COLUMN_DEFAULTS = {
  chat_rail: 280,
  chat_panel: 300,
  profile_rail: 280,
  profile_panel: 300,
  model_rail: 280,
  model_panel: 300,
  settings_rail: 280,
  settings_panel: 320,
  search_results: 420,
  help_nav: 260,
  memory_rail: 280,
};

export const COLUMN_VARS = {
  chat_rail: "--chat-rail",
  chat_panel: "--chat-panel",
  profile_rail: "--profile-rail",
  profile_panel: "--profile-panel",
  model_rail: "--model-rail",
  model_panel: "--model-panel",
  settings_rail: "--settings-rail",
  settings_panel: "--settings-panel",
  search_results: "--search-results",
  help_nav: "--help-nav",
  memory_rail: "--memory-rail",
};

export function clampColumn(value) {
  const number = Number(value);
  if (!Number.isFinite(number)) return 180;
  return Math.min(720, Math.max(180, Math.round(number)));
}

export function columnSizes(settings) {
  const sizes = {};
  for (const [key, fallback] of Object.entries(COLUMN_DEFAULTS)) {
    sizes[key] = clampColumn(settings?.[key] ?? fallback);
  }
  return sizes;
}

export function applyColumnSizes(root, settings) {
  const sizes = columnSizes(settings);
  for (const [key, variable] of Object.entries(COLUMN_VARS)) {
    root.style.setProperty(variable, `${sizes[key]}px`);
  }
  return sizes;
}

export function resizeColumn(sizes, key, delta, invert) {
  const next = { ...sizes };
  const change = invert ? -delta : delta;
  next[key] = clampColumn((sizes[key] ?? COLUMN_DEFAULTS[key]) + change);
  return next;
}

// Arrow keys move a focused column divider; Shift takes a larger step.
export function keyResize(sizes, key, event, invert) {
  const direction = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
  if (!direction) return null;
  return resizeColumn(sizes, key, direction * (event.shiftKey ? 48 : 16), invert);
}
