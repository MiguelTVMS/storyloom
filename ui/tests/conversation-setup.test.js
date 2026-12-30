import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { CONVERSATION_COPY, conversationCopy } from "../conversation-copy.js";
import { PREVIEW_PRESETS, previewProviderModels, previewProviders } from "../conversation-providers.js";
import {
  SHOWN_MODELS, SOURCES, availableChoices, createConversationSetup, fieldLabel, methodLabel, methodNote, modelOwner, searchChoices, pickerSource, shareShown,
} from "../conversation-setup.js";
import { helpHeadings } from "../help.js";
import { SETUP_CONTROLS, createSetupHelp, setupHelp } from "../setup-help.js";
import { stringsFor } from "../i18n.js";
import { typeControls } from "../model-settings.js";
import { setupFieldsFor } from "../link-catalog.js";
import {
  companionModel, conversationSource, isExternalModel, localModels, modelCapabilities, modelFacts, modelMatchesType, modelStateLabel, modelUses,
} from "../model-view.js";

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, textContent: "", value: "" });
    this.classList = { add() {}, remove() {}, toggle() {} };
    this.dataset = {};
  }
  append(...children) { this.children.push(...children); }
  removeAttribute(name) { delete this.attributes[name]; }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
  click() { return this.listeners.click(); }
  focus() { this.focused = true; }
  find(id) {
    if (this.id === id) return this;
    for (const child of this.children) {
      const found = child.find(id);
      if (found) return found;
    }
    return null;
  }
  text() { return [this.textContent, ...this.children.map((child) => child.text())].join(" "); }
}

const model = (id, format, filename = "") => ({ spec: { id, name: id, format, filename }, installed: true });
const tick = () => new Promise((resolve) => setImmediate(resolve));

async function panel(chosen = true, appOptions = false) {
  const preview = createPreviewBackend();
  const roots = {};
  const get = (id) => (roots[id] ||= new Node("div"));
  const find = (id) => Object.values(roots).map((root) => root.find(id)).find(Boolean) || null;
  const hooks = { guided: chosen, renders: 0, overrides: {}, timers: [], help: [], went: [], answer: true, locale: "en-US", chosen: [], recognition: [] };
  const backend = {
    async invoke(cmd, args) {
      const override = hooks.overrides[args.request.action];
      if (override) return override(args.request);
      return preview.invoke(cmd, args);
    },
  };
  const document = { createElement: (tag) => new Node(tag), getElementById: find, activeElement: null };
  let models = [];
  let current = "mock-chat";
  const state = {};
  const show = () => state.setup.show({ type: hooks.type, model: models.find((item) => item.spec.id === current) || null, models, recognition: hooks.recognition.at(-1) || "", chosen: hooks.guided });
  const load = async () => { models = (await preview.invoke("status")).models; };
  state.setup = createConversationSetup({
    document, get, backend, appOptions,
    copy: () => stringsFor(hooks.locale, "en-US"),
    locale: () => hooks.locale,
    onChoose: async (id) => { hooks.guided = true; hooks.chosen.push(id); current = id; await load(); show(); },
    onRecognition: async (id) => { hooks.recognition.push(id); },
    onRefresh: async () => { await load(); show(); },
    onChange: show,
    onRender: () => { hooks.renders += 1; },
    onHelp: (section) => hooks.help.push(section),
    onNavigate: (target, provider) => { hooks.went.push(target); hooks.wentTo = provider; },
  });
  await load();
  show();
  await state.setup.refresh();
  const change = async (id, value, event = "change") => {
    const node = find(id);
    if (typeof value === "boolean") node.checked = value;
    else node.value = value;
    const done = node.listeners[event]();
    await done;
    await tick();
  };
  const type = (id, value) => change(id, value, "input");
  const press = async (id) => { await find(id).click(); await tick(); };
  const act = (action, values = {}) => preview.invoke("provider_action", { request: { action, ...values } });
  const select = (id, list = models) => { current = id; models = list; show(); };
  return { preview, setup: state.setup, hooks, find, get, change, type, press, act, select, document, models: () => models };
}

describe("conversation setup", () => {
  test("offers the app's model options without search", async () => {
    const p = await panel(true, true);
    assert.match(p.find("conversation-choices").text(), /Comfortable/);
    assert.equal(p.find("conversation-find-model"), null);
    await p.change("conversation-recognition", "qwen3-vl-2b-instruct-q4");
    p.select("mock-chat");
    assert.match(p.get("setup-recognition").text(), /not downloaded yet/);
    await p.press("conversation-recognition-open");
    assert.deepEqual(p.hooks.went, ["image_recognition"]);
    p.select("gone", []);
    await p.change("conversation-source", "local");
    assert.equal(p.find("conversation-find-model"), null);
  });

  test("offers provider models for Conversation and image recognition", () => {
    const en = stringsFor("en-US", "en-US");
    const seer = model("api:venice:vision-embed-audio-ple-x", "vision", "Venice");
    const plain = model("cli:grok:vision-tool", "gguf", "Grok Build");
    assert.deepEqual(["a", "remote:a:b", seer.spec.id, plain.spec.id].map(conversationSource), ["local", "network", "api", "cli"]);
    assert.equal(isExternalModel(null), false);
    assert.deepEqual(localModels([seer, plain, model("a", "gguf")]).length, 1);
    assert.deepEqual(modelCapabilities(seer), ["text", "image"]);
    assert.deepEqual(modelCapabilities(plain), ["text"]);
    assert.equal(companionModel(seer), false);
    assert.equal(modelMatchesType(seer, "image_recognition"), true);
    assert.equal(modelMatchesType(plain, "image_recognition"), false);
    assert.equal(modelMatchesType(seer, "audio"), false);
    assert.deepEqual(typeControls("image_recognition", seer, ["temperature", "top_p"]).samples, ["temperature"]);
    assert.deepEqual(typeControls("image_recognition", seer).samples, ["temperature", "max_tokens"]);
    assert.deepEqual(typeControls("image_recognition", model("cli:grok:x", "vision")).samples, []);
    assert.equal(modelStateLabel(seer, en), "Through Venice");
    assert.equal(modelFacts(seer, en, "en-US").length, 3);
    assert.ok(modelUses(seer).setups && modelUses(seer).tools);
    assert.equal(modelOwner(plain.spec.id), "grok");
    assert.equal(modelOwner("a"), "");

    const api = typeControls("conversation", seer, ["temperature"]);
    assert.deepEqual(api.samples, ["temperature"]);
    assert.ok(!api.gpu && !api.thinking && !api.recognition && api.history && api.context);
    assert.equal(typeControls("conversation", seer).samples.length, 4);
    const cli = typeControls("conversation", plain);
    assert.ok(!cli.sampling && cli.recognition && cli.memory);
    assert.equal(typeControls("conversation", model("remote:a:b", "gguf")).gpu, false);
    assert.deepEqual(availableChoices([{ ...model("x", "gguf"), missing: true }, model("y", "image"), model("z", "gguf")], "local").map((item) => item.id), ["z"]);
    assert.equal(searchChoices([{ name: "Alpha", model: "org/beta" }], "BETA").length, 1);
  });

  test("labels every preset in both languages", () => {
    const core = readFileSync(new URL("../../crates/storyloom-core/src/providers/mod.rs", import.meta.url), "utf8");
    const shape = (value) => (typeof value === "object" ? Object.fromEntries(Object.entries(value).map(([key, item]) => [key, shape(item)])) : "");
    assert.deepEqual(shape(CONVERSATION_COPY["pt-BR"]), shape(CONVERSATION_COPY["en-US"]));
    for (const copy of Object.values(CONVERSATION_COPY)) {
      for (const source of SOURCES) assert.ok(copy.sources[source] && copy.sourceNotes[source]);
      for (const preset of PREVIEW_PRESETS) {
        assert.ok(core.includes(`id: "${preset.id}"`) && core.includes(`base_url: "${preset.base_url}"`) && core.includes(`env: "${preset.environment}"`));
        for (const method of preset.methods) {
          assert.ok(copy.methods[method.id], method.id);
          assert.ok(methodNote(copy, preset, method.id), method.id);
          for (const field of method.fields) assert.ok(copy.fields[field.id], field.id);
        }
      }
    }
    const copy = conversationCopy("fr");
    assert.equal(methodLabel(copy, "openai", "oauth"), "Sign in with ChatGPT");
    assert.equal(methodLabel(copy, "x", "other"), "other");
    assert.equal(fieldLabel(copy, "huggingface", "api_key"), "Hugging Face token");
    assert.equal(fieldLabel(copy, "x", "other"), "other");
    assert.equal(methodNote(copy, { id: "x" }, "other"), "");
    const html = renderedPage();
    for (const id of ["conversation-setup", "setup-source", "conversation-model-step", "conversation-details-step", "setup-help", "conversation-models", "conversation-details", "setup-recognition", "setup-model-field"]) assert.ok(html.includes(`id="${id}"`));
    for (const language of ["en-US", "pt-BR"]) {
      const help = readFileSync(new URL(`../help/${language}/model-setups.md`, import.meta.url), "utf8");
      const ids = JSON.stringify(helpHeadings(help));
      for (const section of ["model-source", "conversation-model", "conversation-details", "api-providers", "sign-in-methods", "cli-tools", "conversation-images"]) assert.ok(ids.includes(`"${section}"`), section);
    }
  });

  test("offers the registered providers in one named dropdown", async () => {
    const p = await panel();
    const picker = p.find("conversation-source");
    const hint = p.find("conversation-source-note");
    const labels = () => picker.children.map((option) => option.textContent);
    assert.equal(picker.tag, "select");
    assert.equal(p.get("setup-source").children.length, 3);
    assert.equal(p.find("conversation-no-provider").hidden, true);
    assert.deepEqual(labels(), ["Local"]);
    await p.act("register", { provider: "venice" });
    await p.act("register", { provider: "grok" });
    await p.setup.refresh();
    assert.deepEqual(picker.children.map((option) => option.value), ["local", "venice", "grok"]);
    assert.equal(picker.value, "local");
    assert.equal(picker.attributes["aria-label"], "Provider");
    assert.equal(picker.attributes["aria-describedby"], hint.id);
    assert.equal(hint.textContent, CONVERSATION_COPY["en-US"].sourceNotes.local);
    await p.press("conversation-manage-providers");
    assert.equal(p.hooks.wentTo, "local");

    p.document.activeElement = picker;
    for (const [id, source] of [["venice", "api"], ["grok", "cli"], ["local", "local"]]) {
      await p.change("conversation-source", id);
      assert.equal(p.find("conversation-source"), picker);
      assert.equal(picker.value, id);
      assert.equal(hint.textContent, CONVERSATION_COPY["en-US"].sourceNotes[source]);
    }
    p.select("cli:grok:fast", [...p.models(), model("cli:grok:fast", "gguf", "Grok Build")]);
    await tick();
    assert.equal(picker.value, "grok");

    p.hooks.locale = "pt-BR";
    p.select("mock-chat");
    assert.equal(picker.value, "local");
    assert.equal(picker.attributes["aria-label"], "Provedor");
    assert.equal(hint.textContent, CONVERSATION_COPY["pt-BR"].sourceNotes.local);
  });

  test("guides from source to model to details", async () => {
    const p = await panel(false);
    const picker = p.find("conversation-source");
    const models = p.get("conversation-model-step");
    const details = p.get("conversation-details-step");
    assert.equal(p.setup.ready(), false);
    assert.equal(picker.value, "");
    assert.equal(picker.children[0].textContent, "Choose a provider");
    assert.ok(picker.children[0].disabled);
    assert.match(readFileSync(new URL("../styles.css", import.meta.url), "utf8"), /\.setting\.conversation-source \{[^}]*border: 0;/);
    assert.equal(p.find("conversation-source-note").textContent, CONVERSATION_COPY["en-US"].chooseSourceNote);
    assert.ok(models.hidden && details.hidden);
    assert.equal(p.get("conversation-models").children.length, 0);

    p.hooks.overrides.status = async () => { throw new Error("down"); };
    await p.setup.refresh();
    assert.equal(p.find("conversation-source-note").textContent, "down");
    delete p.hooks.overrides.status;

    await p.change("conversation-source", "local");
    assert.equal(picker.children.length, 1);
    assert.ok(!models.hidden && details.hidden);
    assert.doesNotMatch(p.find("conversation-choices").text(), /In use/);
    await p.press("conversation-pick-0");
    assert.deepEqual(p.hooks.chosen, ["mock-chat"]);
    assert.ok(!models.hidden && !details.hidden);
    assert.ok(p.hooks.renders > 0);
  });

  test("explains each control shown on the Conversation setup", () => {
    const html = renderedPage();
    const code = ["conversation-setup.js", "model-picker.js"].map((name) => readFileSync(new URL(`../${name}`, import.meta.url), "utf8")).join("");
    for (const [id] of SETUP_CONTROLS) assert.ok(html.includes(`id="${id}"`) || code.includes(`"${id}"`), id);
    for (const [, id] of setupFieldsFor("conversation")) {
      if (id !== "setup-source") assert.ok(SETUP_CONTROLS.some(([control]) => control === id), id);
    }
    const nodes = {};
    const find = (id) => nodes[id] || null;
    const host = { id: "model-panel", parentElement: { hidden: true } };
    for (const [id] of SETUP_CONTROLS) nodes[id] = { id, parentElement: host };
    for (const language of ["en-US", "pt-BR"]) {
      const { section, entries } = setupHelp(language, find);
      assert.equal(entries.length, SETUP_CONTROLS.length);
      for (const entry of entries) assert.ok(entry.label && entry.text, language);
      assert.ok(readFileSync(new URL(`../help/${language}/model-setups.md`, import.meta.url), "utf8").includes(`{#${section}}`));
    }
    nodes["setup-top-k"].parentElement = { hidden: true, parentElement: host };
    delete nodes["conversation-refresh"];
    for (const id of ["setup-help", "setup-help-heading", "setup-help-splitter", "setup-help-link", "setup-help-list", "model-page-help"]) nodes[id] = new Node("div");
    const list = nodes["setup-help-list"];
    const column = createSetupHelp(find);
    column.render("en-US");
    list.scrollTop = 40;
    column.render("pt-BR");
    assert.equal(nodes["setup-help"].lang, "pt-BR");
    assert.equal(nodes["setup-help-heading"].textContent, "Como usar esta página");
    assert.equal(nodes["setup-help-link"].attributes["data-help-section"], "how-to-use");
    assert.equal(nodes["model-page-help"].attributes["data-help-section"], "how-to-use");
    assert.match(list.innerHTML, /Provedor/);
    assert.doesNotMatch(list.innerHTML, /<h3>Top-k<\/h3>|<h3>Atualizar<\/h3>/);
    assert.equal(list.scrollTop, 40);
    list.innerHTML = "kept";
    column.render("pt-BR");
    assert.equal(list.innerHTML, "kept");
    assert.match(html, /id="setup-help-splitter" class="splitter" data-split="model_panel" data-invert="true"/);
  });

  test("chooses local and network models", async () => {
    const p = await panel();
    assert.ok(p.setup.ready());
    assert.equal(p.setup.sampling(), null);
    assert.match(p.find("conversation-choices").text(), /In use/);
    p.document.activeElement = { id: "conversation-search" };
    await p.type("conversation-search", "nothing-like-this");
    assert.match(p.find("conversation-choices").text(), /No model matches/);
    await p.type("conversation-search", "vision");
    await p.press("conversation-pick-0");
    assert.deepEqual(p.hooks.chosen, ["mock-vision"]);
    assert.ok(p.find("conversation-search").focused);
    await p.change("conversation-recognition", "mock-vision");
    await p.press("conversation-recognition-help");
    assert.deepEqual(p.hooks.recognition, ["mock-vision"]);
    assert.deepEqual(p.hooks.help, ["conversation-images"]);

    assert.equal(p.find("conversation-recognition").children.find((node) => node.label).label, "This computer");
    assert.equal(p.find("conversation-recognition").children[0].value, "none");
    const remote = model("remote:studio:talker", "gguf", "Studio");
    const seer = model("remote:studio:seer", "vision", "Studio");
    const all = [remote, seer, ...p.models()];
    p.select("mock-chat", all);
    assert.deepEqual(p.find("conversation-choices").children.map((group) => group.attributes["aria-label"]).filter(Boolean), ["This computer"]);
    assert.ok(!p.find("conversation-source").children.some((item) => item.value === "network"));
    await p.act("register", { provider: "network" });
    await p.setup.refresh();
    p.select("remote:studio:talker", all);
    assert.ok(p.setup.ready());
    assert.equal(p.find("conversation-source").value, "network");
    assert.deepEqual(p.find("conversation-choices").children.map((group) => group.attributes["aria-label"]).filter(Boolean), ["Studio"]);
    assert.deepEqual(p.find("conversation-recognition").children.map((group) => group.label).filter(Boolean), ["This computer", "Studio"]);
    assert.equal(pickerSource(remote.spec.id), "network");
    assert.deepEqual(shareShown([{ items: [1, 2, 3, 4] }, { items: [5, 6] }], 4), [1, 2, 5, 6]);
    assert.deepEqual(shareShown([]), []);
    await p.press("conversation-refresh");
    assert.ok(p.find("conversation-error"));
    p.select("mock-chat", [model("mock-chat", "gguf")]);
    await p.change("conversation-source", "network");
    await p.press("conversation-open-network");
    assert.equal(p.hooks.wentTo, "network");
    const share = (action, values = {}) => p.preview.invoke("network_action", { request: { action, ...values } });
    await share("enable", { enabled: true });
    await share("allow", { id: "studio" });
    await share("confirm", { id: "studio" });
    await p.press("conversation-refresh");
    assert.match(p.find("conversation-choices").text(), /Mock Chat/);
    p.hooks.type = "image_generation";
    p.select("mock-image");
    await p.change("conversation-source", "network");
    assert.ok(!p.setup.dropdown());
    assert.match(p.find("conversation-choices").text(), /Mock Image/);
    await p.press("conversation-pick-0");
    assert.equal(p.hooks.chosen.at(-1), "remote:studio:mock-image");
    p.hooks.type = "guard";
    p.select("mock-chat");
    assert.ok(!p.find("conversation-source").children.some((item) => item.value === "network"));
    p.hooks.type = undefined;
    await p.act("remove", { provider: "network" });
    await p.setup.refresh();
    p.select("gone", []);
    await p.change("conversation-source", "local");
    await p.press("conversation-find-model");
    assert.equal(p.find("conversation-recognition"), null);
    assert.deepEqual(p.hooks.went, ["providers", "search"]);

    const many = Array.from({ length: SHOWN_MODELS + 5 }, (_, index) => model(`m${index}`, "gguf"));
    p.select(`m${SHOWN_MODELS + 2}`, many);
    assert.equal(p.find("conversation-choices").children.length, 3);
    assert.equal(p.find("conversation-choices").children[1].children.length, SHOWN_MODELS + 2);
    p.hooks.locale = "pt-BR";
    p.select(`m${SHOWN_MODELS + 2}`, many);
    assert.equal(p.get("conversation-source-heading").textContent, "1. Provedor");
  });

  test("chooses hosted models from a signed-in provider", async () => {
    const p = await panel();
    await p.act("register", { provider: "venice" });
    await p.setup.refresh();
    await p.change("conversation-source", "venice");
    await p.press("conversation-open-provider");
    assert.deepEqual([p.hooks.went.at(-1), p.hooks.wentTo], ["providers", "venice"]);
    await p.act("connect", { provider: "venice", method: "api_key", fields: { api_key: "k" } });
    await p.setup.refresh(true);
    await p.setup.refresh(true);
    assert.match(p.get("conversation-models").text(), /Venice Story Large/);
    await p.press("conversation-refresh");
    await p.press("conversation-search-provider");
    assert.deepEqual([p.hooks.went.at(-1), p.hooks.wentTo], ["search", "venice"]);
    await p.press("conversation-pick-1");
    assert.ok(p.setup.ready());
    assert.ok(p.setup.sampling().includes("top_k"));
    assert.equal(p.find("conversation-vision").checked, false);
    await p.change("conversation-vision", true);
    assert.notEqual(p.models().find((item) => item.spec.id === "api:venice:chat-small").spec.format, "vision");
    await p.setup.save();
    await p.setup.save();
    assert.equal(p.models().find((item) => item.spec.id === "api:venice:chat-small").spec.format, "vision");
    await p.press("conversation-vision-help");

    p.hooks.overrides.models = async () => { throw new Error("listing failed"); };
    await p.press("conversation-refresh");
    assert.equal(p.find("conversation-error").textContent, "listing failed");
    await p.press("conversation-use-manual");
    await p.type("conversation-manual", "typed-model");
    await p.press("conversation-use-manual");
    assert.equal(p.hooks.chosen.at(-1), "api:venice:typed-model");
    p.hooks.overrides.models = async () => [];
    await p.press("conversation-refresh");
    assert.match(p.find("conversation-choices").text(), /No chat models/);
    delete p.hooks.overrides.models;

    p.hooks.type = "image_recognition";
    p.select("mock-vision");
    assert.ok(p.setup.dropdown());
    await p.change("conversation-source", "venice");
    assert.ok(!p.setup.dropdown() && !p.setup.ready());
    assert.match(p.find("conversation-choices").text(), /Story Large/);
    assert.doesNotMatch(p.find("conversation-choices").text(), /Chat Small/);
    await p.press("conversation-pick-0");
    assert.ok(p.setup.ready());
    assert.equal(p.setup.provider(), "venice");

    p.hooks.type = "audio";
    p.select("mock-audio");
    await p.change("conversation-source", "venice");
    assert.match(p.find("conversation-choices").text(), /Venice Audio/);
    await p.press("conversation-pick-0");
    assert.equal(p.models().find((item) => item.spec.id === "api:venice:venice/audio-1").spec.format, "audio");
    p.hooks.type = "image_recognition";
    p.select("api:venice:story-large");

    await p.act("disconnect", { provider: "venice" });
    await p.setup.refresh();
    assert.equal(p.setup.ready(), false);
    await p.act("configure", { provider: "venice", enabled: false });
    await p.setup.refresh();
    assert.equal(p.setup.provider(), "local");
    await p.act("configure", { provider: "local", enabled: false });
    await p.setup.refresh();
    assert.ok(p.setup.missing());
    assert.ok(p.find("conversation-no-provider").text().includes(CONVERSATION_COPY["en-US"].noProviders));
    await p.press("conversation-add-provider");
    assert.equal(p.hooks.went.at(-1), "providers");
    assert.equal(p.hooks.wentTo, "");
    await p.setup.update({ ...p.setup.view(), registered: [] });
    assert.ok(p.find("conversation-no-provider").text().includes(CONVERSATION_COPY["en-US"].noProvidersYet));
    await p.act("configure", { provider: "local", enabled: true });
    await p.setup.refresh();
    assert.equal(p.setup.provider(), "local");
    p.hooks.overrides.status = async () => { throw new Error("down"); };
    await p.setup.refresh();
    assert.equal(p.find("conversation-error").textContent, "down");
  });

  test("chooses models from command-line tools", async () => {
    const p = await panel();
    await p.act("register", { provider: "codex" });
    await p.setup.refresh();
    await p.change("conversation-source", "codex");
    assert.ok(p.find("conversation-open-provider"));
    await p.act("cli_login", { tool: "codex" });
    await p.setup.update(p.setup.view());
    p.hooks.overrides.choose = async () => { throw new Error("nope"); };
    await p.press("conversation-pick-0");
    assert.equal(p.find("conversation-error").textContent, "nope");
    delete p.hooks.overrides.choose;
    await p.press("conversation-pick-0");
    assert.equal(p.hooks.chosen.at(-1), "cli:codex:default");
    assert.deepEqual(p.setup.sampling(), []);
    await p.press("conversation-refresh");
    p.hooks.overrides.clis = async () => { throw new Error("no tools"); };
    await p.press("conversation-refresh");
    assert.equal(p.find("conversation-error").textContent, "no tools");
    await p.change("conversation-source", "local");
    p.hooks.overrides.status = async () => previewView();
    await p.setup.refresh();
    assert.equal(p.setup.provider(), "local");
  });
});

function previewView() {
  return JSON.parse(JSON.stringify(previewProviders({}, { action: "status" })));
}

describe("preview providers", () => {
  test("mirrors the provider actions", () => {
    const state = {};
    const act = (action, values = {}) => previewProviders(state, { action, ...values });
    assert.throws(() => act("other"));
    assert.throws(() => act("models", { provider: "nope" }));
    assert.throws(() => act("models", { provider: "groq" }));
    assert.throws(() => act("connect", { provider: "groq", method: "oauth" }));
    assert.throws(() => act("connect", { provider: "custom", method: "none" }));
    assert.throws(() => act("choose", { id: "local" }));
    assert.throws(() => act("choose", { id: "api:groq:a" }));
    assert.throws(() => act("choose", { id: "cli:nope:a" }));
    assert.throws(() => act("cli_login", { tool: "nope" }));
    assert.throws(() => act("cli_models", { tool: "nope" }));
    act("connect", { provider: "venice", method: "x402_base", fields: { wallet_key: "k" } });
    act("connect", { provider: "openai", method: "oauth" });
    for (let index = 0; index < 3; index += 1) act("status");
    assert.deepEqual(act("status").providers[0].sampling, []);
    act("choose", { id: "api:venice:m" });
    act("choose", { id: "cli:grok:m", vision: true });
    assert.equal(previewProviderModels(state).length, 2);
    assert.throws(() => act("register", { provider: "nope" }));
    assert.throws(() => act("configure", { provider: "groq", enabled: false }));
    assert.throws(() => act("configure", { provider: "venice", off_types: ["guard"] }));
    assert.throws(() => act("remove", { provider: "local" }));
    const changed = act("configure", { provider: "venice", enabled: false, label: " V ", off_types: ["conversation"], venice_prompt: true }).registered.find((item) => item.id === "venice");
    assert.deepEqual([changed.name, changed.enabled, changed.types, changed.venice_prompt], ["V", false, ["image_recognition", "image_generation", "audio", "embedding"], true]);
    act("remove", { provider: "venice" });
    assert.equal(previewProviderModels(state).length, 1);
  });

  test("serves provider models from the preview backend", async () => {
    const backend = createPreviewBackend();
    await backend.invoke("provider_action", { request: { action: "choose", id: "cli:grok:a" } });
    assert.equal((await backend.invoke("model_context_limit", { model_id: "cli:grok:a" })).recommended_context, 32768);
    const setup = await backend.invoke("save_setup", { draft: { name: "A", model_id: "cli:grok:a" } });
    assert.equal(setup.max_tokens, 1024);
  });
});
