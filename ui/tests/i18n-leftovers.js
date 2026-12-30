// Finds user-facing text that skips the locale catalogs.

const NAMES = new Set(["GGUF", "MLX", "CPU", "GPU", "Claude Code", "Codex", "Grok Build", "Follow the OS"]);
const DYNAMIC_CLASSES = ["help-link", "rail-stat", "speech-button"];
const DYNAMIC_IDS = /^profile-avatar-name$|^type-.+-label$|^(?:setup|settings)-help-(?:heading|splitter)$/;
const BINDINGS = [["aria-label", "data-i18n-aria"], ["title", "data-i18n-title"], ["placeholder", "data-i18n-placeholder"]];

// Markup text with neither a data-i18n binding nor code that names its element.
export function unboundMarkup(markup, source) {
  const body = markup.replace(/<(head|script|style|svg)\b[\s\S]*?<\/\1>/g, "");
  const found = [];
  for (const match of body.matchAll(/<(\w+)((?:[^>"']|"[^"]*"|'[^']*')*)>([^<]*)/g)) {
    const [, tag, raw, trailing] = match;
    const attributes = Object.fromEntries([...raw.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]));
    const id = attributes.id || "";
    const classes = (attributes.class || "").split(/\s+/);
    if (DYNAMIC_CLASSES.some((name) => classes.includes(name)) || DYNAMIC_IDS.test(id)) continue;
    if (id && source.includes(`"${id}"`)) continue;
    const text = tag === "input" || tag === "img" ? "" : trailing.trim();
    if (/\p{L}/u.test(text) && !NAMES.has(text) && !attributes["data-i18n"]) found.push(`${tag}#${id}: ${text}`);
    for (const [name, binding] of BINDINGS) {
      if (attributes[name] && !attributes[binding] && !/^storyloom:/.test(attributes[name])) found.push(`${tag}#${id}: ${name}=${attributes[name]}`);
    }
  }
  return found;
}

const LITERALS = [
  /\.(?:textContent|innerText|placeholder|title|ariaLabel)\s*=\s*(["'`])\s*\p{L}[^"'`]*\1/gu,
  /setAttribute\(\s*"(?:aria-label|title|placeholder|alt)"\s*,\s*(["'`])\s*\p{L}[^"'`]*\1/gu,
  /\bsetStatus\(\s*(["'`])\s*\p{L}[^"'`]*\1/gu,
  /\bsetText\(\s*[^,]+,\s*(["'`])\s*\p{L}[^"'`]*\1/gu,
  /copy\.\w+\.replace(?:All)?\(\s*["'`]\{/gu,
  /\$\{(?:copy|t\(\))\.\w+\}\s*\$\{/gu,
];

export function literalStrings(sources) {
  const found = [];
  for (const [file, source] of Object.entries(sources)) {
    for (const pattern of LITERALS) {
      for (const [whole] of source.matchAll(pattern)) {
        // An HTTP header is protocol text.
        if (!whole.includes("`Authorization: ")) found.push(`${file}: ${whole}`);
      }
    }
  }
  return found;
}
