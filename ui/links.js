import { fillMessage } from "./chat-view.js";
import { HELP_TOPICS, helpHeadings, helpLanguage, topicLabel } from "./help.js";
import { stringsFor } from "./i18n.js";
import {
  CHAT_SECTIONS, LINK_FORMAT, MEMORY_SECTIONS, MODEL_PARTS, MODEL_SECTIONS, PROFILE_SECTIONS,
  SETTINGS_PAGES, setupFieldsFor, TOOL_LABELS, TOOL_SECTIONS,
} from "./link-catalog.js";
import { MODEL_TYPES, SHOWN_MODEL_TOOLS, modelTypeLabel } from "./model-view.js";
import { lengthName, responseLinkKey } from "./response-settings.js";
import { SCREENS } from "./screens.js";

export const LINK_SCHEME = "storyloom://";
const ROOTS = [...SCREENS, "gallery"];

export function encodePart(part) {
  return encodeURIComponent(String(part)).replace(/[!'()*]/g, (char) => `%${char.charCodeAt(0).toString(16).toUpperCase()}`);
}

export function appLink(...parts) {
  return LINK_SCHEME + parts.map(encodePart).join("/");
}

function decodePart(part) {
  try {
    return decodeURIComponent(part);
  } catch (_err) {
    return part;
  }
}

function splitPath(path) {
  const parts = path.split("/").filter(Boolean).map(decodePart);
  if (!parts.length) return null;
  parts[0] = parts[0].toLowerCase();
  return ROOTS.includes(parts[0]) ? parts : null;
}

// Reads one pasted or typed link. `loose` also accepts a bare path such as settings/appearance.
export function parseLink(input, loose = false) {
  let text = String(input || "").trim();
  const markdown = /^\[[^\]]*\]\(\s*<?([^)\s>]+)>?\s*\)$/.exec(text);
  if (markdown) text = markdown[1];
  text = text.replace(/^[<`"']+|[>`"']+$/g, "").trim();
  const scheme = /^(?:storyloom|drph):(?:\/\/)?(.*)$/i.exec(text);
  if (scheme) return splitPath(scheme[1]);
  const hash = /^(?:[a-z][a-z0-9+.-]*:\/\/[^#]*)?#\/(.*)$/i.exec(text);
  if (hash) return splitPath(hash[1]);
  if (loose && !/\s/.test(text)) return splitPath(text);
  return null;
}

export function linkFromLocation(location) {
  const query = new URLSearchParams(location.search || "").get("link");
  if (query) return query;
  const hash = String(location.hash || "");
  return hash.startsWith("#/") ? hash : "";
}

export function keyName(name) {
  return String(name || "").trim().toLowerCase().replace(/-/g, "_");
}

function fieldNamed(fields, name) {
  const wanted = keyName(name);
  return fields.find(([key, element]) => key === wanted || keyName(element) === wanted) || null;
}

export function labelOf(copy, label) {
  return copy[label];
}

const LINK_PATTERN = /\[([^\]\n]+)\]\(\s*<?((?:storyloom|drph):\/\/[^\s)>]+)>?\s*\)|<((?:storyloom|drph):\/\/[^\s<>]+)>|`((?:storyloom|drph):\/\/[^`\s]+)`|((?:storyloom|drph):\/\/[^\s<>()`"'[\]*|]+)/gi;

export function linkParts(text) {
  const source = String(text || "");
  const parts = [];
  let last = 0;
  LINK_PATTERN.lastIndex = 0;
  for (let match = LINK_PATTERN.exec(source); match; match = LINK_PATTERN.exec(source)) {
    let raw = match[2] || match[3] || match[4] || match[5];
    let end = match.index + match[0].length;
    if (match[5]) {
      const trimmed = raw.replace(/[.,;:!?}]+$/, "");
      end -= raw.length - trimmed.length;
      raw = trimmed;
    }
    const parsed = parseLink(raw);
    if (!parsed) continue;
    if (match.index > last) parts.push({ text: source.slice(last, match.index) });
    const link = appLink(...parsed);
    parts.push({ link, text: match[1] ? match[1].replace(/\*\*/g, "") : link });
    last = end;
  }
  if (last < source.length) parts.push({ text: source.slice(last) });
  return parts;
}

export function fillLinkedMessage(doc, node, text, scenes) {
  const parts = linkParts(text);
  if (!parts.some((part) => part.link)) return fillMessage(node, text, scenes);
  node.replaceChildren();
  parts.forEach((part) => {
    if (part.link) {
      const anchor = doc.createElement("a");
      anchor.className = "app-link";
      anchor.href = part.link;
      anchor.title = part.link;
      anchor.setAttribute("data-app-link", part.link);
      anchor.textContent = part.text;
      node.append(anchor);
      return;
    }
    const holder = doc.createElement("span");
    fillMessage(holder, part.text, scenes);
    [...holder.childNodes].forEach((child) => node.append(child));
  });
  return node;
}

export { fieldNamed };

function entry(kind, label, ...parts) {
  return { kind, label, link: appLink(...parts) };
}

function fieldEntries(kind, prefix, owner, sections, copy) {
  return Object.entries(sections).flatMap(([name, section]) => {
    const title = `${prefix} › ${labelOf(copy, section.label)}`;
    return [
      entry(kind, title, ...owner, name),
      ...section.fields.map(([key, , label]) => entry(kind, `${title} › ${labelOf(copy, label)}`, ...owner, name, key)),
    ];
  });
}

// Every link that does not depend on saved items, with placeholders for ids.
export function staticLinks(language, pages) {
  return linksFrom(stringsFor(helpLanguage(language)), pages);
}

export function linksFrom(copy, pages) {
  const items = SCREENS.map((screen) => entry("screens", copy[screen], screen));
  for (const [page, section] of Object.entries(SETTINGS_PAGES)) {
    const title = `${copy.settings} › ${labelOf(copy, section.label)}`;
    items.push(entry("settings", title, "settings", page));
    section.fields.forEach(([key, , label]) => items.push(entry("settings", `${title} › ${labelOf(copy, label)}`, "settings", page, key)));
  }
  for (const format of ["sms", "long-text"]) {
    const name = format === "sms" ? copy.responseSms : copy.responseLongText;
    items.push(entry("settings", `${name} › ${copy.responseStyle}`, "settings", "responses", responseLinkKey(format, "style")));
    for (const length of ["short", "normal", "long", "longest"]) {
      items.push(entry("settings", `${name} › ${lengthName(length, copy)}`, "settings", "responses", responseLinkKey(format, length)));
    }
  }
  items.push(entry("profiles", copy.newProfile, "profiles", "new"));
  items.push(...fieldEntries("profiles", copy.profiles, ["profiles", "PROFILE_ID"], PROFILE_SECTIONS, copy));
  items.push(entry("gallery", copy.tabGallery, "gallery", "PROFILE_ID", "ITEM_ID"));
  items.push(entry("chats", copy.newChat, "chats", "new"));
  items.push(...fieldEntries("chats", copy.chats, ["chats", "CHAT_ID"], CHAT_SECTIONS, copy));
  items.push(...fieldEntries("memory", copy.memory, ["memory", "BANK_ID"], MEMORY_SECTIONS, copy));
  for (const type of MODEL_TYPES) {
    const title = `${copy.setups} › ${modelTypeLabel(type, copy)}`;
    items.push(entry("models", title, "models", "setups", type));
    setupFieldsFor(type).forEach(([key, , label]) => items.push(entry("models", `${title} › ${copy[label]}`, "models", "setups", type, key)));
  }
  for (const tool of SHOWN_MODEL_TOOLS) {
    const title = `${copy.models} › ${copy[TOOL_LABELS[tool]]}`;
    items.push(entry("models", title, "models", tool));
    TOOL_SECTIONS[tool].forEach(([key, , label]) => items.push(entry("models", `${title} › ${copy[label]}`, "models", tool, key)));
  }
  for (const [name, section] of Object.entries(MODEL_SECTIONS)) {
    items.push(entry("models", `${copy.model} › ${copy[section.label]}`, "models", "MODEL_ID", name));
  }
  MODEL_PARTS.forEach(([role, label]) => items.push(entry("models", `${copy.imageParts} › ${copy[label]}`, "models", "MODEL_ID", "parts", role)));
  for (const topic of HELP_TOPICS) {
    const markdown = pages(topic.id);
    const title = `${copy.help} › ${topicLabel(markdown, topic.id)}`;
    items.push(entry("help", title, "help", topic.id));
    helpHeadings(markdown).filter((heading) => heading.level > 1)
      .forEach((heading) => items.push(entry("help", `${title} › ${heading.text}`, "help", topic.id, heading.id)));
  }
  return items;
}

function fold(text) {
  return String(text || "").normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().replace(/[_-]/g, " ");
}

export function findLinks(items, { query = "", kind = "", limit = 40 } = {}) {
  const words = fold(query).split(/\s+/).filter(Boolean);
  const wanted = String(kind || "").trim().toLowerCase();
  const scored = items
    .filter((item) => !wanted || item.kind === wanted)
    .map((item, index) => {
      const hay = fold(`${item.label} ${item.link}`);
      return { item, index, score: words.filter((word) => hay.includes(word)).length };
    })
    .filter((row) => !words.length || row.score > 0)
    .sort((a, b) => b.score - a.score || a.index - b.index);
  const best = scored.filter((row) => !words.length || row.score === scored[0].score);
  return { total: best.length, links: best.slice(0, limit).map((row) => row.item) };
}

export { LINK_FORMAT };
