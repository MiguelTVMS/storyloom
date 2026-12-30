// Each provider is [settings key, switch id].
const PROVIDERS = [
  ["duckduckgo_search_enabled", "duckduckgo-search-switch"],
  ["brave_search_enabled", "brave-search-switch"],
];

const MASTER = "web-search-switch";
const KEY = "brave-api-key";

export const WEB_SEARCH_CONTROLS = [MASTER, ...PROVIDERS.map(([, id]) => id), KEY];

export const WEB_SEARCH_DEFAULTS = {
  web_search_enabled: true,
  duckduckgo_search_enabled: true,
  brave_search_enabled: false,
};

function chosen(settings, key) {
  return settings[key] ?? WEB_SEARCH_DEFAULTS[key];
}

// While the master switch is off, every provider shows off and cannot be changed.
export function showWebSearch(find, settings) {
  const on = chosen(settings, "web_search_enabled");
  find(MASTER).checked = on;
  for (const [key, id] of PROVIDERS) {
    find(id).checked = on && chosen(settings, key);
    find(id).disabled = !on;
  }
  find(KEY).value = settings.brave_api_key || "";
  find(KEY).disabled = !on;
}

// The provider choices stay saved while the master switch is off.
export function readWebSearch(find, settings) {
  const on = find(MASTER).checked;
  const shown = chosen(settings, "web_search_enabled");
  const next = { web_search_enabled: on, brave_api_key: find(KEY).value };
  for (const [name, id] of PROVIDERS) next[name] = shown ? find(id).checked : chosen(settings, name);
  return next;
}
