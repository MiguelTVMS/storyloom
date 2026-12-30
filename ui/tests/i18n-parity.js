import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

import { helpHeadings } from "../help.js";
import { isPlural } from "../locale-catalog.js";

// The same rules and reports as crates/storyloom-core/i18n_validate.rs.
const SOURCE = "en-US";
const FORMS = ["zero", "one", "two", "few", "many", "other"];
const MANIFEST = { locale: "manifest", file: "ui/locales/locales.json" };

// Forms a translation must give. `many` in pt-BR is a CLDR style form and may
// be left out, so the formatter falls back to `other`.
export const PLURAL_FORMS = {
  "en-US": { required: ["one", "other"], allowed: ["one", "other"] },
  "pt-BR": { required: ["one", "other"], allowed: ["one", "many", "other"] },
};

const path = (parent, key) => (parent ? `${parent}.${key}` : String(key));
const filled = (text) => typeof text === "string" && text.trim() !== "";
const safeName = (name) => /^[A-Za-z0-9_-]+$/.test(name);
const normalize = (name) => name.trim().replaceAll("_", "-").toLowerCase();

function report(out, { locale, file }, where, problem) {
  out.push(`[${locale}] ${file}: ${where ? `${where}: ` : ""}${problem}`);
}

export function duplicateKeys(source) {
  const tokens = source.match(/"(?:\\.|[^"\\])*"|[{}[\]:,]|[^\s{}[\]:,"]+/g) || [];
  let index = 0;
  const found = [];
  const value = (where) => {
    const token = tokens[index++];
    if (token === "{") {
      const keys = new Set();
      while (tokens[index] !== "}") {
        if (tokens[index] === ",") {
          index += 1;
          continue;
        }
        const key = JSON.parse(tokens[index]);
        index += 2;
        if (keys.has(key)) found.push(path(where, key));
        keys.add(key);
        value(path(where, key));
      }
      index += 1;
    } else if (token === "[") {
      let item = 0;
      while (tokens[index] !== "]") {
        if (tokens[index] === ",") {
          index += 1;
          continue;
        }
        value(path(where, item++));
      }
      index += 1;
    }
  };
  if (tokens.length) value("");
  return found;
}

function placeholders(...texts) {
  return [...new Set(texts.flatMap((text) => [...text.matchAll(/\{([A-Za-z0-9_]+)\}/g)].map((match) => match[1])))].sort().join(",");
}

function pluralPlaceholders(entry) {
  return placeholders(...FORMS.map((name) => entry[name]).filter((form) => typeof form === "string"));
}

function kind(value) {
  if (typeof value === "string") return "text";
  if (Array.isArray(value)) return "list";
  if (isPlural(value)) return "plural";
  if (value !== null && typeof value === "object") return "group";
  return "invalid";
}

function inspect(node, at, where, out) {
  switch (kind(node)) {
    case "text":
      if (!filled(node)) report(out, at, where, "empty");
      break;
    case "list":
      node.forEach((item, index) => inspect(item, at, path(where, index), out));
      break;
    case "group":
      for (const [key, item] of Object.entries(node)) inspect(item, at, path(where, key), out);
      break;
    case "plural": {
      const forms = PLURAL_FORMS[at.locale] || { required: ["other"], allowed: ["other"] };
      if (!node.$plural) report(out, at, where, "plural count name is empty");
      for (const name of forms.required) if (!Object.hasOwn(node, name)) report(out, at, where, `missing plural ${name}`);
      for (const [name, item] of Object.entries(node)) {
        if (name === "$plural") continue;
        if (!forms.allowed.includes(name)) report(out, at, where, `unexpected plural ${name}`);
        else if (!filled(item)) report(out, at, path(where, name), "empty");
      }
      break;
    }
    default:
      report(out, at, where, "unsupported value");
  }
}

function compare(source, translated, at, where, out) {
  const type = kind(source);
  if (type !== kind(translated)) {
    report(out, at, where, "type differs from en-US");
    return;
  }
  if (type === "text") {
    if (placeholders(source) !== placeholders(translated)) report(out, at, where, "placeholders differ from en-US");
  } else if (type === "plural") {
    if (source.$plural !== translated.$plural) report(out, at, where, "plural count differs from en-US");
    if (pluralPlaceholders(source) !== pluralPlaceholders(translated)) report(out, at, where, "placeholders differ from en-US");
  } else if (type === "list") {
    source.forEach((item, index) => {
      if (index < translated.length) compare(item, translated[index], at, path(where, index), out);
      else report(out, at, path(where, index), "missing");
    });
    for (let index = source.length; index < translated.length; index += 1) report(out, at, path(where, index), "not in en-US");
  } else if (type === "group") {
    for (const [key, item] of Object.entries(source)) {
      if (Object.hasOwn(translated, key)) compare(item, translated[key], at, path(where, key), out);
      else report(out, at, path(where, key), "missing");
    }
    for (const key of Object.keys(translated)) if (!Object.hasOwn(source, key)) report(out, at, path(where, key), "not in en-US");
  }
}

function read(root, file) {
  try {
    return readFileSync(join(root, file.replace(/^ui\//, "")), "utf8");
  } catch {
    return null;
  }
}

function load(root, at, out) {
  const source = read(root, at.file);
  if (source === null) {
    report(out, at, "", "missing file");
    return undefined;
  }
  let value;
  try {
    value = JSON.parse(source);
  } catch {
    report(out, at, "", "invalid JSON");
    return undefined;
  }
  for (const key of duplicateKeys(source)) report(out, at, key, "duplicate key");
  return value;
}

function listed(manifest, list, out) {
  if (!Array.isArray(manifest?.[list])) {
    report(out, MANIFEST, list, "must be a list");
    return [];
  }
  const seen = new Set();
  manifest[list].forEach((name, index) => {
    const where = `${list}.${index}`;
    if (typeof name !== "string") report(out, MANIFEST, where, "must be text");
    else if (!safeName(name)) report(out, MANIFEST, where, "invalid name");
    else if (seen.has(name)) report(out, MANIFEST, where, `repeated ${name}`);
    else seen.add(name);
  });
  return [...seen];
}

function localeIds(manifest, out) {
  if (!Array.isArray(manifest?.locales)) {
    report(out, MANIFEST, "locales", "must be a list");
    return [];
  }
  const names = new Set();
  const ids = [];
  manifest.locales.forEach((locale, index) => {
    const id = locale?.id;
    if (typeof id !== "string" || !safeName(id)) return report(out, MANIFEST, `locales.${index}.id`, "invalid locale id");
    if (names.has(normalize(id))) return report(out, MANIFEST, id, "repeated locale");
    names.add(normalize(id));
    ids.push(id);
    if (!filled(locale.name)) report(out, MANIFEST, id, "missing name");
    if (!Object.hasOwn(PLURAL_FORMS, id)) report(out, MANIFEST, id, "no plural rule");
    for (const alias of (Array.isArray(locale.aliases) ? locale.aliases : []).filter((name) => typeof name === "string")) {
      if (names.has(normalize(alias))) report(out, MANIFEST, alias, "repeated locale");
      names.add(normalize(alias));
    }
    return undefined;
  });
  return ids;
}

const isFolder = (folder) => existsSync(folder) && statSync(folder).isDirectory();

function page(root, at, out) {
  const text = read(root, at.file);
  if (text === null) report(out, at, "", "missing page");
  else if (!filled(text)) report(out, at, "", "empty page");
  else return helpHeadings(text).map(({ id }) => id);
  return null;
}

function compareHeadings(english, other, at, out) {
  if (english.length === other.length && english.every((id, index) => id === other[index])) return;
  const before = out.length;
  for (const id of english) if (!other.includes(id)) report(out, at, `#${id}`, "missing heading");
  for (const id of other) if (!english.includes(id)) report(out, at, `#${id}`, "heading not in en-US");
  if (out.length === before) report(out, at, "", "heading order differs from en-US");
}

export function parityProblems(root) {
  const out = [];
  const manifest = load(root, MANIFEST, out);
  if (manifest === undefined) return out;
  if (manifest?.default !== SOURCE) report(out, MANIFEST, "default", "must be en-US");
  const ids = localeIds(manifest, out);
  if (!ids.includes(SOURCE)) report(out, MANIFEST, "locales", "en-US is not listed");
  const namespaces = listed(manifest, "namespaces", out);
  const help = listed(manifest, "help", out);
  const reference = listed(manifest, "reference", out);

  const locales = join(root, "locales");
  for (const folder of isFolder(locales) ? readdirSync(locales).sort() : []) {
    if (!isFolder(join(locales, folder))) continue;
    const file = `ui/locales/${folder}`;
    if (!ids.includes(folder)) {
      report(out, { locale: folder, file }, "", "unlisted locale folder");
      continue;
    }
    for (const name of readdirSync(join(locales, folder)).sort()) {
      if (name.endsWith(".json") && !namespaces.includes(name.slice(0, -5))) report(out, { locale: folder, file: `${file}/${name}` }, "", "unregistered namespace");
    }
  }

  const present = ids.filter((id) => {
    if (!namespaces.length || isFolder(join(locales, id))) return true;
    report(out, { locale: id, file: `ui/locales/${id}` }, "", "missing locale folder");
    return false;
  });
  for (const namespace of namespaces) {
    const loaded = [];
    for (const locale of present) {
      const at = { locale, file: `ui/locales/${locale}/${namespace}.json` };
      const value = load(root, at, out);
      if (value === undefined) continue;
      if (kind(value) !== "group") {
        report(out, at, "", "catalog must be an object");
        continue;
      }
      inspect(value, at, "", out);
      loaded.push({ at, value });
    }
    const english = loaded.find(({ at }) => at.locale === SOURCE);
    if (english) for (const { at, value } of loaded) if (at.locale !== SOURCE) compare(english.value, value, at, "", out);
  }

  for (const [folder, pages] of [["help", help], ["reference", reference]]) {
    for (const name of pages) {
      const loaded = [];
      for (const locale of ids) {
        const at = { locale, file: `ui/${folder}/${locale}/${name}.md` };
        const headings = page(root, at, out);
        if (headings) loaded.push({ at, headings });
      }
      const english = folder === "help" && loaded.find(({ at }) => at.locale === SOURCE);
      if (english) for (const { at, headings } of loaded) if (at.locale !== SOURCE) compareHeadings(english.headings, headings, at, out);
    }
  }
  return out;
}
