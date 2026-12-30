import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { HELP_LANGUAGES, helpLanguage } from "../help.js";
import { handleHelpMcp, readHelpFile } from "../help-mcp.js";
import { fillLanguageMenu, languageOptions, legacyLanguage, MANIFEST, migrateLanguage, stringsFor, systemLanguage } from "../i18n.js";
import { formatAdvancedSettings, languageChoice, parseAdvancedSettings } from "../settings-form.js";

function storage(entries = {}) {
  const values = new Map(Object.entries(entries));
  return {
    values,
    getItem: (key) => (values.has(key) ? values.get(key) : null),
    removeItem: (key) => values.delete(key),
  };
}

describe("language selection", () => {
  test("accepts every manifest id and alias", () => {
    for (const { id, aliases = [] } of MANIFEST.locales) {
      for (const name of [id, id.toUpperCase(), ...aliases]) {
        assert.equal(languageChoice(name), id);
        assert.equal(helpLanguage(name), id);
      }
    }
    assert.equal(languageChoice("fr"), "system");
    assert.deepEqual(HELP_LANGUAGES, MANIFEST.locales.map(({ id }) => id));
  });

  test("builds the menu from the manifest in each language's own name", () => {
    const copy = stringsFor("en-US");
    assert.deepEqual(languageOptions(copy), [["system", copy.followOs], ...MANIFEST.locales.map(({ id, name }) => [id, name])]);
    const menu = {
      value: "pt-BR",
      options: [],
      replaceChildren(...options) {
        this.options = options;
        this.value = options[0].value;
      },
    };
    const document = { createElement: (tag) => ({ tag }) };
    fillLanguageMenu(menu, document, copy);
    assert.equal(menu.value, "pt-BR");
    assert.deepEqual(menu.options.map((option) => option.lang), [undefined, ...HELP_LANGUAGES]);
    assert.equal(menu.options[2].textContent, "Português (Brasil)");
    menu.value = "";
    fillLanguageMenu(menu, document, copy);
    assert.equal(menu.value, "system");
    const html = renderedPage();
    assert.doesNotMatch(html, /<option value="(en-US|pt-BR)"/);
  });

  test("prefers the core's OS language over the browser's", () => {
    const browser = { languages: ["pt-PT", "en-US"], language: "en-US" };
    assert.equal(systemLanguage("en_GB.UTF-8", browser), "en_GB.UTF-8");
    assert.equal(systemLanguage(null, browser), "pt-PT");
    assert.equal(systemLanguage(" ", { languages: [], language: "en-GB" }), "en-GB");
    assert.equal(systemLanguage(undefined), "");
  });

  test("retires the legacy local copy in favor of saved settings", () => {
    const store = storage({ "drph.lang": "pt-BR" });
    assert.equal(legacyLanguage(store), "pt-BR");
    assert.equal(migrateLanguage(store, "en-US"), "en-US");
    assert.equal(store.getItem("drph.lang"), null);
    assert.equal(legacyLanguage(store), null);
    assert.equal(migrateLanguage(store, ""), "system");
    assert.equal(migrateLanguage(storage({ "drph.lang": "pt" }), undefined), "pt-BR");
    const app = readFileSync(new URL("../app.js", import.meta.url), "utf8");
    assert.doesNotMatch(app, /storyloom\.lang/);
  });

  test("keeps a language changed in advanced JSON", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const store = storage({ "drph.lang": "pt-BR" });
    const current = await backend.invoke("get_settings");
    await backend.invoke("save_settings", { settings: { ...current, language: "pt-BR" } });
    const edited = parseAdvancedSettings(formatAdvancedSettings({ ...(await backend.invoke("get_settings")), language: "en" }));
    assert.equal((await backend.invoke("save_settings", { settings: edited })).language, "en-US");
    const status = await backend.invoke("status");
    assert.equal(languageChoice(migrateLanguage(store, status.settings.language)), "en-US");
  });

  test("offers every manifest language in the help MCP", () => {
    const { tools } = handleHelpMcp({ id: 1, method: "tools/list" }).result;
    for (const tool of tools) assert.deepEqual(tool.inputSchema.properties.language.enum, HELP_LANGUAGES);
    assert.equal(readHelpFile("pt", "chats").language, "pt-BR");
  });
});
