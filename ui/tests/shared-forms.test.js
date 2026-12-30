import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { BEHAVIOR_FIELDS, behaviorRow, behaviorValue, DEFAULT_SAMPLING, GUARD_FIELDS, SETUP_SAMPLING, showBehavior } from "../behavior-fields.js";
import { controlKit, form, formMarkup } from "../form-controls.js";
import { stringsFor } from "../i18n.js";
import { createModelChoice, fillModelMenu, NO_MODEL, pickedModel } from "../model-picker.js";
import { createProviderPicker, fillProviderPicker } from "../provider-picker.js";
import { createSettingsDraft } from "../settings-draft.js";
import { renderedPage } from "./form-page.js";

const read = (name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8");
const en = stringsFor("en-US", "en-US");

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, textContent: "", value: "", checked: false, disabled: false });
    this.classList = { add: (name) => { this.className = name; } };
  }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
  fire(name) { return this.listeners[name](); }
}
const make = (tag) => new Node(tag);

function limits(html, id) {
  const tag = new RegExp(`<input id="${id}"[^>]*>`).exec(html)[0];
  return ["min", "max", "step"].map((name) => new RegExp(` ${name}="([^"]+)"`).exec(tag)?.[1]);
}

describe("shared Settings and model forms", () => {
  test("builds every behavior number from one description", () => {
    const html = renderedPage();
    for (const [name, id] of Object.entries(SETUP_SAMPLING)) {
      const skip = name === "max_tokens" ? 1 : 0;
      assert.deepEqual(limits(html, DEFAULT_SAMPLING[name]).slice(skip), limits(html, id).slice(skip), name);
      assert.deepEqual(limits(html, `${DEFAULT_SAMPLING[name]}-slider`).slice(skip), limits(html, `${id}-slider`).slice(skip), name);
    }
    assert.deepEqual(limits(html, "type-guard-temperature"), limits(html, "setup-temperature"));
    assert.deepEqual(limits(html, "default-context"), ["0", undefined, "1"]);
    assert.deepEqual(limits(html, "setup-context"), ["1", undefined, "1"]);
    assert.equal(GUARD_FIELDS.guard_temperature.max, BEHAVIOR_FIELDS.temperature.max);
    assert.match(html, /id="setup-temperature-slider"[^>]*aria-labelledby="setup-temperature-label setup-temperature-slider-name"/);
    assert.doesNotMatch(formMarkup(behaviorRow("x", "temperature", { note: false })), /x-default/);
    assert.match(formMarkup(form.slider("y", "temperature", "text", { min: 0, max: 1, step: 1 })), /id="y" type="number" min="0"/);

    assert.equal(behaviorValue("temperature", "5"), 2);
    assert.equal(behaviorValue("temperature", ""), 0.7);
    assert.equal(behaviorValue("top_k", "12.6"), 13);
    assert.equal(behaviorValue("seed", "-40"), -40);
    const nodes = { only: make("input") };
    showBehavior((id) => nodes[id], "only", 3);
    assert.equal(nodes.only.value, 3);
  });

  test("each protection requires its own confirmation, including JSON edits", async () => {
    const nodes = {};
    const get = (id) => (nodes[id] ||= make("input"));
    const draft = createSettingsDraft({ get, copy: () => en, onError: assert.fail });
    const area = get("advanced-json");
    const values = () => JSON.parse(area.value);
    const keys = ["block_minor_profiles", "block_minor_images", "block_uncertain"];
    for (const key of keys) {
      draft.load({}, true);
      const control = get(key.replaceAll("_", "-"));
      assert.equal(control.checked, true);
      control.checked = false;
      control.fire("change");
      assert.equal(values()[key], false);
      assert.equal(await draft.confirmProtections(values(), (text, actions) => {
        assert.ok(text && actions[0].label);
        assert.equal(actions.find(a => a.primary).value, false);
        assert.equal(actions.at(-1).value, false);
        return false;
      }), null);
      assert.equal(control.checked, true);
      assert.equal(values()[key], true);
      area.value = JSON.stringify({ [key]: false });
      area.fire("change");
      assert.equal(control.checked, false);
      assert.deepEqual(await draft.confirmProtections(values(), () => true), [key]);
      draft.load(values(), true);
      assert.deepEqual(await draft.confirmProtections(values(), assert.fail), []);
      assert.deepEqual(await draft.confirmProtections({ [key]: true }, assert.fail), []);
    }
    draft.load({}, true);
    let count = 0;
    assert.deepEqual(await draft.confirmProtections(Object.fromEntries(keys.map(k => [k, false])), () => ++count > 0), keys);
    assert.equal(count, 3);
  });

  test("holds Settings changes until Save", () => {
    const nodes = {};
    const get = (id) => (nodes[id] ||= make("input"));
    const errors = [];
    const draft = createSettingsDraft({ get, copy: () => en, onError: (message) => errors.push(message) });
    const saved = { theme: "system", language: "en-US", temperature: 0.7, memory_instructions: "Remember", conversation_style: "long" };
    draft.load(saved);
    assert.equal(draft.dirty(), false);
    assert.equal(get("default-context").value, 2048);
    assert.equal(get("default-temperature-slider").value, 0.7);
    assert.match(get("default-temperature-default").textContent, /0\.7/);
    const values = () => JSON.parse(get("advanced-json").value);

    get("theme").value = "ocean";
    get("theme").fire("change");
    get("language").value = "pt-BR";
    get("language").fire("change");
    get("settings-style").value = "short";
    get("settings-style").fire("change");
    get("settings-scenes").checked = false;
    get("settings-scenes").fire("change");
    get("settings-media").value = "always";
    get("settings-media").fire("change");
    get("settings-art-style").value = " ";
    get("settings-art-style").fire("change");
    get("helper-debug-switch").checked = true;
    get("helper-debug-switch").fire("change");
    get("brave-search-switch").checked = true;
    get("brave-search-switch").fire("change");
    get("web-search-switch").checked = false;
    get("web-search-switch").fire("change");
    assert.equal(get("brave-search-switch").disabled, true);
    get("default-temperature-slider").value = "1.25";
    get("default-temperature-slider").fire("input");
    get("default-temperature-slider").fire("change");
    get("default-top-k").value = "900";
    get("default-top-k").fire("change");
    get("default-context").value = "";
    get("default-context").fire("change");
    const next = values();
    assert.equal(next.theme, "ocean");
    assert.equal(next.language, "pt-BR");
    assert.equal(next.conversation_style, "short");
    assert.equal(next.scene_descriptions, false);
    assert.equal(next.media_frequency, "always");
    assert.equal(next.art_style, "photorealistic");
    assert.equal(next.helper_debug, true);
    assert.equal(next.web_search_enabled, false);
    assert.equal(next.brave_search_enabled, true);
    assert.equal(next.temperature, 1.25);
    assert.equal(next.top_k, 200);
    assert.equal(next.context_length, 2048);
    assert.equal(draft.dirty(), true);

    draft.load({ ...saved, device: "cpu", memory_instructions: "Newer" });
    assert.equal(values().device, "cpu");
    assert.equal(values().theme, "ocean");
    assert.equal(get("memory-instructions").value, "Newer");
    get("memory-instructions").value = "Mine";
    draft.load({ ...saved, device: "cpu", memory_instructions: "Newer" });
    assert.equal(get("memory-instructions").value, "Mine");

    get("advanced-json").value = JSON.stringify({ ...values(), temperature: 0.2 });
    get("advanced-json").fire("change");
    assert.equal(get("default-temperature").value, 0.2);
    get("advanced-json").value = "{";
    get("advanced-json").fire("change");
    get("theme").value = "porcelain";
    get("theme").fire("change");
    assert.equal(errors.length, 1);
    assert.equal(get("theme").value, "system");
    draft.load(saved);
    assert.equal(get("advanced-json").value, "{");

    draft.load({}, true);
    assert.equal(draft.dirty(), false);
    assert.equal(get("theme").value, "system");
    assert.equal(get("settings-style").value, "long");
    assert.equal(get("memory-instructions").value, "");
    get("default-temperature").value = "";
    get("default-temperature").fire("change");
    assert.equal(values().temperature, 0.7);
  });

  test("uses one Save button on Settings and model pages", () => {
    const html = renderedPage();
    for (const id of ["save-settings", "save-setup"]) assert.match(html, new RegExp(`id="${id}" class="icon-button primary save-button"`));
  });

  test("fills provider and model pickers the same way", () => {
    const kit = controlKit({ createElement: make });
    const picker = createProviderPicker(kit, "p", "Provider", () => {});
    assert.equal(picker.className, "provider-picker");
    const providers = [{ id: "local" }, { id: "venice", name: "Venice" }];
    assert.equal(fillProviderPicker(picker, make, providers, "venice", "en-US"), "venice");
    assert.equal(fillProviderPicker(picker, make, providers, "gone", "en-US", { label: "All" }), "");
    assert.equal(picker.children[0].disabled, false);
    fillProviderPicker(picker, make, providers, "", "en-US", { label: "Pick", disabled: true });
    assert.equal(picker.children[0].disabled, true);
    const html = renderedPage();
    for (const id of ["provider-add", "search-provider"]) assert.match(html, new RegExp(`id="${id}" class="provider-picker"`));
    for (const id of ["setup-model-choice", "speech-model"]) assert.match(html, new RegExp(`id="${id}" class="model-picker"`));

    const menu = [{ label: "Here", items: [{ value: "a", label: "A" }, { value: "b", label: "B" }] }];
    const select = make("select");
    fillModelMenu(select, make, menu, "", { none: "None", local: true });
    assert.equal(select.value, NO_MODEL);
    assert.equal(pickedModel(NO_MODEL), "");
    assert.equal(pickedModel("a"), "a");

    const choice = createModelChoice();
    choice.fill(menu, "b");
    assert.equal(choice.value(), "b");
    assert.equal(choice.menu(), menu);
    choice.set("missing");
    assert.equal(choice.value(), "");
    choice.set("a");
    assert.equal(choice.value(), "a");
    choice.fill(menu, "");
    assert.equal(choice.value(), "a");
    choice.fill([], "");
    assert.equal(choice.value(), "");
  });

  test("keeps hand-built fields out of Settings and Models", () => {
    const modules = ["conversation-setup.js", "providers.js", "response-settings.js", "helper-debug.js", "hub-filters.js", "image-parts.js",
      "model-settings.js", "recommended.js", "mcp-access.js", "network.js", "search-view.js", "model-picker.js", "provider-picker.js", "settings-draft.js"];
    for (const name of modules) assert.doesNotMatch(read(name), /(createElement|make|element)\("(input|select|textarea)"/, name);
    const page = read("index.html");
    const screens = page.slice(page.indexOf('id="view-models"'), page.indexOf('id="view-help"'));
    assert.doesNotMatch(screens, /<(input|select|textarea)\b/);
  });
});
