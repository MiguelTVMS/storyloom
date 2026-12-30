import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { describe, test } from "node:test";
import { fileURLToPath } from "node:url";

import { HELP_LANGUAGES, HELP_TOPICS } from "../help.js";
import { CATALOG, fill, format, markupText, translateMarkup, localeFor, MANIFEST, namespaceFor, localeKeysMatch, resolveLanguage, stringsFor, STRINGS } from "../i18n.js";
import { createCatalog, developmentLog } from "../locale-catalog.js";
import { duplicateKeys, parityProblems, PLURAL_FORMS } from "./i18n-parity.js";
import { TRAIT_CHOICES } from "../profile-traits.js";
import { withHelperDebug } from "../helper-debug.js";
import { hardwareReason } from "../model-view.js";
import { formatAdvancedJson, parseAdvancedSettings } from "../settings-form.js";
import { isProgressNotice } from "../modal.js";
import { downloadStatusText } from "../download-resume.js";
import { railStatSummary } from "../rail-stats.js";
import { literalStrings, unboundMarkup } from "./i18n-leftovers.js";
import { uiSources, appReferences, explanationEntries, namespaceReferences, referenceReport, references } from "./i18n-references.js";

const here = dirname(fileURLToPath(import.meta.url));
const fixture = JSON.parse(readFileSync(join(here, "fixtures", "i18n.json"), "utf8"));
const locales = join(here, "..", "locales");

const validation = JSON.parse(readFileSync(join(here, "fixtures", "i18n-validate.json"), "utf8"));

function problemsFor(changes) {
  const root = mkdtempSync(join(tmpdir(), "storyloom-locales-"));
  try {
    for (const [name, content] of Object.entries({ ...validation.base, ...changes })) {
      if (content === null) continue;
      mkdirSync(dirname(join(root, name)), { recursive: true });
      writeFileSync(join(root, name), typeof content === "string" ? content : JSON.stringify(content));
    }
    return parityProblems(root).sort();
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

describe("locale catalogs", () => {
  test("default to English and list the shipped languages", () => {
    assert.equal(MANIFEST.default, "en-US");
    assert.equal(CATALOG.default, "en-US");
    assert.deepEqual(CATALOG.locales, HELP_LANGUAGES);
    assert.deepEqual(MANIFEST.help, HELP_TOPICS.map((topic) => topic.id));
    assert.equal(localeFor("system", "ja-JP"), "en-US");
    assert.equal(localeFor(undefined, undefined), "en-US");
    assert.deepEqual(namespaceFor("pt-BR", "unregistered"), {});
  });

  test("load every registered namespace from its JSON catalog", () => {
    for (const { id } of MANIFEST.locales) {
      for (const name of MANIFEST.namespaces.filter((item) => item !== "core")) {
        const stored = JSON.parse(readFileSync(join(locales, id, `${name}.json`), "utf8"));
        assert.deepEqual(namespaceFor(id, name), stored);
      }
    }
  });

  test("serves the app namespace through the current string API", () => {
    assert.equal(stringsFor("en-US"), namespaceFor("en-US", "app"));
    assert.equal(stringsFor("system", "ja-JP"), STRINGS["en-US"]);
    assert.equal(localeKeysMatch(), true);
    assert.equal(createCatalog(MANIFEST, fixture.catalogs).keysMatch("core"), false);
    assert.equal(resolveLanguage("system", "pt-PT"), "pt-BR");
    assert.equal(stringsFor("pt-BR"), STRINGS["pt-BR"]);
  });

  test("match the shared language and formatting cases", () => {
    const catalog = createCatalog(MANIFEST, fixture.catalogs);
    for (const { input, locale } of fixture.parse) assert.equal(CATALOG.parse(input), locale, input);
    for (const { stored, os, locale } of fixture.resolve) assert.equal(CATALOG.resolve(stored, os), locale, `${stored}/${os}`);
    for (const { locale, key, text } of fixture.texts) assert.equal(catalog.text(locale, key), text, `${locale} ${key}`);
    for (const { locale, key, values, text } of fixture.formats) assert.equal(catalog.format(locale, key, values), text, `${locale} ${key} ${JSON.stringify(values)}`);
  });

  test("merge a namespace over English and reuse it", () => {
    const catalog = createCatalog(MANIFEST, fixture.catalogs);
    const core = catalog.namespace("pt", "core");
    assert.equal(core, catalog.namespace("pt-BR", "core"));
    assert.equal(core.alerts.tip, "Tip");
    assert.equal(core.alerts.note, "Nota");
    assert.deepEqual(core.list[1], { what: "Second {name}" });
    assert.equal(core.extra, undefined);
    assert.notEqual(catalog.namespace("en-US", "core"), fixture.catalogs["en-US"].core);
    const alternate = createCatalog({ default: "en-US", locales: [{ id: "en-US" }, { id: "es-ES" }] });
    assert.equal(alternate.resolve("system", "es-MX"), "es-ES");
    assert.equal(alternate.parse("es"), null);
    assert.deepEqual(alternate.namespace("es-ES", "app"), {});
  });

  test("logs unknown lookups in the browser preview", () => {
    const missing = [];
    const catalog = createCatalog(MANIFEST, fixture.catalogs, { onMissing: (key) => missing.push(key) });
    catalog.text("en-US", "core.deleteChat");
    catalog.text("pt-BR", "core.absent");
    catalog.namespace("en-US", "other");
    assert.deepEqual(missing, ["core.absent", "other"]);
    const logged = [];
    const host = { document: {}, console: { warn: (line) => logged.push(line) } };
    const log = developmentLog(host);
    log("app.absent");
    log("app.absent");
    assert.deepEqual(logged, ["Unknown translation entry: app.absent"]);
    assert.equal(developmentLog({ ...host, __TAURI__: {} }), undefined);
    assert.equal(developmentLog({}), undefined);
  });

  test("format plain and plural messages", () => {
    const plural = { $plural: "count", one: "{count} model", other: "{count} models" };
    assert.equal(format(plural, { count: 1 }), "1 model");
    const catalog = createCatalog(MANIFEST, fixture.catalogs);
    assert.equal(catalog.format("pt-BR", "core.downloadStarted", { name: "$&{name}" }), "Download iniciado: $&{name}");
    assert.equal(catalog.format("en-US", "core.models", { count: 0, place: "Labs" }), "0 models in Labs");
    assert.equal(catalog.format("pt-BR", "core.models", { count: 0, place: "Labs" }), "0 modelo em Labs");
    assert.equal(catalog.text("ja-JP", "core.deleteChat"), "Delete chat");
    assert.equal(CATALOG.resolve("system", "ja-JP"), "en-US");
    assert.equal(format(plural, { count: 0 }, "pt-BR"), "0 model");
    assert.equal(format(plural, { count: 1234.5 }, "pt-BR"), "1.234,5 models");
    assert.equal(format(plural, { count: Infinity }), "Infinity models");
    assert.equal(format("Hi {name}"), "Hi {name}");
    assert.equal(format("Hi {name}", null), "Hi {name}");
    assert.equal(format("Hi {name}", { name: null }), "Hi {name}");
  });
});

describe("catalog parity", () => {
  test("ships matching catalogs and Help in every locale", () => {
    assert.deepEqual(parityProblems(join(here, "..")), []);
    for (const [locale, forms] of Object.entries(PLURAL_FORMS)) {
      const categories = new Intl.PluralRules(locale).resolvedOptions().pluralCategories;
      assert.deepEqual([...forms.allowed].sort(), [...categories].sort(), locale);
    }
  });

  test("finds repeated keys in the same object", () => {
    assert.deepEqual(duplicateKeys('{"a":{"b":"c"},"d":[{"b":1}],"a\\u0062":2}'), []);
    assert.deepEqual(duplicateKeys('{"group":{"send":1,"send":2}}'), ["group.send"]);
  });

  for (const { name, files, problems } of validation.cases) {
    test(`matches the build validation for ${name}`, () => {
      assert.deepEqual(problemsFor(files), [...problems].sort());
    });
  }
});

describe("catalog references", () => {
  test("every app string the UI reads is in the catalog", (context) => {
    const { refs, missing, unused } = appReferences(join(here, ".."), STRINGS[MANIFEST.default]);
    const bound = renderedPage().match(/\sdata-i18n/g) || [];
    assert.ok(refs.length + bound.length > 1000);
    assert.deepEqual(missing, []);
    if (unused.length) context.diagnostic(`Unused app entries: ${unused.join(", ")}`);
  });

  test("every other UI namespace string the UI reads is in its catalog", (context) => {
    for (const namespace of ["conversation", "safety-notice"]) {
      const { refs, missing, unused } = namespaceReferences(join(here, ".."), namespace);
      assert.ok(refs.length > 0, namespace);
      assert.deepEqual(missing, [], namespace);
      if (unused.length) context.diagnostic(`Unused ${namespace} entries: ${unused.join(", ")}`);
    }
    for (const locale of CATALOG.locales) {
      assert.deepEqual(explanationEntries(namespaceFor(locale, "explanations")), { missing: [], unused: [] }, locale);
    }
  });

  test("keeps profile trait presets outside the catalogs", () => {
    const stored = JSON.parse(readFileSync(join(here, "..", "data", "profile-traits.json"), "utf8"));
    assert.deepEqual(TRAIT_CHOICES, stored);
    assert.deepEqual(Object.keys(stored), CATALOG.locales);
  });

  test("reports unknown and unused entries", () => {
    const catalog = { send: "Send", group: { one: "One" }, spare: "Spare", list: ["A"] };
    const source = 'const c = copy();\nt().send; c.gone; copy.group.one; hooks.copy().group.two; copy().list.map; stringsFor("en-US").send;';
    const refs = references("app.js", source);
    assert.deepEqual(refs.map((ref) => ref.use).sort(), ["c.gone", "copy().list.map", "copy.group.one", "copy().group.two", 'stringsFor("en-US").send', "t().send"].sort());
    const markup = '<a data-i18n="app.list.0"><b data-i18n-aria="absent"><i data-i18n="core.done">';
    assert.deepEqual(referenceReport(catalog, refs, markup, { core: { done: "Done" } }), {
      missing: ["app.js: copy().group.two", "app.js: c.gone", "index.html: absent"],
      unused: ["spare"],
    });
  });
});

describe("remaining visible text", () => {
  const english = STRINGS["en-US"];
  const portuguese = STRINGS["pt-BR"];

  test("translates the static markup labels", () => {
    const html = renderedPage();
    const tags = [...html.matchAll(/<[^>]*\sdata-i18n[^>]*>/g)].map(([tag]) => {
      const attributes = Object.fromEntries([...tag.matchAll(/([\w-]+)="([^"]*)"/g)].map(([, name, value]) => [name, value]));
      return {
        attributes,
        getAttribute(name) { return attributes[name]; },
        setAttribute(name, value) { attributes[name] = value; },
      };
    });
    const document = { querySelectorAll: (selector) => tags.filter((node) => Object.hasOwn(node.attributes, selector.slice(1, -1))) };
    translateMarkup(document, "pt-BR");
    const byId = (id) => tags.find((node) => node.attributes.id === id);
    assert.ok(tags.length > 300);
    assert.equal(byId("title").textContent, portuguese.title);
    assert.equal(byId("profile-age-label").textContent, portuguese.age);
    assert.equal(byId("chat-message").placeholder, portuguese.message);
    assert.equal(byId("chat-message").attributes["aria-label"], portuguese.message);
    assert.equal(byId("model-filters").attributes["aria-label"], portuguese.modelCapabilities);
    assert.equal(byId("profile-avatar-preview").title, portuguese.openImage);
    assert.equal(tags.find((node) => node.attributes.class === "nav").attributes["aria-label"], "Principal");
    assert.equal(tags.find((node) => node.attributes["data-i18n"] === "deviceAuto").textContent, "Automático");
    assert.equal(tags.find((node) => node.attributes["data-i18n"] === "searchBothFormats").textContent, "GGUF e MLX");
    const splits = [...html.matchAll(/data-split="(\w+)"/g)].map(([, split]) => split);
    assert.equal(splits.length, 11);
    for (const node of tags.filter((tag) => tag.attributes["data-split"])) {
      const split = node.attributes["data-split"];
      assert.match(html, new RegExp(`data-split="${split}"[^>]*data-i18n-aria="resize\\w+"`));
    }
    for (const [, label, key] of html.matchAll(/aria-label="([^"]*)"[^>]*data-i18n-aria="(\w+)"/g)) {
      assert.equal(label, english[key], key);
    }
    assert.equal(markupText("app.title", "pt-BR"), portuguese.title);
    assert.equal(markupText("conversation.steps.0", "pt-BR"), namespaceFor("pt-BR", "conversation").steps[0]);
    assert.equal(markupText("explanations.column.resize", "pt-BR"), namespaceFor("pt-BR", "explanations").column.resize);
    assert.equal(markupText("conversation.steps.nope", "pt-BR"), undefined);
    assert.equal(markupText("nothing.here", "pt-BR"), undefined);
    assert.equal(markupText("missing", "pt-BR"), undefined);
    const stray = { getAttribute: () => "missing", textContent: "Kept" };
    translateMarkup({ querySelectorAll: () => [stray] }, "pt-BR");
    assert.equal(stray.textContent, "Kept");
    translateMarkup(document, "en-US");
    assert.equal(byId("title").textContent, english.title);
    const app = readFileSync(join(here, "..", "app.js"), "utf8");
    assert.match(app, /translateMarkup\(document, locale\(\)\);/);
    assert.match(app, /formatAdvancedJson\(\$\("advanced-json"\)\.value, t\(\)\)/);
    assert.match(app, /parseAdvancedSettings\(\$\("advanced-json"\)\.value, t\(\)\)/);
    assert.match(readFileSync(join(here, "..", "settings-draft.js"), "utf8"), /withHelperDebug\(area\.value, get\("helper-debug-switch"\)\.checked, copy\(\)\)/);
  });

  test("shows advanced JSON errors in the chosen language", () => {
    const error = (json, copy) => {
      try {
        parseAdvancedSettings(json, copy);
      } catch (err) {
        return err.message;
      }
      return assert.fail(json);
    };
    assert.ok(error("{", portuguese).startsWith("O JSON das configurações avançadas é inválido: "));
    assert.equal(error("[]", portuguese), "O JSON das configurações avançadas precisa ser um objeto.");
    assert.equal(error('{"max_tokens":"many"}'), 'Advanced settings value "max_tokens" must be an integer, not string.');
    assert.equal(error('{"max_tokens":"many"}', portuguese), 'O valor "max_tokens" das configurações avançadas precisa ser um número inteiro, não um texto.');
    const cases = [
      ['{"device":1}', "a string, not number."],
      ['{"temperature":[]}', "a number, not array."],
      ['{"adapt":null}', "a boolean, not null."],
      ['{"last_chat_id":true}', "a string or null, not boolean."],
      ['{"window_x":{}}', "an integer or null, not object."],
      ['{"image_prompts":[]}', "an object, not array."],
    ];
    for (const [json, ending] of cases) {
      assert.ok(error(json).endsWith(ending), error(json));
      assert.doesNotMatch(error(json, portuguese), /undefined/);
    }
    assert.throws(() => formatAdvancedJson("[]", portuguese), /objeto/);
    assert.throws(() => withHelperDebug("[]", true, portuguese), /objeto/);
  });

  test("translates hardware recommendation reasons by code", () => {
    for (const code of Object.keys(english.hardwareReasons)) {
      const recommendation = { reason: english.hardwareReasons[code], reason_code: code };
      assert.equal(hardwareReason(recommendation, portuguese), portuguese.hardwareReasons[code]);
      assert.notEqual(portuguese.hardwareReasons[code], english.hardwareReasons[code]);
    }
    assert.equal(hardwareReason({ reason: "Preview layout" }, portuguese), "Preview layout");
    assert.equal(hardwareReason({ reason: "Other", reason_code: "toString" }, portuguese), "Other");
  });

  test("fills count messages with the plural rules of their catalog", () => {
    assert.equal(fill(english.networkModelCount, { count: 1 }), "1 model");
    assert.equal(fill(english.networkModelCount, { count: 1200 }), "1,200 models");
    assert.equal(fill(portuguese.networkModelCount, { count: 0 }), "0 modelo");
    assert.equal(fill(portuguese.imagesGenerated, { count: 3 }), "3 imagens geradas");
    assert.equal(fill(portuguese.likeCount, { count: 1 }), "1 curtida");
    assert.equal(fill(english.downloadCount, { count: 1500 }), "1,500 downloads");
    assert.equal(fill(namespaceFor("pt-BR", "conversation").tokens, { count: 4096 }), "4.096 tokens");
    assert.equal(railStatSummary({ label: "CPU", value: "5%", detail: "Ok." }, english), "CPU: 5%. Ok.");
    const job = { bytes: 1024, total: 2048 };
    const status = downloadStatusText("Paused", job, english);
    assert.ok(status.startsWith("Paused. Downloaded "));
    assert.equal(downloadStatusText("Paused", job, english, "Note."), `${status}. Note.`);
  });

  test("static markup needs no arguments and progress notices keep their ellipsis", () => {
    const html = renderedPage();
    const bound = [...html.matchAll(/\s(data-i18n[\w-]*)="([^"]*)"/g)];
    for (const [, attribute, key] of bound) {
      assert.ok(["data-i18n", "data-i18n-aria", "data-i18n-placeholder", "data-i18n-title"].includes(attribute), attribute);
      for (const id of CATALOG.locales) assert.doesNotMatch(markupText(key, id), /\{\w+\}/, key);
    }
    const progress = Object.keys(english).filter((key) => typeof english[key] === "string" && isProgressNotice(english[key]));
    for (const key of ["speechWorking", "speechListening", "installingRunner", "searchProgress", "recommendationsProgress"]) {
      assert.ok(progress.includes(key), key);
    }
    for (const key of progress) {
      for (const id of CATALOG.locales) assert.ok(isProgressNotice(STRINGS[id][key]), `${id}.${key}`);
    }
  });

  test("user-facing text comes from the catalogs", () => {
    const root = join(here, "..");
    const sources = uiSources(root);
    const html = renderedPage();
    assert.deepEqual(unboundMarkup(html, Object.values(sources).join("\n")), []);
    assert.deepEqual(literalStrings(sources), []);
    assert.equal(unboundMarkup('<p id="x">Hello</p><input title="Hi" />', "").length, 2);
    assert.equal(literalStrings({ "x.js": 'a.textContent = "Hello"; b = `${copy.x} ${y}`;' }).length, 2);
  });
});
