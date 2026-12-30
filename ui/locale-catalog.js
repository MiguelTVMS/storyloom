import MANIFEST from "./locales/locales.json" with { type: "json" };
import appEn from "./locales/en-US/app.json" with { type: "json" };
import appPt from "./locales/pt-BR/app.json" with { type: "json" };
import conversationEn from "./locales/en-US/conversation.json" with { type: "json" };
import conversationPt from "./locales/pt-BR/conversation.json" with { type: "json" };
import safetyNoticeEn from "./locales/en-US/safety-notice.json" with { type: "json" };
import safetyNoticePt from "./locales/pt-BR/safety-notice.json" with { type: "json" };
import explanationsEn from "./locales/en-US/explanations.json" with { type: "json" };
import explanationsPt from "./locales/pt-BR/explanations.json" with { type: "json" };
import errorsEn from "./locales/en-US/errors.json" with { type: "json" };
import errorsPt from "./locales/pt-BR/errors.json" with { type: "json" };

export { MANIFEST };

// Each namespace the UI reads is imported above as JSON and listed here per locale.
const SHIPPED = {
  "en-US": {
    app: appEn,
    conversation: conversationEn,
    "safety-notice": safetyNoticeEn,
    explanations: explanationsEn,
    errors: errorsEn,
  },
  "pt-BR": {
    app: appPt,
    conversation: conversationPt,
    "safety-notice": safetyNoticePt,
    explanations: explanationsPt,
    errors: errorsPt,
  },
};

const PLACEHOLDER = /\{([A-Za-z0-9_]+)\}/g;
const NUMERIC = /^-?[0-9]+(\.[0-9]+)?$/;
const PLURAL_RULES = new Map();
const NUMBER_FORMATS = new Map();

function isGroup(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

export function isPlural(value) {
  return isGroup(value) && typeof value.$plural === "string";
}

function filled(value) {
  return typeof value === "string" && value.trim() !== "";
}

function own(object, key) {
  return isGroup(object) && Object.hasOwn(object, key) ? object[key] : undefined;
}

function kind(value) {
  if (typeof value === "string") return "text";
  if (Array.isArray(value)) return "list";
  if (isPlural(value)) return "plural";
  if (isGroup(value)) return "group";
  return "other";
}

function merge(source, translated) {
  if (kind(source) !== kind(translated)) return structuredClone(source);
  switch (kind(source)) {
    case "text":
      return filled(translated) ? translated : source;
    case "list":
      return source.map((item, index) => merge(item, translated[index]));
    case "plural":
      return filled(translated.other) ? structuredClone(translated) : structuredClone(source);
    default:
      return Object.fromEntries(Object.entries(source).map(([key, item]) => [key, merge(item, own(translated, key))]));
  }
}

function lookup(node, path) {
  if (Array.isArray(node)) {
    const [head, ...rest] = path.split(".");
    if (!/^[0-9]+$/.test(head) || Number(head) >= node.length) return undefined;
    const item = node[Number(head)];
    return rest.length ? lookup(item, rest.join(".")) : item;
  }
  if (kind(node) !== "group") return undefined;
  if (Object.hasOwn(node, path)) return node[path];
  for (let at = path.indexOf("."); at !== -1; at = path.indexOf(".", at + 1)) {
    const head = path.slice(0, at);
    if (Object.hasOwn(node, head)) {
      const found = lookup(node[head], path.slice(at + 1));
      if (found !== undefined) return found;
    }
  }
  return undefined;
}

function cached(cache, locale, Type) {
  if (!cache.has(locale)) cache.set(locale, new Type(locale));
  return cache.get(locale);
}

function countOf(value) {
  const count = typeof value === "string" && NUMERIC.test(value) ? Number(value) : value;
  return Number.isFinite(count) ? count : null;
}

// Each plural entry remembers its catalog's locale, so fill() needs no locale argument.
const PLURAL_LOCALES = new WeakMap();

function tagPlurals(node, locale) {
  if (isPlural(node)) PLURAL_LOCALES.set(node, locale);
  else if (node && typeof node === "object") Object.values(node).forEach((item) => tagPlurals(item, locale));
}

export function format(message, values = {}, locale) {
  const language = CATALOG.locale(locale ?? PLURAL_LOCALES.get(message) ?? MANIFEST.default);
  const args = isGroup(values) ? values : {};
  let template = message;
  let counted = null;
  if (isPlural(message)) {
    const name = message.$plural;
    const count = countOf(own(args, name));
    const category = count === null ? "other" : cached(PLURAL_RULES, language, Intl.PluralRules).select(count);
    template = filled(own(message, category)) ? message[category] : message.other;
    if (count !== null) counted = { name, text: cached(NUMBER_FORMATS, language, Intl.NumberFormat).format(count) };
  }
  return String(template).replace(PLACEHOLDER, (whole, key) => {
    if (counted && counted.name === key) return counted.text;
    const value = own(args, key);
    return value === undefined || value === null ? whole : String(value);
  });
}

function normalize(value) {
  return String(value ?? "").trim().replaceAll("_", "-").toLowerCase();
}

export function createCatalog(manifest, catalogs = {}, { onMissing = () => {} } = {}) {
  const ids = manifest.locales.map(({ id }) => id);
  const fallback = manifest.default;
  const merged = new Map();

  function parse(value) {
    const wanted = normalize(value);
    if (!wanted) return null;
    const found = manifest.locales.find(({ id, aliases = [] }) => [id, ...aliases].some((name) => normalize(name) === wanted));
    return found ? found.id : null;
  }

  function osLocale(value) {
    const tag = normalize(String(value ?? "").split(/[.@]/)[0]);
    const primary = tag.split("-")[0];
    return parse(tag) || parse(primary) || ids.find((id) => primary && normalize(id).split("-")[0] === primary) || null;
  }

  function locale(value) {
    return parse(value) || fallback;
  }

  function resolve(stored, osLanguage) {
    return parse(stored) || osLocale(osLanguage) || fallback;
  }

  function namespace(language, name) {
    const id = locale(language);
    const key = `${id}/${name}`;
    if (!merged.has(key)) {
      if (!own(own(catalogs, fallback), name)) onMissing(name);
      const source = own(own(catalogs, fallback), name) || {};
      const entry = merge(source, own(own(catalogs, id), name));
      tagPlurals(entry, id);
      merged.set(key, entry);
    }
    return merged.get(key);
  }

  function message(language, key) {
    const path = String(key);
    const dot = path.indexOf(".");
    const found = dot === -1 ? undefined : lookup(namespace(language, path.slice(0, dot)), path.slice(dot + 1));
    if (kind(found) === "text" || kind(found) === "plural") return found;
    onMissing(path);
    return undefined;
  }

  // Static markup accepts a bare `app` key or a `namespace.key` path into a loaded catalog.
  function markup(language, key) {
    const path = String(key);
    let found = lookup(namespace(language, "app"), path);
    if (found === undefined) {
      const dot = path.indexOf(".");
      const name = path.slice(0, dot);
      if (dot > 0 && own(own(catalogs, fallback), name)) found = lookup(namespace(language, name), path.slice(dot + 1));
    }
    if (kind(found) === "text" || kind(found) === "plural") return found;
    onMissing(path);
    return undefined;
  }

  function text(language, key) {
    const found = message(language, key);
    if (found === undefined) return String(key);
    return isPlural(found) ? found.other : found;
  }

  return {
    default: fallback,
    locales: ids,
    parse,
    locale,
    resolve,
    namespace,
    keysMatch: (name) => {
      const keys = (id) => Object.keys(own(own(catalogs, id), name) || {}).sort().join("\n");
      return ids.every((id) => keys(id) === keys(fallback));
    },
    message,
    markup,
    text,
    format: (language, key, values) => format(message(language, key) ?? String(key), values, locale(language)),
  };
}

// The browser preview logs lookups of unknown entries.
export function developmentLog(host = globalThis) {
  if (!host.document || host.__TAURI__) return undefined;
  const seen = new Set();
  return (key) => {
    if (seen.has(key)) return;
    seen.add(key);
    host.console.warn(`Unknown translation entry: ${key}`);
  };
}

export const CATALOG = createCatalog(MANIFEST, SHIPPED, { onMissing: developmentLog() });

export const namespaceFor = CATALOG.namespace;
export const localeFor = CATALOG.resolve;

export function perLocale(name) {
  return Object.fromEntries(CATALOG.locales.map((id) => [id, namespaceFor(id, name)]));
}
