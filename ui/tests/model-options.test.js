import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { createConversationPicks, memoryText, picksSummary } from "../conversation-picks.js";
import { STRINGS } from "../i18n.js";
import {
  CONVERSATION_TIERS, conversationPicks, sizeConversationPicks, useConversationPicks,
  MODEL_OPTIONS, TIERS, downloadJobId, guardOptionChoices, modelOptionsFor, offeredChoices, optionChoices, optionLabel, optionLanguage,
  optionModel, optionSettings, optionTypeModel, previewOptionModels, renderOptionNote, tierLabel,
} from "../model-options.js";
import { audioKind } from "../model-settings.js";
import { MODEL_SEARCH, MODEL_TOOLS, SHOWN_MODEL_TOOLS, modelMatchesType } from "../model-view.js";
import { createRecommendation, guardStatus } from "../recommended.js";
import { fillModelMenu, guardMenu } from "../model-picker.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const en = STRINGS["en-US"];
const pt = STRINGS["pt-BR"];
const model = (id, format = "gguf", installed = true) => ({ spec: { id, name: id, format }, installed });

function make(tag) {
  const children = {};
  return {
    tag, textContent: "", value: "", hidden: false, disabled: false, listeners: {}, children: [],
    addEventListener(name, fn) { this.listeners[name] = fn; },
    append(...items) { this.children.push(...items); },
    replaceChildren(...items) { this.children = items; },
    querySelector(selector) { return (children[selector] ||= make("child")); },
  };
}

describe("model options", () => {
  test("match the core catalog", () => {
    const core = JSON.parse(read("../crates/storyloom-core/src/model_options.json"));
    assert.deepEqual(MODEL_OPTIONS.languages, core.languages);
    assert.deepEqual(MODEL_OPTIONS.models.map((item) => item.spec.id), core.models.map((item) => item.id));
    for (const item of core.models) {
      const shown = optionModel(item.id);
      assert.equal(shown.spec.name, item.name);
      assert.equal(shown.spec.format, item.format);
      assert.equal(shown.spec.size_bytes, item.size_bytes);
      assert.equal(shown.repo, item.repo);
      assert.equal(shown.license, item.license);
      assert.equal(shown.license_url, item.license_url ?? null);
      assert.equal(shown.terms_required, item.terms_required);
      assert.deepEqual(shown.settings || {}, item.settings || {});
      assert.equal(shown.disk_bytes || 0, item.disk_bytes || 0);
      if (!item.catalog && !item.id.startsWith("hf:")) assert.ok(shown.spec.url.includes(item.revision), item.id);
    }
    for (const language of ["en-US", "pt-BR"]) {
      const safety = read(`../crates/storyloom-core/src/safety/${language.toLowerCase().replace("-", "_")}.rs`);
      for (const id of MODEL_OPTIONS.languages[language].guard) assert.ok(safety.includes(id), id);
      assert.match(read(`help/${language}/model-setups.md`), /\{#model-options\}[\s\S]*install_model_option/);
    }
    for (const [language, types] of Object.entries(MODEL_OPTIONS.languages)) {
      for (const type of Object.keys(types)) {
        const options = modelOptionsFor(type, language);
        assert.deepEqual(options.map((item) => item.tier), type === "guard" ? TIERS.slice(0, 2) : type === "conversation" ? CONVERSATION_TIERS : TIERS);
        for (const item of options) assert.ok(modelMatchesType({ spec: item.spec }, type), `${type} ${item.spec.id}`);
      }
    }
  });

  test("open Model Search from a model page", () => {
    assert.equal(MODEL_SEARCH, true);
    assert.ok(MODEL_TOOLS.includes("search"));
    assert.ok(SHOWN_MODEL_TOOLS.includes("search"));
    const html = renderedPage();
    assert.match(html, /id="open-search" class="icon-button"/);
    assert.match(html, /id="model-option-note"/);
    assert.match(html, /data-help-section="model-options"/);
    const app = read("app.js");
    assert.match(app, /appOptions: true/);
    assert.match(app, /SHOWN_MODEL_TOOLS\.includes\(name\)/);
    assert.match(app, /downloadJobId\(model\.spec\.id\)/);
  });

  test("list the app's options before other installed models", () => {
    assert.equal(optionLanguage("fr"), "en-US");
    assert.equal(optionLanguage("pt-BR"), "pt-BR");
    assert.deepEqual(modelOptionsFor("other", "en-US"), []);
    assert.equal(optionModel("none"), null);
    assert.equal(tierLabel("other", en), "");
    assert.equal(tierLabel("extra_small", pt), "Extrapequeno");

    const picks = modelOptionsFor("conversation", "en-US").map((item) => item.spec.id);
    const models = [...previewOptionModels([picks[1]]), model("mine"), model("never", "gguf", false)];
    const ids = optionChoices(models, "conversation", "en-US").map((item) => item.spec.id);
    assert.deepEqual(ids, [...picks, "mine"]);
    assert.deepEqual(optionChoices(null, "conversation", "en-US"), []);
    const unsupported = models.map((item) => ({ ...item, supported: false }));
    assert.deepEqual(optionChoices(unsupported, "conversation", "en-US").map((item) => item.spec.id), [picks[1], "mine"]);

    assert.match(optionLabel({ spec: optionModel(picks[0]).spec }, "conversation", "en-US", en), /^Comfortable · Qwen/);
    assert.match(optionLabel(models[0], "conversation", "en-US", en), /^Qwen2\.5 7B/);
    assert.match(optionLabel(model("mine"), "conversation", "en-US", en), /^mine \(/);

    const choices = offeredChoices([...models, model("api:venice:x")], "en-US", en);
    assert.match(choices[0].model, /Comfortable · .* · Not installed/);
    assert.match(choices[1].model, /Balanced · .* · Installed/);
    assert.equal(choices.at(-1).model, "mine");
  });

  test("open each type on a fitting model", () => {
    const none = previewOptionModels();
    const picks = modelOptionsFor("conversation", "en-US").map((item) => item.spec.id);
    assert.equal(optionTypeModel(none, {}, "conversation", "en-US").spec.id, picks[0]);
    assert.equal(optionTypeModel(none, { conversation_model_id: picks[2] }, "conversation", "en-US").spec.id, picks[2]);
    assert.equal(optionTypeModel([...none, model("mine")], {}, "conversation", "en-US").spec.id, "mine");
    assert.equal(optionTypeModel([model("remote:studio:talker")], {}, "conversation", "en-US").spec.id, "remote:studio:talker");
    assert.equal(optionTypeModel([], {}, "conversation", "en-US"), null);
    assert.equal(optionTypeModel([...none, model("mock-audio", "audio")], {}, "audio", "en-US").spec.id, "mock-audio");
    assert.equal(optionTypeModel(previewOptionModels(["chatterbox-multilingual-q8"]), {}, "audio", "en-US").spec.id, "chatterbox-multilingual-q8");
    assert.equal(optionTypeModel(previewOptionModels(["tiny-voca-f32"]), {}, "audio", "en-US").spec.id, "tiny-voca-f32");

    assert.equal(optionTypeModel(none, {}, "guard", "en-US"), null);
    const guarded = previewOptionModels(["llama-guard-3-1b-q4"]);
    assert.equal(optionTypeModel(guarded, {}, "guard", "en-US").spec.id, "llama-guard-3-1b-q4");
    assert.equal(optionTypeModel(none, { guard_model_id: "llama-guard-3-1b-q4" }, "guard", "en-US").spec.id, "llama-guard-3-1b-q4");
    assert.equal(optionTypeModel(none, { guard_model_id: "gone" }, "guard", "en-US"), null);
    const { named, others } = guardOptionChoices([...none, model("mine")], {}, "en-US");
    assert.equal(named.length, 2);
    assert.deepEqual(others.map((item) => item.spec.id), ["mine"]);
    assert.deepEqual(guardOptionChoices(null, {}, "en-US"), { named: [], others: [] });
  });

  test("describe an option and carry its settings", () => {
    assert.equal(optionSettings("embedding", "bge-small-en-v1.5-f16").embedding_pooling, "cls");
    assert.deepEqual(optionSettings("conversation", "qwen2.5-7b-instruct-q4"), {});
    assert.deepEqual(optionSettings("guard", "mine"), {});
    assert.equal(audioKind({ spec: optionModel("qwen3-tts-0.6b-base-q4").spec }), "gguf");

    const note = make("p");
    const text = () => note.querySelector("[data-option]").textContent;
    const link = note.querySelector("a");
    const [recommended, small] = modelOptionsFor("guard", "en-US");
    renderOptionNote(note, { spec: recommended.spec, installed: true }, "guard", "en-US", en);
    assert.equal(note.hidden, false);
    assert.equal(text(), "Recommended option from the app. License: Llama 3.2 Community License.");
    assert.equal(link.hidden, true);
    renderOptionNote(note, { spec: small.spec, installed: false }, "guard", "en-US", en);
    assert.ok(text().includes(en.modelOptionDownload));
    assert.equal(link.hidden, false);
    assert.equal(link.href, small.license_url);
    renderOptionNote(note, model("mine"), "guard", "en-US", en);
    assert.equal(note.hidden, true);
    renderOptionNote(note, null, "guard", "en-US", en);
    assert.equal(note.hidden, true);
  });

  test("size conversation picks to the computer", async () => {
    const gib = 1024 ** 3;
    const fallback = conversationPicks();
    const mac = sizeConversationPicks({ ram_bytes: 128 * gib, gpu: "Apple M5 Max", gpu_bytes: 115448725504, budget_bytes: 115448725504 }, "pt-BR");
    assert.deepEqual(mac.picks.map((pick) => pick.model_id), ["qwen4-35b-a3b-q4", "qwen4-35b-a3b-q8", "qwen3.5-122b-a10b-q4"]);
    const tiny = sizeConversationPicks({ ram_bytes: gib, gpu: null, gpu_bytes: null, budget_bytes: gib });
    assert.deepEqual(tiny.picks.map((pick) => pick.model_id), MODEL_OPTIONS.languages["en-US"].conversation.slice(0, 3));
    useConversationPicks(mac);
    assert.equal(conversationPicks(), mac);
    assert.equal(modelOptionsFor("conversation", "en-US")[2].memory_bytes, mac.picks[2].memory_bytes);
    useConversationPicks({ picks: [{ model_id: "x" }, { model_id: "y" }, { model_id: "z" }] });
    assert.equal(conversationPicks(), fallback);
    const status = await createPreviewBackend({ delayMs: 0 }).invoke("status");
    useConversationPicks(status.conversation_picks);
    assert.equal(conversationPicks(), status.conversation_picks);
    useConversationPicks(null);
    assert.equal(conversationPicks(), fallback);
    assert.equal(tierLabel("most", pt), "Quase todo o computador");
  });

  test("show the conversation picks with use and download buttons", () => {
    class Node {
      constructor(tag) { Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, dataset: {}, classList: { add() {}, remove() {}, toggle() {} } }); }
      append(...items) { this.children.push(...items); }
      replaceChildren(...items) { this.children = items; }
      setAttribute(name, value) { this.attributes[name] = value; }
      addEventListener(name, fn) { this.listeners[name] = fn; }
    }
    const nodes = {};
    const get = (id) => (nodes[id] ||= new Node("div"));
    const used = [];
    const fetched = [];
    const card = createConversationPicks({ document: { createElement: (tag) => new Node(tag) }, get, id: "picks", copy: () => en, locale: () => "en-US", onUse: (id) => used.push(id), onDownload: (id) => fetched.push(id) });
    const [first, second] = modelOptionsFor("conversation", "en-US").map((item) => item.spec.id);
    const models = previewOptionModels([first]);
    card.show({ models, current: first });
    assert.equal(get("picks").hidden, false);
    assert.match(get("picks-summary").textContent, /8 GB of memory, running on the processor/);
    const rows = get("picks-list").children;
    assert.equal(rows.length, 3);
    assert.equal(rows[0].children[2].children[0].textContent, "In use");
    assert.equal(rows[0].children[2].children.length, 1);
    assert.equal(rows[0].children[1].children[2].textContent, en.pickComfortableNote);
    rows[1].children[2].children[0].listeners.click();
    rows[1].children[2].children[1].listeners.click();
    assert.deepEqual(used, [second]);
    assert.deepEqual(fetched, [second]);
    card.show({ models, current: first });
    assert.equal(get("picks-list").children, rows);
    card.show({ models, current: "", downloading: second });
    const busy = get("picks-list").children[1];
    assert.equal(busy.children[2].children[1].disabled, true);
    assert.match(busy.children[1].children[1].textContent, /Downloading/);
    card.show({ models, current: "", visible: false });
    assert.equal(get("picks").hidden, true);
    card.show({ models: null, current: "" });
    assert.equal(get("picks").hidden, true);

    const gib = 1024 ** 3;
    assert.equal(memoryText(undefined, "en-US"), "0 GB");
    assert.match(picksSummary({ ram_bytes: 32 * gib, gpu: "RTX", gpu_bytes: 8 * gib, budget_bytes: 8 * gib }, en, "en-US"), /RTX with 8 GB/);
    assert.match(picksSummary({ ram_bytes: 32 * gib, gpu: "Radeon", gpu_bytes: null, budget_bytes: 16 * gib }, pt, "pt-BR"), /Radeon\./);
  });

  test("download options in the preview", async () => {
    const guard = MODEL_OPTIONS.languages["en-US"].guard[0];
    assert.equal(downloadJobId(guard), "hf:QuantFactory/Llama-Guard-3-1B-GGUF");
    assert.equal(downloadJobId("mine"), "mine");
    assert.equal(downloadJobId("tiny-voca-f32"), "tiny-voca-f32");
    const backend = createPreviewBackend({ delayMs: 0 });
    await backend.invoke("download_model", { id: "tiny-voca-f32" });
    const { models } = await backend.invoke("status");
    assert.ok(models.find((item) => item.spec.id === "tiny-voca-f32").installed);
  });

  test("offer guard options without a search button", () => {
    const models = previewOptionModels(["llama-guard-3-1b-q4"]);
    const select = make("select");
    const { menu, value } = guardMenu(models, {}, en, "en-US");
    fillModelMenu(select, make, menu, value);
    assert.match(select.children[0].children[0].textContent, /^Recommended/);
    assert.match(guardStatus(models, {}, en, "en-US"), /Llama Guard 3 1B \(Q4_K_M\)/);
    const nodes = {};
    const get = (id) => (nodes[id] ||= make("div"));
    const page = createRecommendation({
      get, make, copy: () => en, locale: () => "en-US", icon: () => {}, appOptions: true,
      hooks: { redraw() {}, openLink() {}, browse() {}, save() {}, install() {} },
    });
    page.show("guard", models, { guard_model_id: "llama-guard-3-1b-q4", guard_max_tokens: 20 });
    assert.equal(get("browse-recommended").hidden, true);
    assert.match(get("guard-hint").textContent, /Llama Guard 3 1B \(Q4_K_M\)/);
  });
});
