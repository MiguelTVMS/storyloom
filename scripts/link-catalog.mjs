import { writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { LINK_FORMAT } from "../ui/link-catalog.js";
import { linksFrom } from "../ui/links.js";
import { MANIFEST, namespaceFor } from "../ui/locale-catalog.js";

export const LINK_CATALOG = fileURLToPath(new URL("../crates/storyloom-core/src/link-catalog.json", import.meta.url));

// The static links, with each label part written as an app catalog key. The
// core fills them in for each locale.
export function linkKeyCatalog() {
  const mark = (value, path) => {
    if (typeof value === "string") return `\u0000${path}\u0000`;
    if (Array.isArray(value)) return value.map((item, index) => mark(item, `${path}.${index}`));
    return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, mark(item, path ? `${path}.${key}` : key)]));
  };
  const links = linksFrom(mark(namespaceFor(MANIFEST.default, "app"), ""), () => "")
    .filter((item) => item.kind !== "help")
    .map(({ kind, label, link }) => ({
      kind,
      label: label.split(" › ").map(keyOf),
      link,
    }));
  return { format: LINK_FORMAT, links };
}

function keyOf(part) {
  if (!part.startsWith("\u0000") || !part.endsWith("\u0000")) throw new Error(`link label "${part}" is not an app catalog key`);
  return part.slice(1, -1);
}

export function linkCatalogSource() {
  const { format, links } = linkKeyCatalog();
  return `{"format":${JSON.stringify(format)},"links":[${links.map((item) => JSON.stringify(item)).join(",\n")}]}\n`;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) writeFileSync(LINK_CATALOG, linkCatalogSource());
