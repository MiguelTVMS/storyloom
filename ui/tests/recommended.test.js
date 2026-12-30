import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { STRINGS } from "../i18n.js";
import { setupFieldsFor } from "../link-catalog.js";
import { guardChoices, typeChoice, typeControls, typeModel } from "../model-settings.js";
import { guardCapable, isGuardModel, looksLikeGuard, modelMatchesType, modelTypeLabel, modelUses } from "../model-view.js";
import { RECOMMENDED, RECOMMENDED_DEFAULTS, TYPE_FIELDS, createRecommendation, fieldId, fieldValue, guardStatus, metaTerms, recommendationFor } from "../recommended.js";
import { fillModelMenu, guardMenu } from "../model-picker.js";
import { refusalText } from "../safety.js";
import { parseAdvancedSettings } from "../settings-form.js";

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

describe("recommended models", () => {
  test("match the core catalog and the markup", () => {
    assert.deepEqual(RECOMMENDED, JSON.parse(read("../crates/storyloom-core/src/recommended.json")));
    const html = renderedPage();
    for (const id of ["recommended-model", "recommended-heading", "recommended-name", "recommended-repo", "recommended-applies", "recommended-terms", "install-recommended", "browse-recommended", "recommended-result", "embedding-max-length-row", "embedding-pooling-row", "setup-guard-row", "guard-hint", "search-terms"]) {
      assert.ok(html.includes(`id="${id}"`), id);
    }
    for (const [type, fields] of Object.entries(TYPE_FIELDS)) {
      assert.ok(html.includes(`id="setup-${type}-settings"`));
      const links = setupFieldsFor(type).map(([key]) => key);
      assert.ok(links.includes("install_recommended"));
      assert.deepEqual(fields.map((field) => field.key).sort(), Object.keys(recommendationFor(type).settings).sort());
      for (const field of fields) {
        for (const suffix of ["", "-label", "-default"]) assert.ok(html.includes(`id="${fieldId(field.key)}${suffix}"`), field.key);
        assert.ok(links.includes(field.key));
        assert.ok(en[field.label] && pt[field.label]);
      }
    }
    assert.equal(recommendationFor("audio"), null);
    assert.equal(parseAdvancedSettings('{"guard_max_tokens": 30}').guard_max_tokens, 30);
    for (const language of ["en-US", "pt-BR"]) {
      const help = read(`help/${language}/model-setups.md`);
      assert.match(help, /\{#recommended-models\}/);
      assert.match(help, /\{#guard-settings\}/);
      assert.match(help, /Llama 3\.2 Community License/);
      for (const key of Object.keys(RECOMMENDED_DEFAULTS)) assert.ok(help.includes(key), key);
    }
  });

  test("recognize guard models and keep them out of Conversation", () => {
    const guard = model("hf:gguf:x/Llama-Guard-3-8B-GGUF:a.gguf");
    const chat = model("chat");
    assert.ok(isGuardModel(guard));
    assert.equal(modelMatchesType(guard, "conversation"), false);
    assert.equal(modelMatchesType(guard, "guard"), true);
    assert.equal(modelUses(guard).setups, false);
    assert.equal(modelTypeLabel("guard", en), "Content guard");
    assert.equal(looksLikeGuard("Null-Guard/LFM2.5-350M"), false);
    assert.equal(looksLikeGuard("flowxai/scam-guard-qwen"), false);
    assert.equal(looksLikeGuard("x/Qwen3-Guard"), true);
    assert.equal(looksLikeGuard(null), false);
    assert.equal(guardCapable(model("mock-chat")), false);
    assert.equal(guardCapable(model("remote:a:llama-guard")), false);
    assert.equal(modelMatchesType(model("remote:a:llama-guard"), "conversation"), false);
    assert.deepEqual(typeChoice("guard", "g", "s"), { guard_model_id: "g" });
    const controls = typeControls("guard", guard);
    assert.ok(controls.guard && controls.recommend && controls.save && !controls.setup);

    const models = [chat, model("mock-chat"), guard, model("other-guard", "mlx", false)];
    const choices = guardChoices(models, {});
    assert.deepEqual(choices.named, [guard]);
    assert.deepEqual(choices.others, [chat]);
    assert.equal(typeModel(models, {}, "guard"), guard);
    assert.equal(typeModel(models, { guard_model_id: "chat" }, "guard"), chat);
    assert.equal(typeModel([chat], {}, "guard"), null);
    assert.equal(typeModel(models, { guard_model_id: "gone" }, "guard"), null);
    assert.equal(guardChoices(null, {}).named.length, 0);

    const select = make("select");
    const fillGuard = (list, saved) => { const { menu, value } = guardMenu(list, saved, en); fillModelMenu(select, make, menu, value); };
    fillGuard(models, {});
    assert.equal(select.value, guard.spec.id);
    assert.equal(select.children[0].label, en.networkThisMachine);
    assert.equal(select.children[1].label, `${en.networkThisMachine} · ${en.guardOthers}`);
    fillGuard([], {});
    assert.equal(select.children[0].children[0].textContent, en.guardNone);
    fillGuard(models, { guard_model_id: "gone" });
    assert.equal(select.value, "gone");
    assert.match(select.children[0].children[0].textContent, /gone/);
    assert.match(guardStatus(models, {}, en), /is checking/);
    assert.equal(guardStatus([chat], {}, en), en.guardOff);
    assert.equal(guardStatus(models, { guard_model_id: "other-guard" }, en), en.guardMissing);
  });

  test("names Meta's terms and bounds each field", () => {
    assert.equal(metaTerms(recommendationFor("guard").repo).license, "Llama 3.2 Community License");
    assert.equal(metaTerms("x/Llama-Guard-4-12B").license, "Llama 4 Community License");
    assert.equal(metaTerms("x/llama-guard-3-1b").license, "Llama 3.2 Community License");
    assert.equal(metaTerms("x/Llama-Guard-3-8B").url, "https://dev.meta.ai/llama/llama3_1/license");
    assert.equal(metaTerms("x/Meta-Llama-Guard-2-8B").license, "Llama 3 Community License");
    assert.equal(metaTerms("intfloat/multilingual-e5-small"), null);
    assert.equal(metaTerms(undefined), null);
    const [text, , length, pooling] = TYPE_FIELDS.embedding;
    assert.equal(fieldValue(text, "x".repeat(250)).length, 200);
    assert.equal(fieldValue(text, null), "");
    assert.equal(fieldValue(length, "4"), 16);
    assert.equal(fieldValue(length, "300.4"), 300);
    assert.equal(fieldValue(length, ""), 512);
    assert.equal(fieldValue(pooling, "cls"), "cls");
    assert.equal(fieldValue(pooling, "max"), "mean");
    assert.equal(fieldValue(TYPE_FIELDS.guard[0], "0.3"), 0.3);
    assert.match(refusalText("Image generation refused (guard_failed): the content guard model could not check this request (x).", "en-US"), /could not check/);
  });

  test("install, explain, and save from the page", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const nodes = {};
    const get = (id) => (nodes[id] ||= make("div"));
    const seen = { redraws: 0, links: [], browsed: [] };
    let fail = null;
    const page = createRecommendation({
      get, make, copy: () => en, locale: () => "en-US",
      icon: (node, name, label) => { node.label = label; },
      hooks: {
        redraw: () => { seen.redraws += 1; },
        openLink: (url) => seen.links.push(url),
        browse: (type) => seen.browsed.push(type),
        save: async (changes) => backend.invoke("save_settings", { settings: changes }),
        install: async (kind) => {
          if (fail) throw fail;
          await backend.invoke("install_recommended_model", { kind });
        },
      },
    });
    await page.install();
    assert.equal(seen.redraws, 0);
    const show = async (type) => {
      const status = await backend.invoke("status");
      page.show(type, status.models, status.settings);
      return status;
    };
    await show("conversation");
    assert.equal(get("recommended-model").hidden, true);

    page.show("embedding", [], { embedding_model_id: "api:openai:text-embedding-3-small" });
    assert.ok(get("recommended-model").hidden && get("embedding-pooling-row").hidden);
    page.show("embedding", [], { embedding_model_id: "api:huggingface:intfloat/e5-base" });
    page.show("guard", [], { guard_model_id: "api:openai:omni-moderation-latest" });
    assert.ok(get("recommended-model").hidden);

    await show("embedding");
    assert.match(get("recommended-name").textContent, /multilingual-e5-small/);
    assert.equal(get("recommended-terms").hidden, true);
    assert.equal(get("setup-embedding-settings").hidden, false);
    const prefix = get("type-embedding-query-prefix");
    assert.equal(prefix.value, "query: ");
    prefix.value = "mine";
    await show("embedding");
    assert.equal(prefix.value, "mine");
    assert.equal(prefix.listeners.change, undefined);
    assert.deepEqual(page.changes("conversation"), {});
    assert.equal(page.changes("embedding").embedding_query_prefix, "mine");
    await backend.invoke("save_settings", { settings: page.changes("embedding") });
    assert.equal(get("type-embedding-pooling").children.length, 3);

    assert.equal(get("install-recommended").hidden, false);
    await get("install-recommended").listeners.click();
    await show("embedding");
    assert.equal(prefix.value, "query: ");
    assert.equal(get("install-recommended").hidden, true);
    assert.equal(get("browse-recommended").hidden, false);
    assert.equal(get("browse-recommended").label, en.findOtherModels);
    assert.equal(get("recommended-result").hidden, false);
    assert.equal(get("recommended-result").textContent, en.recommendedDone);
    assert.match(get("recommended-name").textContent, /Installed/i);

    await show("guard");
    assert.equal(get("install-recommended").hidden, false);
    assert.equal(get("recommended-result").hidden, true);
    assert.equal(get("recommended-terms").hidden, false);
    assert.match(get("recommended-terms").querySelector("[data-terms]").textContent, /Meta's terms/);
    assert.match(get("guard-hint").textContent, /only the safety rules/);
    const link = get("recommended-terms").querySelector("a");
    link.listeners.click({ preventDefault() {}, currentTarget: link });
    assert.deepEqual(seen.links, ["https://dev.meta.ai/llama/llama3_2/license"]);
    get("browse-recommended").listeners.click();
    assert.deepEqual(seen.browsed, ["guard"]);
    fail = new Error("offline");
    await page.install();
    await show("guard");
    assert.equal(get("recommended-result").textContent, "offline");
    assert.equal(get("install-recommended").hidden, false);
    fail = "download paused";
    await page.install();
    await show("guard");
    assert.equal(get("recommended-result").hidden, true);
    fail = null;
    await Promise.all([page.install(), page.install()]);
    await page.install();
    const status = await show("guard");
    assert.equal(status.settings.guard_model_id, recommendationFor("guard").model_id);
    assert.match(get("guard-hint").textContent, /Llama Guard 3 1B \(Q8_0\) is checking/);
    assert.equal(status.models.filter((item) => item.spec.id === status.settings.guard_model_id).length, 1);
    assert.equal(get("install-recommended").hidden, true);
    assert.equal(get("browse-recommended").hidden, false);
    assert.equal(get("recommended-result").textContent, en.recommendedDone);
    await assert.rejects(backend.invoke("install_recommended_model", { kind: "audio" }));

    page.show("guard", status.models, { ...status.settings, guard_model_id: "gone" });
    assert.equal(get("install-recommended").hidden, true);
    assert.equal(get("recommended-result").hidden, true);
    assert.equal(get("guard-hint").textContent, `${en.guardHint} ${en.guardMissing}`);

    const removed = status.models.map((item) => (item.spec.id === status.settings.guard_model_id ? { ...item, installed: false } : item));
    page.show("guard", removed, status.settings);
    assert.equal(get("install-recommended").hidden, false);
    page.show("guard", undefined, status.settings);
    assert.equal(get("install-recommended").hidden, false);

    const [hit] = await backend.invoke("search_models", { category: "guard" });
    const detail = await backend.invoke("hub_model", { repo: hit.repo });
    page.showTerms(detail.repo);
    assert.equal(get("search-terms").hidden, false);
    const embedding = await backend.invoke("hub_model", { repo: recommendationFor("embedding").repo });
    assert.equal(embedding.options[0].label, "multilingual-e5-small");
    page.showTerms(embedding.repo);
    assert.equal(get("search-terms").hidden, true);
  });
});
