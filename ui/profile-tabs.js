import { PHYSICAL_FIELDS } from "./profile-traits.js";

export const PROFILE_TABS = {
  personality: ["profile-description", "profile-tone", "profile-relationship", "profile-story", "profile-limits"],
  physical: PHYSICAL_FIELDS.map((field) => field.id),
  writing: ["profile-style", "profile-examples"],
  gallery: ["gallery-upload-input", "gallery-prompt", "gallery-count"],
  memory: [],
  options: ["profile-bank", "persona-style", "persona-scenes", "persona-media", "profile-art-style"],
};

export function showProfileTab(find, name) {
  if (!Object.hasOwn(PROFILE_TABS, name)) return false;
  if (find(`profile-tab-${name}`).hidden) name = "personality";
  Object.keys(PROFILE_TABS).forEach((tab) => {
    const active = tab === name;
    const button = find(`profile-tab-${tab}`);
    button.classList.toggle("active", active);
    button.setAttribute("aria-selected", String(active));
    button.tabIndex = active ? 0 : -1;
    find(`profile-panel-${tab}`).hidden = !active;
  });
  return true;
}

export function filterProfiles(profiles, kind) {
  const list = profiles || [];
  if (kind === "user" || kind === "ai") return list.filter((profile) => profile.kind === kind);
  return list.slice();
}

export function nextProfileTab(name, key, tabs = Object.keys(PROFILE_TABS)) {
  const at = tabs.indexOf(name);
  if (at < 0) return null;
  if (key === "ArrowRight") return tabs[(at + 1) % tabs.length];
  if (key === "ArrowLeft") return tabs[(at + tabs.length - 1) % tabs.length];
  if (key === "Home") return tabs[0];
  if (key === "End") return tabs[tabs.length - 1];
  return null;
}
