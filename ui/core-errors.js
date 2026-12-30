import { CATALOG, format, namespaceFor } from "./locale-catalog.js";

// The core reports errors in English. Each errors catalog entry is one of those
// messages, so the text is matched against the English wording when it is shown.
const PLACEHOLDER = /\{([A-Za-z0-9_]+)\}/g;
const REFUSAL = "Image generation refused (";
const MAX_DEPTH = 3;

// Only these placeholders carry another error message.
const NESTED = new Set(["detail"]);

// These placeholders hold one word, which keeps broad templates off ordinary sentences.
const WORD = new Set(["repo", "url"]);

export function errorEntries(catalog) {
  const found = [];
  const walk = (node, prefix) => {
    for (const [key, value] of Object.entries(node)) {
      const path = prefix ? `${prefix}.${key}` : key;
      if (typeof value === "string") found.push([path, value]);
      else walk(value, path);
    }
  };
  walk(catalog, "");
  return found;
}

const literal = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

function compile(entries) {
  const exact = new Map();
  const templates = [];
  for (const [path, english] of entries) {
    const names = [];
    let pattern = "";
    let at = 0;
    let weight = 0;
    for (const match of english.matchAll(PLACEHOLDER)) {
      const before = english.slice(at, match.index);
      weight += before.length;
      pattern += `${literal(before)}(${WORD.has(match[1]) ? "\\S+?" : "[\\s\\S]+?"})`;
      names.push(match[1]);
      at = match.index + match[0].length;
    }
    if (!names.length) {
      exact.set(english, path);
      continue;
    }
    const rest = english.slice(at);
    templates.push({ path, names, regex: new RegExp(`^${pattern}${literal(rest)}$`), weight: weight + rest.length, open: english.startsWith("{") });
  }
  templates.sort((a, b) => b.weight - a.weight);
  return { exact, templates };
}

export function createErrorLocalizer(catalogs, fallback = CATALOG.default) {
  const index = compile(errorEntries(catalogs[fallback]));
  const translated = new Map();

  function table(locale) {
    if (!translated.has(locale)) translated.set(locale, new Map(errorEntries(catalogs[locale])));
    return translated.get(locale);
  }

  function match(text, locale, depth) {
    const known = index.exact.get(text);
    if (known) return table(locale).get(known);
    for (const template of index.templates) {
      const found = template.regex.exec(text);
      if (found && template.open && depth < MAX_DEPTH && /[:;] /.test(found[1])) {
        const inner = wrapped(text, locale, depth);
        if (inner !== null) return inner;
      }
      if (!found) continue;
      const values = {};
      template.names.forEach((name, i) => {
        const value = found[i + 1];
        values[name] = NESTED.has(name) ? translate(value, locale, depth + 1) : value;
      });
      return format(table(locale).get(template.path), values, locale);
    }
    return null;
  }

  // Other computers, command-line tools, and Error objects put a name before the message.
  function wrapped(text, locale, depth) {
    if (text.startsWith("Error: ")) {
      const inner = attempt(text.slice(7), locale, depth + 1);
      return inner === null ? null : inner;
    }
    for (let at = text.indexOf("; "); at !== -1; at = text.indexOf("; ", at + 2)) {
      const right = attempt(text.slice(at + 2), locale, depth + 1);
      if (right !== null) return `${translate(text.slice(0, at), locale, depth + 1)}; ${right}`;
    }
    const colon = text.indexOf(": ");
    if (colon > 0 && !text.slice(0, colon).includes("\n")) {
      const inner = attempt(text.slice(colon + 2), locale, depth + 1);
      if (inner !== null) return `${text.slice(0, colon)}: ${inner}`;
    }
    return null;
  }

  function attempt(text, locale, depth) {
    if (depth > MAX_DEPTH) return null;
    return match(text, locale, depth) ?? wrapped(text, locale, depth);
  }

  function translate(text, locale, depth = 0) {
    return attempt(text, locale, depth) ?? text;
  }

  return (value, locale) => {
    const text = String(value ?? "");
    if (locale === fallback || !Object.hasOwn(catalogs, locale) || text.includes(REFUSAL)) return text;
    const trimmed = text.trim();
    const found = trimmed ? attempt(trimmed, locale, 0) : null;
    return found ?? text;
  };
}

let localizer = null;

// Accepts a locale id or the app copy that a panel was given.
function localeFrom(language) {
  if (language && typeof language === "object") {
    return CATALOG.locales.find((id) => namespaceFor(id, "app") === language) || CATALOG.default;
  }
  return CATALOG.locale(language);
}

export function localizeError(value, language = CATALOG.default) {
  const locale = localeFrom(language);
  if (locale === CATALOG.default) return String(value ?? "");
  localizer ||= createErrorLocalizer(Object.fromEntries(CATALOG.locales.map((id) => [id, namespaceFor(id, "errors")])));
  return localizer(value, locale);
}
