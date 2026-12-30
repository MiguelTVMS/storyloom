import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { mergeUiPrefs, parseAdvancedSettings } from "../settings-form.js";
import { readWebSearch, showWebSearch, WEB_SEARCH_CONTROLS, WEB_SEARCH_DEFAULTS } from "../web-search.js";

function page() {
  const nodes = {};
  return (id) => (nodes[id] ||= { checked: false, disabled: false, value: "" });
}

describe("web search settings", () => {
  test("starts with DuckDuckGo on and Brave Search off", async () => {
    const html = renderedPage();
    for (const id of WEB_SEARCH_CONTROLS) assert.ok(html.includes(`id="${id}"`), id);
    const saved = await createPreviewBackend().invoke("get_settings");
    for (const [key, value] of Object.entries(WEB_SEARCH_DEFAULTS)) assert.equal(saved[key], value, key);
    const find = page();
    showWebSearch(find, {});
    assert.equal(find("web-search-switch").checked, true);
    assert.equal(find("duckduckgo-search-switch").checked, true);
    assert.equal(find("brave-search-switch").checked, false);
    assert.equal(find("brave-api-key").value, "");
    assert.throws(() => parseAdvancedSettings('{"web_search_enabled":"yes"}'), /web_search_enabled/);
  });

  test("keeps the Brave Search key inside the Brave Search box", () => {
    const html = renderedPage();
    const box = html.match(/<div id="brave-search-box" class="setting-box">([\s\S]*?)<\/div>/)[1];
    assert.ok(box.includes('id="brave-search-switch"'));
    assert.ok(box.includes('id="brave-api-key"'));
  });

  test("leaves Brave Search off with a saved key until it is turned on", () => {
    const find = page();
    showWebSearch(find, { brave_api_key: "saved" });
    assert.equal(find("brave-search-switch").checked, false);
    assert.equal(find("brave-api-key").value, "saved");
    const settings = { ...WEB_SEARCH_DEFAULTS, brave_api_key: "" };
    showWebSearch(find, settings);
    find("brave-api-key").value = "key";
    const saved = mergeUiPrefs(settings, readWebSearch(find, settings));
    assert.equal(saved.web_search_enabled, true);
    assert.equal(saved.duckduckgo_search_enabled, true);
    assert.equal(saved.brave_search_enabled, false);
    assert.equal(saved.brave_api_key, "key");
    showWebSearch(find, saved);
    assert.equal(find("brave-search-switch").checked, false);
    find("brave-search-switch").checked = true;
    const next = mergeUiPrefs(saved, readWebSearch(find, saved));
    assert.equal(next.duckduckgo_search_enabled, true);
    assert.equal(next.brave_search_enabled, true);
    showWebSearch(find, next);
    find("brave-api-key").value = "other";
    assert.equal(readWebSearch(find, next).brave_search_enabled, true);
    find("brave-search-switch").checked = false;
    assert.equal(readWebSearch(find, next).brave_search_enabled, false);
    assert.equal(mergeUiPrefs(next, {}).brave_search_enabled, true);
  });

  test("the master switch turns every provider off and remembers them", () => {
    const find = page();
    let settings = { web_search_enabled: true, duckduckgo_search_enabled: true, brave_search_enabled: true, brave_api_key: "key" };
    showWebSearch(find, settings);
    find("web-search-switch").checked = false;
    settings = readWebSearch(find, settings);
    assert.equal(settings.web_search_enabled, false);
    showWebSearch(find, settings);
    for (const id of ["duckduckgo-search-switch", "brave-search-switch"]) {
      assert.equal(find(id).checked, false, id);
      assert.equal(find(id).disabled, true, id);
    }
    assert.equal(find("brave-api-key").disabled, true);
    assert.deepEqual(readWebSearch(find, settings), settings);
    find("web-search-switch").checked = true;
    settings = readWebSearch(find, settings);
    showWebSearch(find, settings);
    assert.equal(find("duckduckgo-search-switch").checked, true);
    assert.equal(find("brave-search-switch").checked, true);
    assert.equal(find("brave-api-key").disabled, false);
  });
});
