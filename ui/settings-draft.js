import { PROTECTIONS } from "./protections.js";
import { behaviorValue, DEFAULT_SAMPLING, defaultField, hasSlider, showBehavior, syncBehavior } from "./behavior-fields.js";
import { form } from "./form-controls.js";
import { withHelperDebug } from "./helper-debug.js";
import { fill } from "./i18n.js";
import { formatAdvancedSettings, languageChoice, parseAdvancedSettings } from "./settings-form.js";
import { SAMPLING_DEFAULTS } from "./setup-controls.js";
import { readWebSearch, showWebSearch, WEB_SEARCH_CONTROLS } from "./web-search.js";

// Settings and the model pages share one Save button. Choosing a provider or a
// model applies at once; every setting waits for this button.
export function saveButton(id, key) {
  return form.action(id, key, "icon-button primary save-button");
}

const PREFS = {
  ...Object.fromEntries(PROTECTIONS.map(({ key, id }) => [id, (get) => ({ [key]: get(id).checked })])),
  theme: (get) => ({ theme: get("theme").value }),
  language: (get) => ({ language: get("language").value }),
  "settings-style": (get) => ({ conversation_style: get("settings-style").value }),
  "settings-scenes": (get) => ({ scene_descriptions: get("settings-scenes").checked }),
  "settings-media": (get) => ({ media_frequency: get("settings-media").value }),
  "settings-art-style": (get) => ({ art_style: get("settings-art-style").value.trim() || "photorealistic" }),
};

const defaultOf = (name) => (name === "context_length" ? 2048 : SAMPLING_DEFAULTS[name]);

// Holds unsaved Settings changes in the advanced settings text until Save.
export function createSettingsDraft({ get, copy, theme = (value) => value, onError }) {
  let saved = {};
  let shown = "";
  let memory = "";
  const area = get("advanced-json");
  const instructions = get("memory-instructions");

  const dirty = () => area.value !== shown || instructions.value !== memory;

  function current() {
    return parseAdvancedSettings(area.value, copy());
  }

  function paint(values) {
    const c = copy();
    showWebSearch(get, values);
    for (const { key, id } of PROTECTIONS) get(id).checked = values[key] !== false;
    get("theme").value = theme(values.theme) || "system";
    get("language").value = languageChoice(values.language);
    get("settings-style").value = values.conversation_style || "long";
    get("settings-scenes").checked = values.scene_descriptions !== false;
    get("settings-media").value = values.media_frequency || "sometimes";
    get("settings-art-style").value = values.art_style || "photorealistic";
    get("helper-debug-switch").checked = values.helper_debug === true;
    for (const [name, id] of Object.entries(DEFAULT_SAMPLING)) {
      const value = values[name] ?? defaultOf(name);
      if (hasSlider(name)) showBehavior(get, id, value);
      else get(id).value = value;
      get(`${id}-default`).textContent = fill(c.defaultValue, { value: defaultOf(name) });
    }
  }

  // Shows the saved settings, keeping changes that were not saved yet.
  function load(next, force = false) {
    const settings = { ...next, theme: theme(next.theme) || "system", language: languageChoice(next.language) };
    const keep = !force && shown && dirty();
    const before = saved;
    saved = settings;
    shown = formatAdvancedSettings(settings);
    const nextMemory = settings.memory_instructions || "";
    if (keep) {
      try {
        const draft = current();
        const changed = Object.fromEntries(Object.entries(draft).filter(([key, value]) => JSON.stringify(value) !== JSON.stringify(before[key])));
        const merged = { ...settings, ...changed };
        area.value = formatAdvancedSettings(merged);
        paint(merged);
      } catch (_err) {
        paint(settings);
      }
      if (instructions.value === memory) instructions.value = nextMemory;
    } else {
      area.value = shown;
      instructions.value = nextMemory;
      paint(settings);
    }
    memory = nextMemory;
  }

  function change(read) {
    let draft;
    try {
      draft = current();
    } catch (err) {
      paint(saved);
      onError(String(err.message || err));
      return;
    }
    const next = { ...draft, ...read(draft) };
    area.value = formatAdvancedSettings(next);
    paint(next);
  }

  for (const [id, read] of Object.entries(PREFS)) get(id).addEventListener("change", () => change(() => read(get)));
  get("helper-debug-switch").addEventListener("change", () => change(() => JSON.parse(withHelperDebug(area.value, get("helper-debug-switch").checked, copy()))));
  for (const id of WEB_SEARCH_CONTROLS) get(id).addEventListener("change", () => change((draft) => readWebSearch(get, draft)));
  for (const [name, id] of Object.entries(DEFAULT_SAMPLING)) {
    const store = () => change((draft) => ({ [name]: behaviorValue(defaultField(name), get(id).value, draft[name] ?? defaultOf(name)) }));
    get(id).addEventListener("change", store);
    if (hasSlider(name)) {
      syncBehavior(get, id);
      get(`${id}-slider`).addEventListener("change", store);
    }
  }
  area.addEventListener("change", () => {
    try {
      paint(current());
    } catch (_err) {
      // Save reports text that cannot be read.
    }
  });

  async function confirmProtections(next, ask) {
    const confirmed = [];
    const c = copy();
    for (const { key, id, allow } of PROTECTIONS) {
      if (saved[key] === false || next[key] !== false) continue;
      const accepted = await ask(c[allow + "Warning"], [
        { id: "allow-" + id, label: c[allow], icon: "image", value: true },
        { id: "cancel-" + id, label: c.cancel, icon: "cancel", value: false, primary: true },
      ], "settings", "image-safety-rules");
      if (accepted !== true) {
        change(() => ({ [key]: true }));
        return null;
      }
      confirmed.push(key);
    }
    return confirmed;
  }

  return { load, dirty, confirmProtections };
}
