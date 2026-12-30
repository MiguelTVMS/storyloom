export function savedSpacing(value) {
  return ["spaced", "cozy"].includes(value) ? value : "normal";
}

export const THEMES = ["system", "ocean", "porcelain"];

export function resolveTheme(stored, osDark) {
  if (stored === "ocean" || stored === "porcelain") return stored;
  return osDark ? "ocean" : "porcelain";
}

export function applyTheme(root, stored, osDark) {
  const theme = resolveTheme(stored, osDark);
  root.dataset.theme = theme;
  root.style.colorScheme = theme === "ocean" ? "dark" : "light";
  return theme;
}

export function readStoredTheme(storage) {
  const value = storage && storage.getItem("drph.theme");
  return THEMES.includes(value) ? value : "system";
}

export function savedTheme(value) {
  return THEMES.includes(value) ? value : "system";
}

export function osDarkFrom(nativeDark, mediaDark) {
  if (nativeDark === true || nativeDark === false) return nativeDark;
  return Boolean(mediaDark);
}
