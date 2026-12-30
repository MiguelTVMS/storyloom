import { escapeHtml } from "./help.js";

const HF = "https://huggingface.co/";
const MAX_DEPTH = 12;

const words = (text) => new Set(text.split(" "));
const REMOVED = words("script style iframe object embed svg math template noscript textarea select option head title frame frameset applet audio video canvas noembed xmp");
const KEPT = words("p div span br hr h1 h2 h3 h4 h5 h6 b strong i em s del strike u sub sup small kbd code pre blockquote ul ol li dl dt dd a img table thead tbody tfoot tr th td caption details summary picture center");
const UNWRAPPED = words("html body section article header footer nav main aside figure figcaption font ins mark abbr cite q dfn var samp tt big time address form button label fieldset legend wbr source input col colgroup link meta base area map track param dialog menu output progress meter datalist optgroup");
const VOID = words("br hr img source wbr input col link meta base area track param embed frame");
const BLOCK = words("p div table ul ol dl details blockquote pre h1 h2 h3 h4 h5 h6 center section article header footer figure hr aside main nav html body form");
const INLINE = words("a b strong i em s del strike u sub sup small kbd code span font ins mark abbr cite q dfn var samp tt big time img br wbr picture source input summary");

const TAG = /<(\/?)([a-zA-Z][a-zA-Z0-9-]*)((?:\s+[^\s"'>\/=]+(?:\s*=\s*(?:"[^"]*"|'[^']*'|[^\s"'=<>`]+))?)*)\s*(\/?)>/y;
const ENTITY = /&(#\d{1,7}|#x[\da-fA-F]{1,6}|[a-zA-Z][a-zA-Z\d]{1,31});/g;
const NAMED = { amp: "&", lt: "<", gt: ">", quot: "\"", apos: "'", nbsp: "\u00a0", colon: ":", tab: "\t", newline: "\n", sol: "/" };

function decodeEntities(text) {
  return String(text).replace(ENTITY, (whole, name) => {
    if (name[0] !== "#") return NAMED[name.toLowerCase()] ?? whole;
    const hex = name[1] === "x" || name[1] === "X";
    const code = parseInt(name.slice(hex ? 2 : 1), hex ? 16 : 10);
    return code > 0 && code <= 0x10ffff && (code < 0xd800 || code > 0xdfff) ? String.fromCodePoint(code) : "";
  });
}

const attr = (value) => escapeHtml(value).replace(/'/g, "&#39;");

function text(value) {
  let out = "";
  let last = 0;
  for (const match of value.matchAll(ENTITY)) {
    out += escapeHtml(value.slice(last, match.index)) + match[0];
    last = match.index + match[0].length;
  }
  return out + escapeHtml(value.slice(last));
}

function anchorName(value) {
  return String(value)
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

function publicHost(host) {
  return host.includes(".")
    && !/^\d+(\.\d+){3}$/.test(host)
    && !host.startsWith("[")
    && !/\.(local|localhost|internal|lan|home|arpa)$/.test(host);
}

export function readmeUrl(raw, repo, image = false) {
  const value = decodeEntities(raw || "").replace(/[\u0000-\u001f\u007f]/g, "").trim();
  if (!value || value.startsWith("#")) return "";
  const owner = String(repo || "").split("/").map(encodeURIComponent).join("/");
  let url;
  try {
    if (value.startsWith("//")) url = new URL(`https:${value}`);
    else if (/^[a-z][a-z\d+.-]*:/i.test(value)) url = new URL(value);
    else if (value.startsWith("/")) url = new URL(value, HF);
    else url = new URL(value, `${HF}${owner}/${image ? "resolve" : "blob"}/main/`);
  } catch {
    return "";
  }
  if (url.username || url.password) return "";
  if (image) {
    if (url.protocol !== "https:" || !publicHost(url.hostname)) return "";
    if (url.hostname === "huggingface.co") url.pathname = url.pathname.replace(/^(\/[^/]+\/[^/]+)\/blob\//, "$1/resolve/");
  } else if (url.protocol !== "https:" && url.protocol !== "http:") {
    return "";
  }
  return url.href;
}

function linkHtml(raw, label, ctx) {
  const value = decodeEntities(raw || "").trim();
  if (value.startsWith("#") && value.length > 1) {
    let name = value.slice(1);
    try { name = decodeURIComponent(name); } catch { /* Keep the raw anchor name. */ }
    return `<a href="#" data-readme-jump="${attr(anchorName(name))}">${label}</a>`;
  }
  const href = readmeUrl(value, ctx.repo);
  return href ? `<a href="${attr(href)}" title="${attr(href)}" rel="noopener noreferrer">${label}</a>` : label;
}

function size(name, value) {
  return /^\d{1,4}(%|px)?$/.test(value || "") ? ` ${name}="${value.replace("px", "")}"` : "";
}

function imageHtml(src, alt, ctx, extra = {}) {
  const href = readmeUrl(src, ctx.repo, true);
  const label = decodeEntities(alt || "");
  if (!href) return escapeHtml(label);
  const one = (url, cls) => `<img src="${attr(url)}" alt="${attr(label)}"${size("width", extra.width)}${size("height", extra.height)}${extra.title ? ` title="${attr(decodeEntities(extra.title))}"` : ""}${cls ? ` class="${cls}"` : ""} loading="lazy" decoding="async" referrerpolicy="no-referrer">`;
  const dark = extra.dark && readmeUrl(extra.dark, ctx.repo, true);
  if (dark && dark !== href) return one(href, "readme-light") + one(dark, "readme-dark");
  return one(href, "");
}

function heading(level, inner, align, ctx) {
  const plain = decodeEntities(inner.replace(/<[^>]*>/g, ""));
  const base = anchorName(plain);
  const seen = ctx.anchors.get(base) || 0;
  ctx.anchors.set(base, seen + 1);
  const name = seen ? `${base}-${seen}` : base;
  return `<h${level} data-readme-anchor="${attr(name)}"${align}>${inner}</h${level}>`;
}

// HTML

function readTag(source, at) {
  TAG.lastIndex = 0;
  const match = TAG.exec(source.slice(at, at + 8000));
  if (!match) return null;
  const name = match[2].toLowerCase();
  if (!KEPT.has(name) && !REMOVED.has(name) && !UNWRAPPED.has(name)) return null;
  return { name, close: match[1] === "/", self: match[4] === "/", raw: match[3], end: at + TAG.lastIndex };
}

function attributes(raw) {
  const found = {};
  const pattern = /([^\s"'=<>\/]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s"'=<>`]+)))?/g;
  for (const match of raw.matchAll(pattern)) {
    const key = match[1].toLowerCase();
    if (!(key in found)) found[key] = match[2] ?? match[3] ?? match[4] ?? "";
  }
  return found;
}

function closingEnd(source, name, from) {
  const pattern = new RegExp(`</${name}\\s*>`, "ig");
  pattern.lastIndex = from;
  const match = pattern.exec(source);
  return match ? pattern.lastIndex : -1;
}

function removedEnd(source, tag) {
  if (VOID.has(tag.name) || (tag.self && (tag.name === "svg" || tag.name === "math" || tag.name === "select"))) return tag.end;
  const end = closingEnd(source, tag.name, tag.end);
  return end < 0 ? source.length : end;
}

function commentEnd(source, at) {
  const end = source.indexOf("-->", at + 4);
  return end < 0 ? source.length : end + 3;
}

function alignAttr(attrs) {
  const align = String(attrs.align || "").toLowerCase();
  return ["left", "center", "right"].includes(align) ? ` data-align="${align}"` : "";
}

function htmlTree(source) {
  const root = { name: "", children: [] };
  const stack = [root];
  let index = 0;
  const add = (node) => stack[stack.length - 1].children.push(node);
  while (index < source.length) {
    const next = source.indexOf("<", index);
    if (next < 0) {
      add(source.slice(index));
      break;
    }
    if (next > index) add(source.slice(index, next));
    index = next;
    if (source.startsWith("<!--", index)) {
      index = commentEnd(source, index);
      continue;
    }
    const declaration = /^<[!?][^>]*>/.exec(source.slice(index, index + 200));
    if (declaration) {
      index += declaration[0].length;
      continue;
    }
    const tag = readTag(source, index);
    if (!tag) {
      add("<");
      index += 1;
      continue;
    }
    index = tag.end;
    if (REMOVED.has(tag.name)) {
      if (!tag.close) index = removedEnd(source, tag);
      continue;
    }
    if (tag.close) {
      const at = stack.findLastIndex((node, depth) => depth > 0 && node.name === tag.name);
      if (at > 0) stack.length = at;
      continue;
    }
    const top = stack[stack.length - 1].name;
    if ((top === "p" && BLOCK.has(tag.name)) || (top === tag.name && (tag.name === "li" || tag.name === "td" || tag.name === "th" || tag.name === "tr"))) stack.pop();
    const node = { name: tag.name, attrs: attributes(tag.raw), children: [] };
    add(node);
    if (!VOID.has(tag.name) && !tag.self && stack.length < 64) stack.push(node);
  }
  return root;
}

function serialize(nodes, ctx) {
  return nodes.map((node) => (typeof node === "string" ? text(node) : element(node, ctx))).join("");
}

function plainOf(nodes) {
  return nodes.map((node) => (typeof node === "string" ? node : plainOf(node.children))).join("");
}

function element(node, ctx) {
  const { name, attrs } = node;
  if (name === "img") return imageHtml(attrs.src, attrs.alt, ctx, attrs);
  if (name === "picture") return pictureHtml(node, ctx);
  if (name === "br" || name === "hr") return `<${name}>`;
  if (name === "pre") return `<pre><code>${escapeHtml(decodeEntities(plainOf(node.children)))}</code></pre>`;
  if (name === "source") return "";
  const inner = serialize(node.children, ctx);
  if (!KEPT.has(name)) return inner;
  return wrap(name, attrs, inner, ctx);
}

function wrap(name, attrs, inner, ctx) {
  const align = alignAttr(attrs);
  if (name === "a") return attrs.href ? linkHtml(attrs.href, inner, ctx) : inner;
  if (/^h[1-6]$/.test(name)) return heading(name[1], inner, align, ctx);
  if (name === "center") return `<div data-align="center">${inner}</div>`;
  if (name === "table") return `<div class="readme-table"><table>${inner}</table></div>`;
  if (name === "td" || name === "th") {
    const span = (key) => (/^\d{1,2}$/.test(attrs[key] || "") ? ` ${key}="${attrs[key]}"` : "");
    return `<${name}${span("colspan")}${span("rowspan")}${align}>${inner}</${name}>`;
  }
  if (name === "details") return `<details${"open" in attrs ? " open" : ""}>${inner}</details>`;
  if (name === "p" || name === "div") return `<${name}${align}>${inner}</${name}>`;
  return `<${name}>${inner}</${name}>`;
}

function sourceUrl(attrs) {
  return String(attrs.srcset || "").trim().split(/\s+/)[0] || "";
}

function pictureHtml(node, ctx) {
  const sources = node.children.filter((child) => child.name === "source");
  const image = node.children.find((child) => child.name === "img");
  const dark = sources.find((child) => /dark/i.test(child.attrs.media || ""));
  const light = sources.find((child) => /light/i.test(child.attrs.media || ""));
  const attrs = image ? image.attrs : {};
  const src = (light && sourceUrl(light.attrs)) || attrs.src || "";
  return imageHtml(src, attrs.alt, ctx, { ...attrs, dark: dark ? sourceUrl(dark.attrs) : "" });
}

const html = (source, ctx) => serialize(htmlTree(source).children, ctx).trim();

// Inline

function placeholder(store, value) {
  store.push(value);
  return `\u0000${store.length - 1}\u0000`;
}

function restore(value, store) {
  return value.replace(/\u0000(\d+)\u0000/g, (_, index) => restore(store[index], store));
}

function bracketEnd(source, at) {
  let depth = 0;
  const limit = Math.min(source.length, at + 4000);
  for (let index = at; index < limit; index += 1) {
    const char = source[index];
    if (char === "\\") index += 1;
    else if (char === "`") {
      const end = codeSpan(source, index);
      if (end) index = end.end - 1;
    } else if (char === "[") depth += 1;
    else if (char === "]") {
      depth -= 1;
      if (!depth) return index;
    }
  }
  return -1;
}

function codeSpan(source, at) {
  const run = /^`+/.exec(source.slice(at, at + 32))[0];
  const pattern = /`+/g;
  pattern.lastIndex = at + run.length;
  for (let match = pattern.exec(source); match; match = pattern.exec(source)) {
    if (match[0].length === run.length) {
      let body = source.slice(at + run.length, match.index).replace(/\n/g, " ");
      if (body.length > 1 && body.startsWith(" ") && body.endsWith(" ") && body.trim()) body = body.slice(1, -1);
      return { body, end: pattern.lastIndex };
    }
  }
  return null;
}

function destination(source, at) {
  if (source[at] !== "(") return null;
  let index = at + 1;
  while (/\s/.test(source[index] || "")) index += 1;
  let href = "";
  if (source[index] === "<") {
    const end = source.indexOf(">", index);
    if (end < 0) return null;
    href = source.slice(index + 1, end);
    index = end + 1;
  } else {
    const start = index;
    let depth = 0;
    while (index < source.length && !/\s/.test(source[index])) {
      const char = source[index];
      if (char === "\\") index += 1;
      else if (char === "(") depth += 1;
      else if (char === ")") {
        if (!depth) break;
        depth -= 1;
      }
      index += 1;
    }
    href = source.slice(start, index);
  }
  const rest = /^\s*(?:"([^"]*)"|'([^']*)'|\(([^)]*)\))?\s*\)/.exec(source.slice(index, index + 600));
  if (!rest) return null;
  return { href: href.replace(/\\(.)/g, "$1"), title: rest[1] ?? rest[2] ?? rest[3] ?? "", end: index + rest[0].length };
}

const refKey = (value) => value.trim().replace(/\s+/g, " ").toLowerCase();

function linkAt(source, at, ctx) {
  const image = source[at] === "!";
  const open = image ? at + 1 : at;
  const close = bracketEnd(source, open);
  if (close < 0) return null;
  const label = source.slice(open + 1, close);
  let target = destination(source, close + 1);
  if (!target) {
    const ref = /^\[([^\]]*)\]/.exec(source.slice(close + 1, close + 1000));
    const key = refKey(ref && ref[1] ? ref[1] : label);
    const found = ctx.refs.get(key);
    if (!found) return null;
    target = { ...found, end: close + 1 + (ref ? ref[0].length : 0) };
  }
  return { image, label, ...target };
}

function emphasis(value) {
  return value
    .replace(/~~(?=\S)([\s\S]*?\S)~~/g, "<del>$1</del>")
    .replace(/\*\*\*(?=\S)([\s\S]*?\S)\*\*\*/g, "<strong><em>$1</em></strong>")
    .replace(/\*\*(?=\S)([\s\S]*?\S)\*\*/g, "<strong>$1</strong>")
    .replace(/(^|[^\p{L}\p{N}_])__(?=\S)([\s\S]*?\S)__(?![\p{L}\p{N}_])/gu, "$1<strong>$2</strong>")
    .replace(/\*([^\s*](?:[^*]{0,2000}?[^\s*])?)\*/g, "<em>$1</em>")
    .replace(/(^|[^\p{L}\p{N}_])_([^\s_](?:[^_]{0,2000}?[^\s_])?)_(?![\p{L}\p{N}_])/gu, "$1<em>$2</em>");
}

function inline(source, ctx, depth = 0) {
  if (depth > MAX_DEPTH) return escapeHtml(source);
  const store = [];
  const open = [];
  let out = "";
  let plain = "";
  let index = 0;
  const flush = () => {
    out += text(plain).replace(/(?: {2,})\n/g, "<br>\n");
    plain = "";
  };
  const emit = (value) => {
    flush();
    out += placeholder(store, value);
  };
  while (index < source.length) {
    const char = source[index];
    if (char === "\\" && source[index + 1] === "\n") {
      emit("<br>\n");
      index += 2;
      continue;
    }
    if (char === "\\" && /[!-/:-@[-`{-~]/.test(source[index + 1] || "")) {
      emit(escapeHtml(source[index + 1]));
      index += 2;
      continue;
    }
    if (char === "`") {
      const span = codeSpan(source, index);
      if (span) {
        emit(`<code>${escapeHtml(span.body)}</code>`);
        index = span.end;
      } else {
        const run = /^`+/.exec(source.slice(index, index + 32))[0];
        plain += run;
        index += run.length;
      }
      continue;
    }
    if (char === "[" || (char === "!" && source[index + 1] === "[")) {
      const link = linkAt(source, index, ctx);
      if (link) {
        if (link.image) emit(imageHtml(link.href, link.label.replace(/[*_`]/g, ""), ctx, { title: link.title }));
        else {
          emit(linkHtml(link.href, inline(link.label, ctx, depth + 1), ctx));
        }
        index = link.end;
        continue;
      }
    }
    if (char === "<") {
      if (source.startsWith("<!--", index)) {
        index = commentEnd(source, index);
        continue;
      }
      const auto = /^<(https?:\/\/[^\s<>]+)>/i.exec(source.slice(index, index + 2000));
      if (auto) {
        emit(linkHtml(auto[1], escapeHtml(auto[1]), ctx));
        index += auto[0].length;
        continue;
      }
      const tag = readTag(source, index);
      if (tag) {
        index = tag.end;
        if (REMOVED.has(tag.name)) {
          if (!tag.close) index = removedEnd(source, tag);
          continue;
        }
        if (tag.name === "img" && !tag.close) {
          const attrs = attributes(tag.raw);
          emit(imageHtml(attrs.src, attrs.alt, ctx, attrs));
          continue;
        }
        if (tag.name === "br" && !tag.close) {
          emit("<br>");
          continue;
        }
        if (!INLINE.has(tag.name) || !KEPT.has(tag.name) || VOID.has(tag.name)) continue;
        if (tag.close) {
          const at = open.findLastIndex((item) => item.name === tag.name);
          if (at >= 0) {
            flush();
            while (open.length > at) {
              const item = open.pop();
              const inner = emphasis(out.slice(item.at));
              out = out.slice(0, item.at) + placeholder(store, wrap(item.name, item.attrs, restore(inner, store), ctx));
            }
          }
          continue;
        }
        if (!tag.self) {
          flush();
          open.push({ name: tag.name, attrs: attributes(tag.raw), at: out.length });
        }
        continue;
      }
    }
    if ((char === "h" || char === "H") && source.startsWith("ttp", index + 1) && !/[\p{L}\p{N}/]/u.test(source[index - 1] || "")) {
      const bare = /^https?:\/\/[^\s<>"'\u0000`[\]]+/i.exec(source.slice(index, index + 2000));
      if (bare) {
        let url = bare[0].replace(/[.,;:!?*_~]+$/, "");
        if (url.endsWith(")") && !url.includes("(")) url = url.slice(0, -1);
        emit(linkHtml(url, escapeHtml(url), ctx));
        index += url.length;
        continue;
      }
    }
    plain += char;
    index += 1;
  }
  flush();
  while (open.length) {
    const item = open.pop();
    out = out.slice(0, item.at) + placeholder(store, wrap(item.name, item.attrs, restore(emphasis(out.slice(item.at)), store), ctx));
  }
  return restore(emphasis(out), store);
}

// Blocks

const FENCE = /^ {0,3}(`{3,}|~{3,})(.*)$/;
const HEADING = /^ {0,3}(#{1,6})(?:[ \t]+(.*?))?(?:[ \t]+#+)?[ \t]*$/;
const RULE = /^ {0,3}(?:(?:\*[ \t]*){3,}|(?:-[ \t]*){3,}|(?:_[ \t]*){3,})$/;
const ITEM = /^( *)([-*+]|\d{1,9}[.)])(?:[ \t]+(.*)|[ \t]*)$/;
const QUOTE = /^ {0,3}> ?/;
const REF = /^ {0,3}\[([^\^\]][^\]]*)\]:\s*<?([^\s>]+)>?(?:\s+["'(](.*)["')])?\s*$/;

const indentOf = (line) => line.length - line.trimStart().length;
const blank = (line) => !line.trim();

function fenceAt(line) {
  const match = FENCE.exec(line);
  if (!match || (match[1][0] === "`" && match[2].includes("`"))) return null;
  return match[1];
}

function cells(line) {
  let body = line.trim();
  if (body.startsWith("|")) body = body.slice(1);
  if (body.endsWith("|") && !body.endsWith("\\|")) body = body.slice(0, -1);
  const out = [];
  let cell = "";
  for (let index = 0; index < body.length; index += 1) {
    if (body[index] === "\\" && body[index + 1] === "|") {
      cell += "|";
      index += 1;
    } else if (body[index] === "|") {
      out.push(cell.trim());
      cell = "";
    } else cell += body[index];
  }
  out.push(cell.trim());
  return out;
}

function tableAt(lines, index) {
  const head = lines[index];
  const rule = lines[index + 1];
  if (!rule || !head.includes("|") || !/^[\s|:-]+$/.test(rule) || !rule.includes("-")) return null;
  const align = cells(rule);
  if (align.length !== cells(head).length || !align.every((cell) => /^:?-+:?$/.test(cell))) return null;
  return align.map((cell) => {
    if (cell.startsWith(":") && cell.endsWith(":")) return ' data-align="center"';
    if (cell.endsWith(":")) return ' data-align="right"';
    return cell.startsWith(":") ? ' data-align="left"' : "";
  });
}

function htmlStart(line) {
  const body = line.trimStart();
  if (indentOf(line) > 3 || body[0] !== "<") return null;
  if (body.startsWith("<!--")) return { name: "!--" };
  const name = /^<\/?([a-zA-Z][a-zA-Z0-9-]*)(?:[\s/>]|$)/.exec(body)?.[1].toLowerCase();
  if (!name) return null;
  if (BLOCK.has(name) || REMOVED.has(name) || name === "picture") return { name, close: body[1] === "/" };
  if (KEPT.has(name) || UNWRAPPED.has(name)) {
    const tag = readTag(body, 0);
    const rest = tag ? body.slice(tag.end).trim() : "";
    // An HTML-only line, such as a row of linked images, is kept as HTML.
    if (!tag || !rest || rest.startsWith("<")) return { name: "", inline: true };
  }
  return null;
}

function startsBlock(lines, index) {
  const line = lines[index];
  if (fenceAt(line) || HEADING.test(line) || RULE.test(line) || QUOTE.test(line) || tableAt(lines, index)) return true;
  const item = ITEM.exec(line);
  if (item && indentOf(line) < 4 && item[3] && (!/\d/.test(item[2]) || /^1[.)]$/.test(item[2]))) return true;
  const start = htmlStart(line);
  return Boolean(start && !start.inline);
}

function htmlBlock(lines, index, ctx, depth) {
  const start = htmlStart(lines[index]);
  const first = lines[index].trimStart();
  if (start.name === "!--" || (REMOVED.has(start.name) && !start.close && !VOID.has(start.name))) {
    const end = start.name === "!--" ? /-->/ : new RegExp(`</${start.name}\\s*>`, "i");
    let at = index;
    while (at < lines.length && !end.test(at === index && start.name === "!--" ? first.slice(4) : lines[at])) at += 1;
    const chunk = lines.slice(index, at + 1).join("\n");
    return { html: html(chunk, ctx), next: at + 1 };
  }
  const tag = start.name && !start.close ? htmlOpener(lines, index) : null;
  if (tag && !VOID.has(tag.name) && !tag.self && (BLOCK.has(tag.name) || tag.name === "picture")) {
    const span = elementSpan(lines, index, tag.name);
    if (span) {
      const chunk = lines.slice(index, span + 1).join("\n");
      const split = /\n[ \t]*\n/.test(chunk);
      if (split && (tag.name === "details" || tag.name === "div" || tag.name === "center" || tag.name === "section" || tag.name === "blockquote")) {
        const lead = chunk.trimStart();
        const opener = readTag(lead, 0);
        const tail = chunk.search(new RegExp(`</${tag.name}\\s*>\\s*$`, "i"));
        const body = blocks(lead.slice(opener.end, tail).split("\n"), ctx, depth + 1);
        return { html: KEPT.has(tag.name) ? wrap(tag.name, attributes(opener.raw), body, ctx) : body, next: span + 1 };
      }
      if (!split || tag.name === "table" || tag.name === "pre" || tag.name === "picture") return { html: html(chunk, ctx), next: span + 1 };
    }
  }
  let at = index + 1;
  while (at < lines.length && !blank(lines[at])) at += 1;
  const chunk = lines.slice(index, at).join("\n");
  if (start.inline) return { html: `<p>${html(chunk, ctx)}</p>`, next: at };
  return { html: html(chunk, ctx), next: at };
}

function htmlOpener(lines, index) {
  return readTag(lines.slice(index, index + 20).join("\n").trimStart(), 0);
}

function elementSpan(lines, index, name) {
  const pattern = new RegExp(`<(/?)${name}(?=[\\s/>])(?:[^>"']|"[^"]*"|'[^']*')*>`, "gi");
  const window = lines.slice(index, index + 2000).join("\n");
  let depth = 0;
  for (const match of window.matchAll(pattern)) {
    depth += match[1] ? -1 : 1;
    if (!depth) {
      const end = match.index + match[0].length;
      const rest = window.slice(end).split("\n", 1)[0];
      if (rest.trim()) return 0;
      return index + window.slice(0, end).split("\n").length - 1;
    }
  }
  return 0;
}

function listBlock(lines, index, ctx, depth) {
  const first = ITEM.exec(lines[index]);
  const base = first[1].length;
  const ordered = /\d/.test(first[2]);
  const marker = first[2].slice(-1);
  const items = [];
  let loose = false;
  let at = index;
  while (at < lines.length) {
    const match = ITEM.exec(lines[at]);
    if (!match || RULE.test(lines[at]) || match[1].length > base + 1 || match[1].length < base || match[2].slice(-1) !== marker) break;
    const content = match[3] || "";
    const gap = lines[at].length - content.length;
    const offset = Math.max(match[1].length + match[2].length + 1, content ? gap : 0);
    const body = [content];
    at += 1;
    while (at < lines.length) {
      const line = lines[at];
      if (blank(line)) {
        let next = at + 1;
        while (next < lines.length && blank(lines[next])) next += 1;
        if (next >= lines.length || indentOf(lines[next]) <= base + 1) break;
        if (!ITEM.test(lines[next])) loose = true;
        body.push("");
        at = next;
        continue;
      }
      const indent = indentOf(line);
      if (indent >= Math.min(offset, base + 2) && indent > base + 1) {
        body.push(line.slice(Math.min(indent, offset)));
        at += 1;
        continue;
      }
      if (!ITEM.test(line) && body[body.length - 1] !== "" && !startsBlock(lines, at)) {
        body.push(line.trim());
        at += 1;
        continue;
      }
      break;
    }
    items.push(body);
    let next = at;
    while (next < lines.length && blank(lines[next])) next += 1;
    const follow = next < lines.length ? ITEM.exec(lines[next]) : null;
    if (follow && next > at && follow[1].length >= base && follow[1].length <= base + 1 && follow[2].slice(-1) === marker) {
      loose = true;
      at = next;
    }
  }
  const rendered = items.map((body) => {
    let inner = blocks(body, ctx, depth + 1);
    if (!loose) inner = inner.replace(/^<p>((?:(?!<\/?p[ >])[\s\S])*)<\/p>/, "$1");
    return `<li>${inner}</li>`;
  }).join("");
  const number = ordered ? parseInt(first[2], 10) : 1;
  const name = ordered ? "ol" : "ul";
  return { html: `<${name}${number !== 1 ? ` start="${number}"` : ""}>${rendered}</${name}>`, next: at };
}

function quoteBlock(lines, index, ctx, depth) {
  const body = [];
  let at = index;
  while (at < lines.length && !blank(lines[at]) && (QUOTE.test(lines[at]) || !startsBlock(lines, at))) {
    body.push(lines[at].replace(QUOTE, ""));
    at += 1;
  }
  const alert = /^\[!(note|tip|important|warning|caution)\]\s*$/i.exec(body[0]);
  if (alert) {
    const kind = alert[1].toLowerCase();
    const title = kind[0].toUpperCase() + kind.slice(1);
    return { html: `<blockquote data-alert="${kind}"><p><strong>${escapeHtml(ctx.alerts?.[kind] || title)}</strong></p>${blocks(body.slice(1), ctx, depth + 1)}</blockquote>`, next: at };
  }
  return { html: `<blockquote>${blocks(body, ctx, depth + 1)}</blockquote>`, next: at };
}

function tableBlock(lines, index, align, ctx) {
  const row = (line, name) => {
    const values = cells(line);
    return `<tr>${align.map((cell, column) => `<${name}${cell}>${inline(values[column] || "", ctx)}</${name}>`).join("")}</tr>`;
  };
  const head = row(lines[index], "th");
  const rows = [];
  let at = index + 2;
  while (at < lines.length && !blank(lines[at]) && lines[at].includes("|") && !fenceAt(lines[at])) {
    rows.push(row(lines[at], "td"));
    at += 1;
  }
  return { html: `<div class="readme-table"><table><thead>${head}</thead><tbody>${rows.join("")}</tbody></table></div>`, next: at };
}

function fenceBlock(lines, index, fence) {
  const indent = indentOf(lines[index]);
  const close = new RegExp(`^ {0,3}${fence[0]}{${fence.length},}\\s*$`);
  const body = [];
  let at = index + 1;
  while (at < lines.length && !close.test(lines[at])) {
    body.push(lines[at].slice(Math.min(indent, indentOf(lines[at]))));
    at += 1;
  }
  return { html: `<pre><code>${escapeHtml(body.join("\n"))}</code></pre>`, next: at + 1 };
}

function blocks(lines, ctx, depth = 0) {
  if (depth > MAX_DEPTH) return `<p>${escapeHtml(lines.join("\n"))}</p>`;
  const out = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index];
    if (blank(line)) {
      index += 1;
      continue;
    }
    let block = null;
    const fence = fenceAt(line);
    const title = HEADING.exec(line);
    const align = fence || title ? null : tableAt(lines, index);
    if (fence) block = fenceBlock(lines, index, fence);
    else if (title) block = { html: heading(title[1].length, inline(title[2] || "", ctx), "", ctx), next: index + 1 };
    else if (RULE.test(line)) block = { html: "<hr>", next: index + 1 };
    else if (QUOTE.test(line)) block = quoteBlock(lines, index, ctx, depth);
    else if (ITEM.test(line) && indentOf(line) < 4) block = listBlock(lines, index, ctx, depth);
    else if (align) block = tableBlock(lines, index, align, ctx);
    else if (htmlStart(line)) block = htmlBlock(lines, index, ctx, depth);
    else if (indentOf(line) >= 4) {
      const body = [];
      let at = index;
      while (at < lines.length && (indentOf(lines[at]) >= 4 || blank(lines[at]))) body.push(lines[at++].slice(4));
      block = { html: `<pre><code>${escapeHtml(body.join("\n").trimEnd())}</code></pre>`, next: at };
    }
    if (block) {
      if (block.html && block.html !== "<p></p>") out.push(block.html);
      index = block.next;
      continue;
    }
    const paragraph = [line.trim()];
    let at = index + 1;
    let level = 0;
    while (at < lines.length && !blank(lines[at])) {
      const next = lines[at];
      if (/^ {0,3}=+\s*$/.test(next)) level = 1;
      else if (/^ {0,3}-+\s*$/.test(next)) level = 2;
      if (level) {
        at += 1;
        break;
      }
      if (startsBlock(lines, at)) break;
      paragraph.push(next.trimStart());
      at += 1;
    }
    if (paragraph.length > 1) paragraph[0] = line.trimStart();
    const inner = inline(paragraph.join("\n").trimEnd(), ctx);
    out.push(level ? heading(level, inner, "", ctx) : `<p>${inner}</p>`);
    index = at;
  }
  return out.join("\n");
}

function withoutFrontMatter(source) {
  const match = /^\uFEFF?---[ \t]*\n([\s\S]*?)\n(?:---|\.\.\.)[ \t]*(?:\n|$)/.exec(source);
  if (!match || !/^[\w-]+:/m.test(match[1])) return source.replace(/^\uFEFF/, "");
  return source.slice(match[0].length);
}

function takeRefs(lines, refs) {
  let fence = null;
  return lines.map((line) => {
    if (fence) {
      if (new RegExp(`^ {0,3}${fence[0]}{${fence.length},}\\s*$`).test(line)) fence = null;
      return line;
    }
    fence = fenceAt(line);
    const ref = fence ? null : REF.exec(line);
    if (!ref) return line;
    if (!refs.has(refKey(ref[1]))) refs.set(refKey(ref[1]), { href: ref[2], title: ref[3] || "" });
    return "";
  });
}

export function renderReadme(source, repo, alerts = null) {
  const normal = String(source || "").replace(/\r\n?/g, "\n").replace(/\u0000/g, "").replace(/^[ \t]+/gm, (lead) => lead.replace(/\t/g, "    "));
  const ctx = { repo, alerts, refs: new Map(), anchors: new Map() };
  const lines = takeRefs(withoutFrontMatter(normal).split("\n"), ctx.refs);
  return blocks(lines, ctx);
}

export function createReadmeView(container, { openLink }) {
  const follow = (event) => {
    const anchor = event.target?.closest?.("a[href]");
    if (!anchor) return;
    event.preventDefault();
    const jump = anchor.getAttribute("data-readme-jump");
    if (jump === null) {
      openLink(anchor.getAttribute("href"));
      return;
    }
    const target = [...container.querySelectorAll("[data-readme-anchor]")].find((node) => node.getAttribute("data-readme-anchor") === jump);
    if (!target) return;
    for (let node = target.parentElement; node && node !== container; node = node.parentElement) {
      if (node.tagName === "DETAILS") node.open = true;
    }
    target.scrollIntoView({ block: "start", behavior: "smooth" });
  };
  container.addEventListener("click", follow);
  container.addEventListener("auxclick", follow);
  container.addEventListener("error", (event) => {
    const image = event.target;
    if (image?.tagName !== "IMG") return;
    image.classList.add("readme-broken");
  }, true);

  return {
    show(detail, copy) {
      const html = detail.readme_failed ? "" : renderReadme(detail.readme, detail.repo, copy.readmeAlerts);
      const message = detail.readme_failed ? copy.searchReadmeFailed : copy.searchReadmeEmpty;
      container.innerHTML = html.trim() ? html : `<p class="note">${escapeHtml(message)}</p>`;
    },
  };
}
