import { renderSettingsHelp } from "./settings-help.js";

export const SETTINGS_CATEGORIES = {
  search: ["search"],
  appearance: ["appearance"],
  conversation: ["conversation", "responses"],
  responses: ["responses"],
  model: ["model"],
  memory: ["memory"],
  mcp: ["mcp"],
  safety: ["safety"],
  advanced: ["advanced"],
};

export function showSettingsCategory(find, name) {
  if (!Object.hasOwn(SETTINGS_CATEGORIES, name)) return false;
  if (name === "responses") name = "conversation";
  Object.keys(SETTINGS_CATEGORIES).forEach((category) => {
    const active = category === name;
    const button = find(`settings-category-${category}`);
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "true");
    else button.removeAttribute("aria-current");
    if (active) find("settings-title").textContent = button.textContent;
    find(`settings-group-${category}`).hidden = !SETTINGS_CATEGORIES[name].includes(category);
  });
  renderSettingsHelp(find, name);
  return true;
}

export function translateSettings(find, language, current) {
  find("settings-help").lang = language;
  showSettingsCategory(find, current || "search");
}

export function revealSettingsGroup(find, group) {
  if (!Object.hasOwn(SETTINGS_CATEGORIES, group)) return false;
  if (find(`settings-group-${group}`).hidden) showSettingsCategory(find, group);
  return true;
}
