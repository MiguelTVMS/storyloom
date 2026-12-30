import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { createErrorLocalizer, errorEntries, localizeError } from "../core-errors.js";
import { format, MANIFEST, namespaceFor } from "../locale-catalog.js";
import { problemText } from "../network.js";
import { refusalText } from "../safety.js";

const repo = join(dirname(fileURLToPath(import.meta.url)), "../..");
const english = errorEntries(namespaceFor(MANIFEST.default, "errors"));
const others = MANIFEST.locales.map(({ id }) => id).filter((id) => id !== MANIFEST.default);

function sources(...folders) {
  const found = [];
  const walk = (folder) => {
    for (const entry of readdirSync(join(repo, folder), { withFileTypes: true })) {
      const path = `${folder}/${entry.name}`;
      if (entry.isDirectory()) walk(path);
      else if (path.endsWith(".rs")) found.push(readFileSync(join(repo, path), "utf8"));
    }
  };
  folders.forEach(walk);
  return found.join("\n");
}

const shape = (text) => text.replace(/\{[^}]*\}/g, "{}");

test("every English error entry is a message the app reports", () => {
  const code = sources("crates/storyloom-core/src", "src-tauri/src");
  const literals = new Set();
  const constants = new Map([...code.matchAll(/const (\w+): &str = "([^"\\]*)";/g)].map(([, name, text]) => [name, text]));
  for (const [, body] of code.matchAll(/"((?:[^"\\\n]|\\[^])*)"/g)) {
    const text = body.replace(/\\\n\s*/g, "").replace(/^\\n\[E\] /, "").replace(/^\{reason\}(?=[^{])/, "");
    // A prefix the core checks for followed by any detail.
    if (text.endsWith(": ")) literals.add(shape(`${text}{}`));
    literals.add(shape(text));
    literals.add(shape(text.replace(/\{([A-Z_]+)\}/g, (whole, name) => constants.get(name) ?? whole)));
  }
  literals.add("the other machine is unavailable");
  assert.ok(code.includes('"the other machine".into()'));
  const missing = english.filter(([, text]) => !literals.has(shape(text))).map(([path, text]) => `${path}: ${text}`);
  assert.deepEqual(missing, []);
  assert.equal(new Set(english.map(([, text]) => shape(text))).size, english.length);
});

test("every error entry is found from its English wording", () => {
  for (const locale of others) {
    const translated = new Map(errorEntries(namespaceFor(locale, "errors")));
    for (const [path, text] of english) {
      const values = {};
      for (const [, name] of text.matchAll(/\{(\w+)\}/g)) values[name] = `v_${name}`;
      assert.equal(localizeError(format(text, values), locale), format(translated.get(path), values, locale), path);
    }
  }
});

test("keeps English, unknown errors, and refusals as they are", () => {
  const known = "io error: disk full";
  assert.equal(localizeError(known), known);
  assert.equal(localizeError(known, "en-US"), known);
  assert.equal(localizeError(known, "xx-YY"), known);
  assert.equal(localizeError(known, { other: true }), known);
  assert.equal(localizeError(undefined), "");
  assert.equal(localizeError(undefined, "pt-BR"), "");
  assert.equal(localizeError("", "pt-BR"), "");
  assert.equal(localizeError("something new", "pt-BR"), "something new");
  assert.equal(localizeError("Studio: something new", "pt-BR"), "Studio: something new");
  assert.equal(localizeError("Error: something new", "pt-BR"), "Error: something new");
  const refusal = "Studio: Image generation refused (minor): prompt is empty";
  assert.equal(localizeError(refusal, "pt-BR"), refusal);
  assert.match(refusalText(refusal, "pt-BR"), /prompt is empty/);
});

test("keeps values literal and translates wrapped errors", () => {
  assert.equal(localizeError("path not found: /a/$1/{path}", "pt-BR"), "Caminho não encontrado: /a/$1/{path}");
  assert.equal(localizeError("  prompt is empty\n", "pt-BR"), "O prompt está vazio");
  assert.equal(localizeError(new Error("prompt is empty"), "pt"), "O prompt está vazio");
  assert.equal(localizeError("http error: prompt is empty", "pt-BR"), "Erro HTTP: O prompt está vazio");
  assert.equal(localizeError("Studio: prompt is empty", "pt-BR"), "Studio: O prompt está vazio");
  assert.equal(localizeError("Studio: ChatGPT is missing", "pt-BR"), "Studio: Falta ChatGPT");
  assert.equal(localizeError("api key is missing", "pt-BR"), "Falta api key");
  assert.equal(localizeError("prompt is empty; generation stopped", "pt-BR"), "O prompt está vazio; Geração interrompida");
  assert.equal(localizeError("raw; generation stopped", "pt-BR"), "raw; Geração interrompida");
  assert.equal(localizeError("a; b", "pt-BR"), "a; b");
  assert.equal(localizeError("a\nb: prompt is empty", "pt-BR"), "a\nb: prompt is empty");
  const deep = "io error: ".repeat(6) + "prompt is empty";
  assert.equal(localizeError(deep, "pt-BR"), `${"Erro de entrada ou saída: ".repeat(4)}io error: io error: prompt is empty`);
  assert.equal(localizeError("prompt is empty", namespaceFor("pt-BR", "app")), "O prompt está vazio");
});

test("shows network problem details in the panel language", () => {
  const problem = { stage: "start", detail: "io error: denied" };
  assert.ok(problemText(problem, namespaceFor("pt-BR", "app")).includes("Erro de entrada ou saída: denied"));
  assert.ok(problemText(problem, namespaceFor("en-US", "app")).includes("io error: denied"));
});

test("does not rewrite the app's own notices", () => {
  for (const { id } of MANIFEST.locales) {
    for (const [, text] of errorEntries(namespaceFor(id, "app"))) {
      const sample = text.replace(/\{\w+\}/g, "X");
      assert.equal(localizeError(sample, "pt-BR"), sample);
    }
  }
});

test("prefers the most specific template", () => {
  const catalogs = {
    en: { a: "{name} failed", b: "image {name} failed", c: "HTTP {code}: {detail}" },
    pt: { a: "{name} falhou", b: "a imagem {name} falhou", c: "HTTP {code}: {detail}" },
  };
  const localize = createErrorLocalizer(catalogs, "en");
  assert.equal(localize("image cat failed", "pt"), "a imagem cat falhou");
  assert.equal(localize("cat failed", "pt"), "cat falhou");
  assert.equal(localize("HTTP 500: cat failed", "pt"), "HTTP 500: cat falhou");
  assert.equal(localize("cat failed", "fr"), "cat failed");
  assert.equal(localize("p: q: r: s: t: HTTP 1: x", "pt"), "p: q: r: s: t: HTTP 1: x");
});
