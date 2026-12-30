import { readdirSync, readFileSync } from "node:fs";
import { renderedPage } from "./form-page.js";
import { join } from "node:path";

import { MANIFEST, namespaceFor } from "../locale-catalog.js";
import {
  CHAT_SECTIONS, MEMORY_SECTIONS, MODEL_PARTS, MODEL_SECTIONS, PROFILE_SECTIONS, SETTINGS_PAGES, SETUP_FIELDS, setupFieldsFor,
  TOOL_LABELS, TOOL_SECTIONS,
} from "../link-catalog.js";
import { MCP_CLIENTS, MCP_LABELS } from "../mcp-access.js";
import { MODEL_ACTIONS } from "../model-layout.js";
import { MODEL_TYPES } from "../model-view.js";
import { PHYSICAL_FIELDS } from "../profile-traits.js";
import { TYPE_FIELDS } from "../recommended.js";
import { SCREENS } from "../screens.js";
import { EXPLAINED_SETTINGS } from "../settings-help.js";
import { MODEL_HELP_CONTROLS, MODEL_HELP_PAGES } from "../setup-help.js";

// Which catalog each module's copy variables read. A module or variable that
// reads another catalog is left out until that catalog moves over.
const READERS = {
  "conversation-setup.js": ["copy()"],
  "link-navigation.js": ["copy", "copy()", "text"],
  "safety.js": [],
};

// `copy` is an image element here.
const UNRELATED = { "gallery-references.js": ["src", "alt"] };

export function readers(file, source) {
  if (READERS[file]) return READERS[file];
  const names = ["copy", "copy()", "stringsFor(...)"];
  if (file === "app.js") names.push("t()");
  for (const [, name] of source.matchAll(/\bconst (\w+) = (?:copy|t)\(\);/g)) names.push(name);
  return [...new Set(names)];
}

export function references(file, source, names = readers(file, source)) {
  const found = [];
  const unrelated = UNRELATED[file] || [];
  for (const reader of names) {
    const pattern = reader.replace("(...)", "\\((?:[^()]|\\([^()]*\\))*\\)").replace("()", "\\(\\)");
    const access = new RegExp(`(?:(?<![\\w$.-])|(?<=\\.\\.\\.)|(?<=\\bhooks\\.))${pattern}\\??\\.([A-Za-z_$][\\w$]*)(?:\\??\\.([A-Za-z_$][\\w$]*))?`, "g");
    for (const [whole, key, inner] of source.matchAll(access)) {
      if (key === "js" || unrelated.includes(key)) continue;
      found.push({ file, key, inner, use: whole });
    }
  }
  return found;
}

function block(source, name) {
  const match = new RegExp(`const ${name} = [\\[{]([\\s\\S]*?)\\n[\\]}];`).exec(source);
  return match ? [...match[1].matchAll(/"([\w.]+)"/g)].map((item) => item[1]) : [];
}

function sections(table) {
  return Object.values(table).flatMap((section) => [section.label, ...(section.fields || []).map(([, , label]) => label)]);
}

// Label tables that reach the catalog through `copy[label]`.
export function tableReferences(sources) {
  const tables = [];
  const add = (file, keys) => keys.forEach((key) => tables.push({ file, key }));
  for (const table of [SETTINGS_PAGES, PROFILE_SECTIONS, CHAT_SECTIONS, MEMORY_SECTIONS, MODEL_SECTIONS]) add("link-catalog.js", sections(table));
  add("link-catalog.js", [...SETUP_FIELDS, ...MODEL_TYPES.flatMap(setupFieldsFor), ...Object.values(TOOL_SECTIONS).flat()].map(([, , label]) => label));
  add("link-catalog.js", [...MODEL_PARTS.map(([, label]) => label), ...Object.values(TOOL_LABELS)]);
  add("screens.js", SCREENS);
  add("profile-traits.js", PHYSICAL_FIELDS.map(({ label }) => label));
  add("model-layout.js", MODEL_ACTIONS.map(([, , key]) => key));
  add("mcp-access.js", [...Object.values(MCP_CLIENTS), ...Object.values(MCP_LABELS)]);
  add("recommended.js", Object.values(TYPE_FIELDS).flat().flatMap((field) => [field.label, ...(field.options || []).map(([, label]) => label)]));
  for (const { label, controls } of Object.values(EXPLAINED_SETTINGS)) add("settings-help.js", [label, ...controls.map(([, key]) => key)]);
  add("setup-help.js", [...Object.values(MODEL_HELP_PAGES).map(([key]) => key), ...MODEL_HELP_CONTROLS.map(([, key]) => key)].filter((key) => !key.startsWith("c.")));

  add("app.js", block(sources["app.js"], "HELP_LABELS"));
  const menu = sources["context-menu.js"];
  for (const name of ["SHORT_IDS", "GALLERY_LABELS"]) {
    const body = new RegExp(`const ${name} = \\{([\\s\\S]*?)\\n\\};`).exec(menu)[1];
    add("context-menu.js", [...body.matchAll(/:\s*"([\w.]+)"/g)].map(([, key]) => key));
  }
  add("context-menu.js", [.../const SHORT_PREFIXES = \[([\s\S]*?)\n\];/.exec(menu)[1].matchAll(/,\s*"(\w+)"\]/g)].map(([, key]) => key));
  add("context-menu.js", [...menu.matchAll(/remoteAction\("[^"]+",\s*"(\w+)"/g)].map(([, key]) => key));
  add("link-navigation.js", [...sources["link-navigation.js"].matchAll(/error: "(\w+)"/g)].map(([, key]) => key));
  return tables;
}

export function uiSources(root) {
  return Object.fromEntries(readdirSync(root).filter((file) => file.endsWith(".js")).sort().map((file) => [file, readFileSync(join(root, file), "utf8")]));
}

function resolve(catalog, path) {
  if (Object.hasOwn(catalog, path)) return catalog[path];
  return path.split(".").reduce((node, part) => (node && typeof node === "object" && Object.hasOwn(node, part) ? node[part] : undefined), catalog);
}

export function referenceReport(catalog, refs, markup = "", namespaces = {}) {
  const missing = [];
  const used = new Set();
  for (const { file, key, inner, use } of refs) {
    const value = resolve(catalog, key);
    if (value === undefined) {
      missing.push(`${file}: ${use || key}`);
      continue;
    }
    used.add(Object.hasOwn(catalog, key) ? key : key.split(".")[0]);
    const isGroup = value && typeof value === "object" && !Array.isArray(value) && typeof value.$plural !== "string";
    if (inner && isGroup && !Object.hasOwn(value, inner)) missing.push(`${file}: ${use}`);
  }
  for (const [, key] of markup.matchAll(/\sdata-i18n[\w-]*\s*=\s*["']?([^"'\s>]+)/g)) {
    const path = resolve(catalog, key) === undefined ? key.replace(/^app\./, "") : key;
    const [name, ...rest] = key.split(".");
    if (resolve(catalog, path) === undefined && Object.hasOwn(namespaces, name) && resolve(namespaces[name], rest.join(".")) !== undefined) continue;
    if (resolve(catalog, path) === undefined) missing.push(`index.html: ${key}`);
    else used.add(Object.hasOwn(catalog, path) ? path : path.split(".")[0]);
  }
  const unused = Object.keys(catalog).filter((key) => !used.has(key));
  return { missing, unused };
}

export function appReferences(root, catalog) {
  const sources = uiSources(root);
  const refs = [...Object.entries(sources).flatMap(([file, source]) => references(file, source)), ...tableReferences(sources)];
  const namespaces = Object.fromEntries(MANIFEST.namespaces.filter((name) => name !== "app" && name !== "core").map((name) => [name, namespaceFor(MANIFEST.default, name)]));
  return { refs, ...referenceReport(catalog, refs, renderedPage(), namespaces) };
}

// Modules whose copy variables read a namespace other than app.
const OTHER_READERS = {
  conversation: { modules: { "conversation-setup.js": ["copy", "c", "words()"], "providers.js": ["c", "words()"], "provider-controls.js": ["c"] }, caller: "conversationCopy(...)" },
  "safety-notice": { modules: { "safety.js": ["copy"] }, caller: "safetyCopy(...)" },
};

export function namespaceReferences(root, namespace) {
  const sources = uiSources(root);
  const { modules, caller } = OTHER_READERS[namespace];
  const refs = Object.entries(sources).flatMap(([file, source]) => references(file, source, [...(modules[file] || []), caller]));
  if (namespace === "conversation") {
    for (const [, key] of MODEL_HELP_CONTROLS) if (key.startsWith("c.")) refs.push({ file: "setup-help.js", key: key.slice(2) });
  }
  return { refs, ...referenceReport(namespaceFor(MANIFEST.default, namespace), refs) };
}

// Lists the explanation entries the pages and controls ask for, and the stored ones.
export function explanationEntries(catalog = namespaceFor(MANIFEST.default, "explanations")) {
  const asked = ["column.title", "column.resize", "column.save"];
  for (const [page, { controls }] of Object.entries(EXPLAINED_SETTINGS)) {
    asked.push(`settings.${page}.page`, ...controls.map(([, label]) => `settings.${page}.${label}`));
  }
  for (const page of Object.keys(MODEL_HELP_PAGES)) asked.push(`models.${page}`);
  for (const [id] of MODEL_HELP_CONTROLS) asked.push(`setup.${id}`);
  const stored = [];
  const walk = (node, prefix) => {
    for (const [key, value] of Object.entries(node)) {
      const path = prefix ? `${prefix}.${key}` : key;
      if (value && typeof value === "object") walk(value, path);
      else stored.push(path);
    }
  };
  walk(catalog, "");
  return { missing: asked.filter((path) => !stored.includes(path)), unused: stored.filter((path) => !asked.includes(path)) };
}
