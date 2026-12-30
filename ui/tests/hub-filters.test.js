import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { previewPage, previewProviderModels, previewProviders } from "../conversation-providers.js";
import { HUB_FILTERS, HUB_SORTS, createHubFilters } from "../hub-filters.js";
import { stringsFor } from "../i18n.js";
import { optionLabel } from "../model-options.js";
import { foundHit, modelSearchRequest, typeSearchRequest } from "../model-search.js";
import { externalType, isGuardModel, modelCapabilities, modelMatchesType, modelUses, releasedChoices } from "../model-view.js";
import { previewSearch } from "../preview-search.js";
import { RUNTIME_SELECTS, createRuntimeButtons, runtimeAction } from "../runtime-buttons.js";
import { resultAction, resultCard, resultUrl } from "../search-view.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const en = stringsFor("en-US");
const pt = stringsFor("pt-BR");

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, dataset: {}, textContent: "", value: "", hidden: false });
    this.classList = { add() {} };
  }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  focus() {}
  addEventListener(name, listener) { this.listeners[name] = listener; }
  fire(name, event = {}) { return this.listeners[name]({ preventDefault() {}, ...event }); }
  find(id) {
    if (this.id === id) return this;
    for (const child of this.children) {
      const found = child.find(id);
      if (found) return found;
    }
    return null;
  }
}

function page() {
  const roots = {};
  const get = (id) => Object.values(roots).map((root) => root.find(id)).find(Boolean) || (roots[id] ||= Object.assign(new Node("div"), { id }));
  return { get, document: { createElement: (tag) => new Node(tag) } };
}

describe("advanced Local search", () => {
  test("offers every core filter and sort", () => {
    const core = read("../crates/storyloom-core/src/hub_filters.rs");
    const list = (name) => [...core.split(`pub const ${name}`)[1].split("];")[0].matchAll(/"([a-z_0-9]+)"/g)].map((match) => match[1]);
    assert.deepEqual(HUB_FILTERS.map((field) => field.key).sort(), [...list("FILTERS"), "updated_after"].sort());
    assert.deepEqual(HUB_SORTS.map(([id]) => id), list("SORTS"));
    const html = renderedPage();
    for (const [id, label] of HUB_SORTS) {
      assert.ok(html.includes(`<option value="${id}" data-i18n="${label}">`), id);
      assert.ok(en[label] && pt[label]);
    }
    for (const field of HUB_FILTERS) {
      for (const label of [field.label, ...(field.choices || []).map(([, key]) => key)]) assert.ok(en[label] && pt[label], label);
    }
    assert.ok(html.includes('id="search-advanced"') && html.includes('id="search-filters"'));
  });

  test("expands, applies, and clears filters", () => {
    const { get, document } = page();
    let applied = 0;
    let copy = en;
    const filters = createHubFilters({ document, get, copy: () => copy, onApply: () => { applied += 1; } });
    const toggle = get("search-advanced");
    const panel = get("search-filters");
    assert.equal(panel.hidden, true);
    assert.equal(toggle.textContent, "Add filter");
    toggle.fire("click");
    assert.equal(toggle.attributes["aria-expanded"], "true");
    const license = get("search-filter-license");
    assert.equal(license.attributes.list, "search-filter-license-values");
    license.value = " mit ";
    license.fire("input");
    get("search-filter-gated").value = "true";
    get("search-filter-gated").fire("change");
    assert.equal(toggle.textContent, "Add filter (2)");
    assert.deepEqual(filters.values(), { license: "mit", gated: "true" });
    license.fire("keydown", { key: "a" });
    license.fire("keydown", { key: "Enter" });
    get("search-filters-apply").fire("click");
    assert.equal(applied, 2);
    assert.ok(panel.hidden);
    copy = pt;
    filters.relabel();
    assert.equal(get("search-filter-gated").value, "true");
    assert.equal(toggle.textContent, "Adicionar filtro (2)");
    get("search-filters-clear").fire("click");
    assert.deepEqual(filters.values(), {});
    assert.equal(applied, 3);
    filters.show(false);
    assert.ok(toggle.hidden && panel.hidden);
    filters.show(true);
    assert.equal(toggle.hidden, false);
  });

  test("sends filters with each kind of search", async () => {
    const filters = { license: "mit" };
    assert.deepEqual(modelSearchRequest({ query: "x", filters }).args.filters, filters);
    assert.deepEqual(modelSearchRequest({ filters }).args.filters, filters);
    assert.equal(modelSearchRequest({ filters: {} }).args.filters, undefined);
    assert.deepEqual(typeSearchRequest({ type: "audio", filters }).args.request.filters, filters);
    const backend = createPreviewBackend();
    const found = await previewSearch({}, { type: "audio", filters }, (command, values) => backend.invoke(command, values));
    assert.ok(found.results.length && found.results.every((item) => item.hit));
  });
});

describe("search result links", () => {
  test("open the model's page on its source", () => {
    const { document } = page();
    const opened = [];
    const card = (hit) => resultCard(document, hit, { selected: "", copy: en, locale: "en-US", onSelect() {}, onOpen: (url) => opened.push(url) });
    const hosted = foundHit({ id: "api:openrouter:a/b", provider: "openrouter", provider_name: "OpenRouter", name: "Venice: Uncensored", hosted: { model: "a/b" }, compatible: true, action: "use", url: "https://openrouter.ai/a/b" });
    const link = card(hosted).children[1];
    assert.equal(link.href, "https://openrouter.ai/a/b");
    assert.equal(link.attributes["aria-label"], "Open Venice: Uncensored on OpenRouter");
    link.fire("click");
    link.fire("auxclick");
    assert.deepEqual(opened, ["https://openrouter.ai/a/b"]);
    assert.equal(card({ repo: "x/y" }).children[1].href, "https://huggingface.co/x/y");
    const ranked = card({ repo: "x/y", rank: { parameters: 7_000_000_000, created: "2026-01-02T00:00:00Z" } }).children[0].children.at(-1);
    assert.match(ranked.children.map((item) => item.textContent).join(" "), /7B parameters Created/);
    assert.equal(resultUrl({}), "");
    assert.equal(card(foundHit({ ...hosted.found, url: "" })).tag, "button");
    assert.equal(resultAction({ compatible: false, reason: "gated" }, en, "en-US"), en.searchGated);
  });
});

describe("runtime buttons", () => {
  test("download, update, and hide", async () => {
    const { get } = page();
    const backend = createPreviewBackend();
    const status = [];
    const refresh = async () => buttons.render((await backend.invoke("status")).runners);
    const buttons = createRuntimeButtons({ get, backend, copy: () => en, onStatus: (text) => status.push(text), onDone: refresh });
    const html = renderedPage();
    for (const id of RUNTIME_SELECTS) assert.ok(html.includes(`id="${id}-action"`));
    get("runtime-gguf").value = "llama.cpp";
    get("runtime-image").value = "mock";
    await refresh();
    const button = get("runtime-gguf-action");
    assert.equal(button.attributes["aria-label"], "Download llama.cpp");
    assert.ok(get("runtime-image-action").hidden && get("runtime-mlx-action").hidden);
    await button.fire("click");
    assert.equal(button.attributes["aria-label"], "Update llama.cpp");
    await button.fire("click");
    assert.ok(button.hidden);
    await buttons.install("runtime-gguf");
    assert.equal(status.length, 4);
    get("runtime-audio").value = "llama.cpp";
    get("runtime-audio").fire("change");
    assert.ok(get("runtime-audio-action").hidden);
    assert.equal(runtimeAction({ supported: false }), "");
  });

  test("report a failed install", async () => {
    const { get } = page();
    const status = [];
    const backend = { invoke: async () => { throw new Error("offline"); } };
    const buttons = createRuntimeButtons({ get, backend, copy: () => en, onStatus: (text) => status.push(text), onDone: async () => {} });
    get("runtime-mlx").value = "mlx";
    buttons.render([{ spec: { id: "mlx", name: "MLX" }, installed: false }]);
    const first = buttons.install("runtime-mlx");
    await buttons.install("runtime-mlx");
    await first;
    assert.match(status.at(-1), /offline/);
    assert.equal(get("runtime-mlx-action").disabled, false);
    buttons.render(null);
    assert.ok(get("runtime-mlx-action").hidden);
  });
});

describe("provider model types", () => {
  test("choose and show hosted media models", () => {
    const state = {};
    const act = (action, values = {}) => previewProviders(state, { action, ...values });
    act("connect", { provider: "groq", method: "api_key", fields: { api_key: "k" } });
    assert.throws(() => act("models", { provider: "groq", type: "embedding" }));
    assert.throws(() => act("choose", { id: "api:groq:x", type: "embedding" }));
    const [guard] = act("models", { provider: "groq", type: "guard" });
    act("choose", { id: guard.id, name: guard.name, type: "guard" });
    const [model] = previewProviderModels(state);
    assert.equal(externalType(model), "guard");
    assert.ok(isGuardModel(model) && modelMatchesType(model, "guard") && !modelMatchesType(model, "conversation"));
    assert.equal(modelUses(model).setups, false);
    assert.equal(optionLabel(model, "guard", "en-US", en), model.spec.name);
    const image = { spec: { id: "api:openai:img", name: "img", format: "image" } };
    assert.deepEqual(modelCapabilities(image), ["image_generation"]);
    assert.equal(externalType({ spec: { id: "local" } }), "");
    assert.equal(previewPage(state, "nanogpt", "a", "audio"), "https://nano-gpt.com/models/audio/a");
    assert.equal(previewPage(state, "nanogpt", "a", "guard"), "https://nano-gpt.com/models/text/a");
    act("connect", { provider: "custom", method: "none", base_url: "http://localhost:1234/v1" });
    assert.equal(previewPage(state, "custom", "a", "audio"), "http://localhost:1234");
  });

  test("resets embedding prefixes for hosted models", async () => {
    const backend = createPreviewBackend();
    const save = (embedding_model_id) => backend.invoke("save_settings", { settings: { embedding_model_id } });
    assert.equal((await save("api:openai:embed")).embedding_query_prefix, "");
    assert.equal((await save("api:huggingface:e5")).embedding_query_prefix, "query: ");
    await save("api:openai:embed");
    assert.equal((await save("mock-embed")).embedding_passage_prefix, "passage: ");
    assert.equal(releasedChoices({ audio_model_id: "api:a:b" }, { audio_model_id: "api:a:b" }), null);
    assert.deepEqual(releasedChoices({ audio_model_id: "api:a:b" }, { audio_model_id: "", embedding_query_prefix: "q" }), { audio_model_id: "", embedding_query_prefix: "q" });
  });
});
