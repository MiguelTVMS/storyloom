import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import { choiceRepo, createModelSearch, hitKey } from "../model-search.js";
import { MODEL_TYPES } from "../model-view.js";
import { choiceDetails, choiceReadme, placeSharedDetails, renderSearchChoice } from "../search-view.js";

const en = stringsFor("en-US");
const pt = stringsFor("pt-BR");

const facts = (found, card = null, type = "", locale = "en-US") => Object.fromEntries(
  choiceDetails(found, card, { copy: stringsFor(locale), locale, type }).facts.map((fact) => [fact.label, fact.value]),
);

function node(tag) {
  return {
    tag, children: [], textContent: "", hidden: false, dataset: {}, classList: { add() {}, remove() {}, toggle() {} },
    append(...children) { this.children.push(...children); },
    replaceChildren(...children) { this.children = children; },
    setAttribute() {}, removeAttribute() {},
    before(other) { this.previous = other; },
  };
}

function searcher(backend) {
  const shown = [];
  const search = createModelSearch({
    backend, onStart() {}, onResults() {}, onError() {}, onSelect() {}, onDetailError() {},
    onDetail: () => shown.push(search.state.card),
  });
  return { search, shown };
}

describe("selected search result details", () => {
  test("shows the details of every model type's app option", async () => {
    const backend = createPreviewBackend();
    const { search, shown } = searcher(backend);
    for (const type of MODEL_TYPES) {
      await search.run({ type, provider: "local" });
      const hit = search.state.hits.find((item) => item.found.option);
      shown.length = 0;
      await search.select(hitKey(hit));
      const found = search.state.choice;
      assert.equal(search.state.card.repo, found.option.repo, type);
      assert.equal(shown.at(-1), search.state.card);
      const details = choiceDetails(found, search.state.card, { copy: en, locale: "en-US", type });
      assert.match(details.stats, /download/, type);
      assert.ok(details.description, type);
      const listed = facts(found, search.state.card, type);
      for (const label of [en.searchFacts.type, en.searchFacts.repo, en.filterAuthor, en.searchFacts.option, en.modelStatus, en.modelSize, en.modelFormat, en.filterLicense, en.modelFile]) {
        assert.ok(listed[label], `${type}: ${label}`);
      }
      const portuguese = choiceDetails(found, search.state.card, { copy: pt, locale: "pt-BR", type });
      assert.ok(portuguese.facts.every((fact) => fact.label), type);
    }
  });

  test("reuses a loaded card and ignores a late or failed one", async () => {
    const preview = createPreviewBackend();
    const calls = [];
    let answer = (args) => preview.invoke("hub_model", args);
    const backend = { invoke: (command, args) => (command === "hub_model" ? (calls.push(args), answer(args)) : preview.invoke(command, args)) };
    const { search } = searcher(backend);
    await search.run({ type: "image_generation", provider: "local" });
    const [first, second, third] = search.state.hits.filter((item) => item.found.option).map(hitKey);
    await search.select(first);
    await search.select(first);
    assert.deepEqual(calls, [{ repo: search.state.choice.option.repo, category: "card" }]);

    let finish;
    answer = () => new Promise((resolve) => { finish = resolve; });
    const late = search.select(second);
    await search.select(first);
    finish({ repo: "late", readme_failed: true });
    await late;
    assert.equal(search.state.card.repo, search.state.choice.option.repo);

    answer = async () => { throw new Error("offline"); };
    await search.select(third);
    assert.equal(search.state.card, null);
    assert.equal(search.state.choice.id, third);
  });

  test("describes Hugging Face results that cannot be used", () => {
    const hit = {
      repo: "org/guard", publisher: "org", description: "A guard.", format: "gguf", downloads: 3, likes: 1,
      updated_at: "2025-01-02T12:00:00", staff_pick: true, capabilities: ["text"], rank: { parameters: 2e9, created: "2024-05-06T12:00:00" },
    };
    const found = { hit, compatible: false, reason: "listed_only" };
    assert.equal(choiceRepo(found), "org/guard");
    assert.equal(choiceReadme(found, hit), hit);
    assert.equal(choiceReadme({ reason: "gated" }, hit), null);
    assert.equal(choiceReadme(found, null), null);
    const details = choiceDetails(found, null, { copy: en, locale: "en-US", type: "guard" });
    assert.equal(details.description, "A guard.");
    assert.match(details.stats, /3 downloads · 1 like · Staff pick/);
    const listed = facts(found, null, "guard");
    assert.equal(listed[en.searchParameters], "2B");
    assert.equal(listed[en.searchFacts.created], "May 6, 2024");
    assert.equal(listed[en.searchFacts.updated], "Jan 2, 2025");
    const card = { description: "From the card.", task: "text-generation", architecture: "llama", license: "mit", created_at: "2024-01-01" };
    const bare = { hit: { repo: "org/x" } };
    assert.equal(choiceDetails(bare, card, { copy: en, locale: "en-US" }).description, "From the card.");
    assert.equal(facts(bare, card)[en.searchArchitecture], "llama");
    assert.equal(facts(bare, card)[en.filterLicense], "mit");
    assert.equal(choiceDetails(bare, { description: "fill-mask", task: "fill-mask" }, { copy: en, locale: "en-US" }).description, "");
  });

  test("describes hosted and network results", async () => {
    const backend = createPreviewBackend();
    await backend.invoke("provider_action", { request: { action: "connect", provider: "openrouter", method: "api_key", fields: { api_key: "k" } } });
    for (const type of MODEL_TYPES) {
      const { results: [found] } = await backend.invoke("search_type_models", { request: { type, provider: "openrouter" } });
      const details = choiceDetails(found, null, { copy: en, locale: "en-US", type });
      assert.match(details.description, /preview model/, type);
      const listed = facts(found, null, type);
      assert.equal(listed[en.modelId], found.hosted.model);
      assert.ok(listed[en.searchFacts.type] && listed[en.searchFacts.inputs] && listed[en.searchFacts.created], type);
    }
    const found = {
      hosted: {
        model: "org/m", vision: true, context: 4096,
        details: {
          repo: "org/m", downloads: 5, likes: 2, parameters: 7e9, dimensions: 1024, voices: 3, resolutions: ["1K"],
          inputs: ["text", "odd"], outputs: ["embeddings"], capabilities: ["tools"], hosts: ["One"], quantization: "fp8",
          knowledge_cutoff: "2026-02-28", retires: "2027-01-10", updated: "2026-03-01", size_bytes: 2e9,
        },
      },
    };
    assert.equal(choiceRepo(found), "org/m");
    const listed = facts(found, { formats: ["transformers"], capabilities: ["tools"] });
    assert.equal(listed[en.searchFacts.inputs], "Text, odd");
    assert.equal(listed[en.searchCapabilities], `${en.capabilityTools}, ${en.capabilityVision}`);
    assert.equal(listed[en.filterLibrary], "transformers");
    assert.equal(listed[en.searchFacts.dimensions], "1,024");
    assert.equal(listed[en.searchFacts.voices], "3");
    assert.equal(listed[en.searchFacts.hosts], "One");
    assert.ok(listed[en.searchFacts.retires] && listed[en.searchFacts.knowledge] && listed[en.searchFacts.context]);
    assert.match(choiceDetails(found, null, { copy: en, locale: "en-US" }).stats, /5 downloads/);

    const remote = { remote: { model: "Studio", kind: "audio", details: { format: "audio", size_bytes: 1e9 } } };
    assert.equal(choiceRepo(remote), "");
    const shared = facts(remote);
    assert.equal(shared[en.networkMachine], "Studio");
    assert.equal(shared[en.modelFormat], en.audioModel);
    assert.equal(shared[en.searchFacts.type], en.modelTypeAudio);
  });

  test("renders the details and moves the shared README", async () => {
    const nodes = {};
    const get = (id) => (nodes[id] ||= node("div"));
    const document = { createElement: node };
    const option = { type: "guard", tier: "other", model_id: "unknown", repo: "org/g", format: "gguf", size_bytes: 10, installed: true };
    renderSearchChoice(get, { name: "G", provider: "local", provider_name: "Local", action: "use", compatible: true, option }, en, "en-US", { document });
    assert.equal(get("search-choice-description").hidden, true);
    assert.equal(get("search-choice-stats").hidden, true);
    assert.ok(get("search-choice-facts").children.some((row) => row.children[1].textContent === en.installed));
    placeSharedDetails(get, true);
    assert.equal(get("search-choice-heading").previous, get("search-terms"));
    assert.equal(get("search-choice").children.at(-1), get("search-readme-box"));
    placeSharedDetails(get, false);
    assert.equal(get("search-details-heading").previous, get("search-terms"));
    assert.equal(get("search-detail-body").children.at(-1), get("search-readme-box"));
    const css = readFileSync(new URL("../styles.css", import.meta.url), "utf8");
    assert.match(css, /\.splitter \{ display: none; \}\n\s+\.search-layout \{ grid-template-columns: minmax\(0, 1fr\); \}/);
    const html = readFileSync(new URL("../index.html", import.meta.url), "utf8");
    for (const id of ["search-choice-stats", "search-choice-heading", "search-choice-facts", "search-readme-box"]) assert.match(html, new RegExp(`id="${id}"`));
  });
});
