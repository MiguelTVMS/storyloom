import { CATALOG, format, localeFor, MANIFEST, namespaceFor, perLocale } from "./locale-catalog.js";

export { CATALOG, MANIFEST, format, localeFor, namespaceFor };

export const STRINGS = perLocale("app");

// Fills a catalog message, using the plural rules of the language it came from.
export function fill(template, values) {
  return format(template, values);
}

export function resolveLanguage(stored, navigatorLanguage) {
  return localeFor(stored, navigatorLanguage);
}

export function stringsFor(stored, navigatorLanguage) {
  return namespaceFor(resolveLanguage(stored, navigatorLanguage), "app");
}

export function localeKeysMatch() {
  return CATALOG.keysMatch("app");
}

// Older versions mirrored the language choice here. settings.json is now the only copy.
const LEGACY_KEY = "drph.lang";

export function legacyLanguage(storage) {
  return CATALOG.parse(storage.getItem(LEGACY_KEY));
}

/** Retires the legacy copy and returns the language from the saved settings. */
export function migrateLanguage(storage, saved) {
  const legacy = legacyLanguage(storage);
  storage.removeItem(LEGACY_KEY);
  return saved || legacy || "system";
}

/** The core's OS language when known, otherwise the browser's first language. */
export function systemLanguage(coreLanguage, browser = {}) {
  if (typeof coreLanguage === "string" && coreLanguage.trim()) return coreLanguage;
  return browser.languages?.[0] || browser.language || "";
}

/** Menu entries, each language named in its own language. */
export function languageOptions(copy) {
  return [["system", copy.followOs], ...MANIFEST.locales.map(({ id, name }) => [id, name || id])];
}

export function fillLanguageMenu(menu, document, copy) {
  const language = CATALOG.parse(menu.value);
  menu.replaceChildren(...languageOptions(copy).map(([id, text]) => {
    const option = document.createElement("option");
    option.value = id;
    option.textContent = text;
    if (id !== "system") option.lang = id;
    return option;
  }));
  menu.value = language || "system";
}

const MARKUP = [
  ["data-i18n", (node, text) => { node.textContent = text; }],
  ["data-i18n-aria", (node, text) => node.setAttribute("aria-label", text)],
  ["data-i18n-placeholder", (node, text) => { node.placeholder = text; }],
  ["data-i18n-title", (node, text) => { node.title = text; }],
];

// An attribute names an app key, or `namespace.key` for another catalog the UI loads.
export function markupText(key, locale) {
  const message = CATALOG.markup(locale, key);
  return message === undefined ? undefined : format(message);
}

export function translateMarkup(doc, locale) {
  const messages = new Map();
  for (const [attribute, write] of MARKUP) {
    doc.querySelectorAll(`[${attribute}]`).forEach((node) => {
      const key = node.getAttribute(attribute);
      if (!messages.has(key)) messages.set(key, markupText(key, locale));
      const text = messages.get(key);
      if (text !== undefined) write(node, text);
    });
  }
}
