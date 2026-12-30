export const SCREENS = ["chats", "profiles", "memory", "models", "settings", "help"];

const VIEW_KEY = "drph.view";

export function isScreen(name) {
  return SCREENS.includes(name);
}

export function showScreen(find, name) {
  if (!isScreen(name)) return false;
  SCREENS.forEach((screen) => {
    const active = screen === name;
    find(`view-${screen}`).hidden = !active;
    const button = find(`nav-${screen}`);
    button.classList.toggle("active", active);
    if (active) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  });
  return true;
}

// Session storage survives a page reload but not a restart, so live reload
// keeps the open screen and a fresh start still opens Chats.
export function readScreen(storage) {
  const stored = storage && storage.getItem(VIEW_KEY);
  return isScreen(stored) ? stored : "chats";
}

export function storeScreen(storage, name) {
  if (storage && isScreen(name)) storage.setItem(VIEW_KEY, name);
}
