import { CATALOG, MANIFEST } from "./i18n.js";

export const HELP_LANGUAGES = [...CATALOG.locales];

export const HELP_TOPICS = MANIFEST.help.map((id) => ({ id, file: `${id}.md` }));
export const REFERENCE_PAGES = [...(MANIFEST.reference || [])];

export function helpLanguage(language) {
  return CATALOG.locale(language);
}

export function helpTopic(id) {
  return HELP_TOPICS.find((topic) => topic.id === id) || HELP_TOPICS[0];
}

export function helpPath(language, topicId) {
  return `help/${helpLanguage(language)}/${helpTopic(topicId).file}`;
}

/** Languages to try for one topic: the requested one, then English. */
export function helpAttempts(language) {
  return [...new Set([helpLanguage(language), CATALOG.default])];
}

// The desktop shell answers a missing file with the app's HTML page.
export function helpFound(markdown) {
  return typeof markdown === "string" && markdown.trim() !== "" && !/^\s*<(!doctype|html)\b/i.test(markdown);
}

export function referencePath(language, name) {
  return `reference/${helpLanguage(language)}/${name}.md`;
}

/** Loads Help pages, with English for a topic the requested language lacks. */
export function createHelpLoader(fetchPage = (path) => fetch(path), pathFor = helpPath) {
  const cache = new Map();
  async function page(language, topicId) {
    const path = pathFor(language, topicId);
    if (cache.has(path)) return cache.get(path);
    try {
      const response = await fetchPage(path);
      if (!response.ok) return null;
      const markdown = await response.text();
      if (!helpFound(markdown)) return null;
      cache.set(path, markdown);
      return markdown;
    } catch (_err) {
      return null;
    }
  }
  return {
    async load(language, topicId) {
      for (const attempt of helpAttempts(language)) {
        const markdown = await page(attempt, topicId);
        if (markdown) return { language: attempt, markdown };
      }
      return null;
    },
  };
}

/** Follows the section links inside a reference page. */
export function bindReferenceJumps(article) {
  article.addEventListener("click", (event) => {
    const anchor = event.target?.closest?.("a[data-readme-jump]");
    if (!anchor) return;
    event.preventDefault();
    const jump = anchor.getAttribute("data-readme-jump");
    const target = [...article.querySelectorAll("[data-readme-anchor]")].find((node) => node.getAttribute("data-readme-anchor") === jump);
    target?.scrollIntoView({ block: "start" });
  });
}

export function escapeHtml(value) {
  return String(value).replace(/[&<>"]/g, (char) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[char]));
}

export function slug(text) {
  return String(text)
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

function headingParts(line) {
  const match = /^(#{1,3})\s+(.+)$/.exec(line);
  if (!match) return null;
  const raw = match[2].trim();
  const tagged = /^(.*?)\s*\{#([a-z0-9-]+)\}$/.exec(raw);
  const text = tagged ? tagged[1].trim() : raw;
  return { level: match[1].length, text, id: tagged ? tagged[2] : slug(text) };
}

function inline(text) {
  let out = escapeHtml(text);
  out = out.replace(/`([^`]+)`/g, "<code>$1</code>");
  out = out.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  out = out.replace(/\*([^*]+)\*/g, "<em>$1</em>");
  out = out.replace(/\[([^\]]+)\]\(([^)]+)\)/g, (_, label, href) => {
    const safe = /^(#[a-z0-9-]+|[a-z0-9./-]+|(?:storyloom|drph):\/\/[a-z0-9._~%/-]+)$/i.test(href) ? href : "";
    return safe ? `<a href="${escapeHtml(safe)}">${label}</a>` : label;
  });
  return out;
}

export function helpHeadings(source) {
  return String(source || "")
    .split(/\r?\n/)
    .map(headingParts)
    .filter(Boolean);
}

// Topic buttons, with the sections of the open topic listed right under it.
export function renderHelpNav(document, nav, pages, openId, open) {
  const button = (className, label, language, onClick) => {
    const node = document.createElement("button");
    node.type = "button";
    node.className = className;
    node.lang = language;
    node.textContent = label;
    node.addEventListener("click", onClick);
    nav.append(node);
    return node;
  };
  nav.replaceChildren();
  for (const page of pages) {
    const topic = button("help-topic", topicLabel(page.markdown, page.id), page.language, () => open(page.id, ""));
    topic.dataset.topic = page.id;
    if (page.id !== openId) continue;
    topic.setAttribute("aria-current", "true");
    for (const heading of helpHeadings(page.markdown).filter((entry) => entry.level > 1)) {
      button("help-section", heading.text, page.language, () => open(page.id, heading.id)).dataset.section = heading.id;
    }
  }
}

export function renderMarkdown(source) {
  const lines = String(source || "").replace(/\r\n/g, "\n").split("\n");
  const html = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (!line.trim()) {
      index += 1;
      continue;
    }
    if (line.startsWith("```")) {
      const body = [];
      index += 1;
      while (index < lines.length && !lines[index].startsWith("```")) {
        body.push(lines[index]);
        index += 1;
      }
      if (index < lines.length) index += 1;
      html.push(`<pre><code>${escapeHtml(body.join("\n"))}</code></pre>`);
      continue;
    }
    const heading = headingParts(line);
    if (heading) {
      html.push(`<h${heading.level} id="${heading.id}">${inline(heading.text)}</h${heading.level}>`);
      index += 1;
      continue;
    }
    if (/^[-*]\s+/.test(line)) {
      const items = [];
      while (index < lines.length && /^[-*]\s+/.test(lines[index])) {
        items.push(`<li>${inline(lines[index].replace(/^[-*]\s+/, ""))}</li>`);
        index += 1;
      }
      html.push(`<ul>${items.join("")}</ul>`);
      continue;
    }
    if (/^\d+\.\s+/.test(line)) {
      const items = [];
      while (index < lines.length && /^\d+\.\s+/.test(lines[index])) {
        items.push(`<li>${inline(lines[index].replace(/^\d+\.\s+/, ""))}</li>`);
        index += 1;
      }
      html.push(`<ol>${items.join("")}</ol>`);
      continue;
    }
    const paragraph = [];
    while (index < lines.length && lines[index].trim() && !headingParts(lines[index]) && !/^[-*]\s+/.test(lines[index]) && !/^\d+\.\s+/.test(lines[index]) && !lines[index].startsWith("```")) {
      paragraph.push(lines[index].trim());
      index += 1;
    }
    html.push(`<p>${inline(paragraph.join(" "))}</p>`);
  }
  return html.join("");
}

export function topicLabel(source, fallback) {
  const heading = helpHeadings(source).find((item) => item.level === 1);
  return heading ? heading.text : fallback;
}
