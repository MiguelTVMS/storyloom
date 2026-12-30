import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createBackend, createPreviewBackend } from "../backend.js";
import { previewProviders } from "../conversation-providers.js";
import { stringsFor } from "../i18n.js";
import { fillModelMenu, modelMenu } from "../model-picker.js";
import { priceText } from "../model-price.js";
import { MODEL_ACTIONS, labelModelActions, renderModelList, syncSetupCards } from "../model-layout.js";
import { SEARCH_CATEGORIES, createModelSearch, foundHit, hitKey, hubHit, typeSearchRequest } from "../model-search.js";
import { LISTED_MODEL_TOOLS, MODEL_TOOLS, MODEL_TYPES } from "../model-view.js";
import { previewSearch } from "../preview-search.js";
import { providerIcon, providerName, providerOf, registeredProviders, servingProviders } from "../provider-controls.js";
import { createProviders } from "../providers.js";
import {
  dropdownChoices, prepareChoice, renderSearchChoice, renderSearchProblems, renderSearchScope, resultAction, resultButton,
} from "../search-view.js";

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, dataset: {}, textContent: "", value: "", hidden: false });
    const classes = new Set();
    this.classList = { add: (name) => classes.add(name), remove: (name) => classes.delete(name), toggle: (name, on) => (on ? classes.add(name) : classes.delete(name)), has: (name) => classes.has(name) };
  }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  removeAttribute(name) { delete this.attributes[name]; }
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

const tick = () => new Promise((resolve) => setImmediate(resolve));
const en = stringsFor("en-US");

function page() {
  const roots = {};
  const get = (id) => {
    const inside = Object.values(roots).map((root) => root.find(id)).find(Boolean);
    if (inside) return inside;
    roots[id] ||= Object.assign(new Node("div"), { id });
    return roots[id];
  };
  const find = (id) => Object.values(roots).map((root) => root.find(id)).find(Boolean) || null;
  const document = { createElement: (tag) => new Node(tag), getElementById: find, activeElement: null };
  return { get, find, document };
}

async function screen(seed) {
  const ui = page();
  const preview = createPreviewBackend(seed);
  const hooks = { overrides: {}, timers: [], help: [], searched: [], answer: true, locale: "en-US", changes: 0, asked: [] };
  const backend = {
    async invoke(cmd, args) {
      const override = hooks.overrides[args.request.action];
      return override ? override(args.request) : preview.invoke(cmd, args);
    },
  };
  const providers = createProviders({
    document: ui.document, get: ui.get, backend,
    copy: () => stringsFor(hooks.locale), locale: () => hooks.locale,
    confirm: async (text, kind) => { hooks.question = text; hooks.asked.push(kind); return hooks.answer; },
    onChange: () => { hooks.changes += 1; },
    onRunners: () => { hooks.runners = true; },
    onNetwork: () => { hooks.network = true; },
    onHelp: (topic, section) => hooks.help.push(`${topic}#${section}`),
    onSearch: (id, types) => hooks.searched.push([id, types]),
    later: (task) => hooks.timers.push(task),
  });
  await providers.refresh();
  const change = async (id, value, event = "change") => {
    const node = ui.get(id);
    if (typeof value === "boolean") node.checked = value;
    else node.value = value;
    await node.listeners[event]();
    await tick();
  };
  const type = (id, value) => change(id, value, "input");
  const press = async (id) => { await ui.get(id).click(); await tick(); };
  const run = async () => { await hooks.timers.shift()(); await tick(); };
  const add = async (id) => { await change("provider-add", id); await press("provider-add-button"); };
  return { ...ui, providers, hooks, change, type, press, run, add, preview };
}

describe("providers screen", () => {
  test("names and filters registered providers", () => {
    assert.deepEqual(registeredProviders(null), []);
    const view = { registered: [{ id: "local", enabled: true, types: ["audio"] }, { id: "groq", enabled: false, types: ["audio"] }] };
    assert.deepEqual(servingProviders(view, "audio").map((item) => item.id), ["local"]);
    assert.equal(providerOf("api:groq:x"), "groq");
    assert.equal(providerOf("remote:a:b"), "network");
    assert.equal(providerOf("a"), "local");
    assert.equal(providerName({ id: "network" }, "pt-BR"), "Rede local");
    assert.equal(providerIcon("network"), "hardware");
    assert.equal(providerName({ id: "local" }, "en-US"), "Local");
    assert.equal(providerName({ id: "custom" }, "en-US"), "Custom OpenAI-compatible");
    assert.equal(providerName({ id: "groq", name: "Groq", label: "Fast" }, "en-US"), "Fast");
    assert.deepEqual(["local", "cli", "api"].map(providerIcon), ["hardware", "tools", "link"]);
  });

  test("keeps each provider's own settings", async () => {
    const p = await screen();
    assert.equal(p.providers.current(), "local");
    assert.equal(p.get("provider-detail").hidden, false);
    assert.equal(p.get("provider-item-local").attributes["aria-pressed"], "true");
    assert.equal(p.get("local-provider").hidden, false);
    assert.equal(p.get("provider-auth-group").hidden, true);
    assert.equal(p.get("provider-remove").hidden, true);
    assert.match(p.get("provider-list").text(), /This computer/);
    await p.change("provider-label", "Desk");
    assert.equal(p.get("provider-name").textContent, "Desk");
    await p.press("provider-type-audio");
    assert.equal(p.get("provider-type-audio").attributes["aria-pressed"], "false");
    await p.press("provider-type-audio");
    assert.equal(p.get("provider-type-audio").attributes["aria-pressed"], "true");
    await p.change("provider-enabled", false);
    assert.match(p.get("provider-list").text(), /Off/);
    assert.equal(p.get("provider-search").disabled, true);
    await p.change("provider-enabled", true);
    await p.press("provider-search");
    assert.deepEqual(p.hooks.searched[0], ["local", MODEL_TYPES]);
    await p.press("provider-enabled-help");
    assert.deepEqual(p.hooks.help, ["models#provider-settings"]);
    assert.equal(await p.providers.pick("nope"), false);

    await p.add("venice");
    assert.equal(p.providers.current(), "venice");
    assert.equal(p.get("provider-item-local").attributes["aria-pressed"], "false");
    assert.equal(p.get("provider-item-venice").attributes["aria-pressed"], "true");
    assert.equal(p.get("local-provider").hidden, true);
    await p.change("provider-venice-prompt", true);
    assert.equal(p.get("provider-venice-prompt").checked, true);
    await p.press("provider-item-local");
    assert.equal(p.providers.current(), "local");
    await p.press("provider-item-venice");
    p.hooks.answer = false;
    await p.press("provider-remove");
    assert.equal(p.providers.current(), "venice");
    p.hooks.answer = true;
    await p.press("provider-remove");
    assert.equal(p.providers.current(), "local");
    assert.deepEqual(p.hooks.asked, ["remove", "remove"]);
    await p.press("provider-item-local");
    assert.equal(p.get("provider-detail").hidden, false);

    p.document.activeElement = { id: "provider-label" };
    p.hooks.locale = "pt-BR";
    p.providers.translate();
    p.providers.translate();
    assert.ok(p.get("provider-label").focused);
    assert.equal(p.get("provider-remove").title, "Remover provedor");
    await p.providers.refresh(true);
    p.hooks.overrides.status = async () => { throw new Error("down"); };
    await p.providers.refresh();
    assert.equal(p.get("provider-status").hidden, false);
  });

  test("starts a new install with no providers and adds Local on request", async () => {
    const fresh = createBackend({ location: { search: "?fresh=1" } });
    assert.deepEqual((await fresh.invoke("provider_action", { request: { action: "status" } })).registered, []);
    const p = await screen({ fresh: true });
    assert.equal(p.providers.current(), "");
    assert.equal(p.get("provider-empty").hidden, false);
    assert.equal(p.get("provider-detail").hidden, true);
    assert.equal(p.get("local-provider").hidden, true);
    assert.equal(p.get("provider-add").value, "");
    assert.equal(p.get("provider-add-button").disabled, true);
    await p.change("provider-add", "local");
    assert.equal(p.get("provider-add-note").textContent, en.addLocalNote);
    p.hooks.overrides.register = async (request) => ({ ...(await p.preview.invoke("provider_action", { request })), local_runners: { installing: true, errors: [] } });
    await p.press("provider-add-button");
    assert.equal(p.providers.current(), "local");
    assert.equal(p.get("provider-empty").hidden, true);
    assert.equal(p.get("local-runners").textContent, en.localRunnersInstalling);
    const view = p.providers.view();
    p.hooks.overrides.status = async () => view;
    await p.run();
    p.hooks.overrides.status = async () => ({ ...view, local_runners: { installing: false, errors: ["mlx: offline"] } });
    await p.run();
    assert.ok(p.hooks.runners);
    assert.match(p.get("local-runners").textContent, /mlx: offline/);
    p.hooks.overrides.status = async () => view;
    await p.providers.refresh();
    p.hooks.overrides.status = async () => { throw new Error("down"); };
    await p.run();
    assert.equal(p.get("provider-status").textContent, "down");
  });

  test("signs in once without keeping the secret on the page", async () => {
    const p = await screen();
    await p.add("openai");
    await p.press("conversation-sign-in");
    assert.match(p.get("provider-status").textContent, /missing/);
    await p.change("conversation-method", "environment");
    await p.press("conversation-sign-in");
    assert.match(p.get("provider-status").textContent, /OPENAI_API_KEY/);
    await p.press("conversation-method-help");
    await p.add("venice");
    await p.type("conversation-field-api_key", "super-secret");
    assert.equal(p.get("conversation-field-api_key").type, "password");
    await p.get("conversation-field-api_key").listeners.keydown({ key: "a" });
    await p.get("conversation-field-api_key").listeners.keydown({ key: "Enter" });
    await tick();
    assert.equal(p.find("conversation-field-api_key"), null);
    assert.match(p.get("provider-list").text(), /Signed in/);
    p.hooks.answer = false;
    await p.press("conversation-sign-out");
    assert.ok(p.find("conversation-sign-out"));
    p.hooks.answer = true;
    const view = p.providers.view();
    p.hooks.overrides.disconnect = async () => ({ ...view, revoked: false });
    await p.press("conversation-sign-out");
    assert.match(p.get("provider-status").textContent, /Signed out here/);
    delete p.hooks.overrides.disconnect;
    await p.press("conversation-sign-out");
    assert.ok(p.find("conversation-sign-in"));
    p.hooks.overrides.remove = async () => ({ ...view, revoked: false });
    await p.press("provider-remove");
    assert.match(p.get("provider-status").textContent, /Signed out here/);
  });

  test("follows browser sign-ins and custom addresses", async () => {
    const p = await screen();
    await p.add("huggingface");
    await p.change("conversation-method", "device");
    await p.type("conversation-field-client_id", "client");
    await p.press("conversation-sign-in");
    assert.equal(p.get("provider-auth-group").hidden, false);
    assert.match(p.get("provider-auth").text(), /ABCD-1234/);
    await p.press("conversation-cancel-login");
    await p.run();
    await p.type("conversation-field-client_id", "client");
    await p.change("conversation-method", "device");
    await p.press("conversation-sign-in");
    await p.run();
    await p.run();
    await p.run();
    assert.ok(p.find("conversation-sign-out"));

    await p.add("custom");
    await p.change("conversation-method", "oauth");
    await p.type("conversation-address", "https://example.com/v1");
    for (const field of ["authorize_url", "token_url", "client_id"]) await p.type(`conversation-field-${field}`, "https://x.test");
    await p.press("conversation-sign-in");
    p.hooks.overrides.status = async () => { throw new Error("offline"); };
    await p.run();
    assert.equal(p.get("provider-status").textContent, "offline");
    const view = p.providers.view();
    p.hooks.overrides.status = async () => ({ ...view, login: { provider: "custom", waiting: false, code: "", error: "refused" } });
    await p.providers.refresh();
    assert.equal(p.get("conversation-login-error").textContent, "refused");
  });

  test("checks and signs in to command-line tools", async () => {
    const p = await screen();
    await p.add("codex");
    assert.match(p.get("provider-auth").text(), /Sign in to Codex/);
    await p.press("conversation-tool-login");
    assert.match(p.get("provider-auth").text(), /Finish signing in to Codex/);
    await p.run();
    assert.equal(p.find("conversation-tool-login"), null);
    await p.add("grok");
    assert.match(p.get("provider-auth").text(), /Agent Client Protocol/);
    await p.providers.pick("grok");

    const out = [{ id: "grok", name: "Grok Build", acp: true, found: true, logged_in: false, login_command: "grok login" }];
    p.hooks.overrides.clis = async () => out;
    await p.press("provider-tool-refresh");
    await p.press("conversation-tool-login");
    await p.press("conversation-tool-login");
    for (let index = 0; index < 61; index += 1) await p.run();
    assert.match(p.get("provider-auth").text(), /Sign in to Grok Build/);
    p.hooks.overrides.clis = async () => [{ ...out[0], found: false }];
    await p.press("provider-tool-refresh");
    assert.match(p.get("provider-auth").text(), /not installed/);
    p.hooks.overrides.clis = async () => { throw new Error("no tools"); };
    await p.press("provider-tool-refresh");
    assert.equal(p.get("provider-status").textContent, "no tools");
    assert.match(p.get("provider-list").text(), /Command-line tool/);
  });

  test("ignores a second sign-in while one runs and uses real timers by default", async () => {
    const p = await screen();
    await p.add("openai");
    let release;
    const held = new Promise((resolve) => { release = resolve; });
    let calls = 0;
    p.hooks.overrides.connect = async () => { calls += 1; return held; };
    const first = p.get("conversation-field-api_key").listeners.keydown({ key: "Enter" });
    await p.get("conversation-sign-in").click();
    await p.get("provider-add-button").click();
    release(p.providers.view());
    await first;
    assert.equal(calls, 1);
    const ui = page();
    const other = createProviders({
      document: ui.document, get: ui.get,
      backend: { invoke: async () => ({ ...previewProviders({}, { action: "status" }), login: { provider: "openai", waiting: true } }) },
      copy: () => en, locale: () => "en-US",
    });
    const real = globalThis.setTimeout;
    let scheduled = 0;
    globalThis.setTimeout = () => { scheduled += 1; };
    await other.refresh();
    await other.refresh();
    globalThis.setTimeout = real;
    assert.equal(scheduled, 1);
  });
});

describe("models layout", () => {
  test("lists every model type and tool in one panel", () => {
    const html = renderedPage();
    const detail = html.slice(html.indexOf('id="provider-detail"'), html.indexOf('id="downloads-panel"'));
    const panel = html.slice(html.indexOf('id="providers-panel"'), html.indexOf('id="downloads-panel"'));
    assert.equal(panel.match(/setup-card/g).length, 1);
    assert.match(panel, /<section class="setup-card" aria-labelledby="provider-list-heading">/);
    assert.match(detail, /id="provider-name"[\s\S]*id="provider-settings-group" class="group"[\s\S]*id="provider-settings"[\s\S]*id="provider-auth-group" class="group"[\s\S]*<div id="local-provider"[\s\S]*id="local-runtime"[\s\S]*id="local-runners"[\s\S]*id="device"[\s\S]*id="local-defaults"[\s\S]*id="network-provider"[\s\S]*<\/section>\s*<\/section>\s*<\/div>\s*<\/div>/);
    const rail = html.slice(html.indexOf('id="model-rail"'), html.indexOf('id="model-panel"'));
    assert.equal(rail.match(/<nav /g).length, 1);
    assert.doesNotMatch(rail, /<table|modelTools/);
    for (const tool of LISTED_MODEL_TOOLS) assert.ok(rail.includes(`id="open-${tool}"`), tool);
    assert.ok(!rail.includes('id="open-search"'));

    const ui = page();
    const picked = [];
    const show = (values) => renderModelList(ui.document, ui.get, { panel: "model", mode: "setup", type: "audio", searchType: "", copy: en, onType: (type) => picked.push(type), ...values });
    show();
    const list = ui.get("models");
    assert.deepEqual(list.children.map((node) => node.dataset.modelType), MODEL_TYPES);
    const first = list.children[0];
    assert.equal(ui.get("model-type-audio").attributes["aria-current"], "true");
    assert.equal(ui.get("open-search").hidden, false);
    first.click();
    assert.deepEqual(picked, ["conversation"]);
    show({ panel: "search", searchType: "guard" });
    assert.equal(list.children[0], first);
    assert.equal(ui.get("model-type-guard").attributes["aria-current"], "true");
    assert.equal(ui.get("search-panel").hidden, false);
    assert.equal(ui.get("open-search").hidden, true);
    show({ panel: "providers" });
    assert.equal(ui.get("open-providers").attributes["aria-current"], "true");
    assert.equal(ui.get("model-type-guard").attributes["aria-current"], undefined);
    for (const tool of MODEL_TOOLS) assert.equal(ui.get(`${tool}-panel`).hidden, tool !== "providers");
  });

  test("labels icon actions and hides empty cards", () => {
    const ui = page();
    labelModelActions(ui.get, en);
    for (const [id, , label] of MODEL_ACTIONS) assert.equal(ui.get(id).attributes["aria-label"], en[label]);
    syncSetupCards(ui.get);
    assert.equal(ui.get("setup-duties").hidden, false);
    for (const id of ["setup-tasks", "setup-recognition", "setup-compression-field", "setup-gpu-field"]) ui.get(id).hidden = true;
    syncSetupCards(ui.get);
    assert.equal(ui.get("setup-duties").hidden, true);
    assert.equal(ui.get("setup-gpu-rows").hidden, true);
  });
});

describe("scoped model search", () => {
  async function backendWithVenice() {
    const backend = createPreviewBackend();
    await backend.invoke("provider_action", { request: { action: "connect", provider: "venice", method: "api_key", fields: { api_key: "k" } } });
    return backend;
  }

  test("searches every provider for one type", async () => {
    const backend = await backendWithVenice();
    const events = [];
    const search = createModelSearch({
      backend,
      onStart: (command) => events.push(command), onResults() {}, onError: (error) => events.push(error),
      onSelect() {}, onDetail: () => events.push("detail"), onDetailError: (error) => events.push(error),
    });
    await search.run({ type: "image_recognition" });
    assert.equal(events[0], "recommend_models");
    assert.equal(search.state.category, SEARCH_CATEGORIES.image_recognition);
    assert.deepEqual(search.state.providers.map((item) => item.id), ["local", "venice"]);
    const hosted = search.state.hits.find((hit) => hit.found.hosted);
    assert.equal(hitKey(hosted), "api:venice:story-large");
    assert.equal(hubHit(hosted), false);
    await search.select(hitKey(hosted));
    assert.equal(search.state.choice.id, "api:venice:story-large");
    assert.equal(events.at(-1), "detail");
    assert.ok(search.state.hits.some((hit) => hit.found.reason === "no_vision"));

    await search.run({ type: "conversation", query: "tiny" });
    assert.equal(events.at(-1), "search_models");
    assert.equal(search.state.choice, null);
    const hub = search.state.hits.find(hubHit);
    assert.equal(hitKey(hub), "example/tiny-gguf");
    await search.select(hitKey(hub));
    assert.equal(search.state.detail.repo, "example/tiny-gguf");

    await search.run({ type: "conversation", provider: "venice", query: "story" });
    assert.deepEqual(search.state.hits.map(hitKey), ["api:venice:story-large"]);
    await search.run({ type: "guard", provider: "venice" });
    assert.match(events.at(-1), /not available/);
    assert.deepEqual(typeSearchRequest({ type: "guard" }).args.request, { type: "guard", query: "", provider: "", format: "", sort: "recommended" });
  });

  test("previews each kind of result", async () => {
    const backend = createPreviewBackend();
    const invoke = (command, values) => backend.invoke(command, values);
    const state = {};
    previewProviders(state, { action: "register", provider: "groq" });
    previewProviders(state, { action: "register", provider: "grok" });
    const found = await previewSearch(state, { type: "conversation", format: "gguf" }, invoke);
    assert.equal(found.problems[0].provider, "groq");
    assert.ok(found.results.some((item) => item.provider === "grok"));
    const option = found.results.find((item) => item.option);
    state.optionModels = [option.id];
    const again = await previewSearch(state, { type: "conversation", provider: "local" }, invoke);
    assert.equal(again.results.find((item) => item.id === option.id).action, "use");
    const audio = await previewSearch(state, { type: "audio" }, invoke);
    assert.ok(audio.results.every((item) => item.option));
    const guard = await previewSearch(state, { type: "guard" }, async () => [{ repo: "x/guard", name: "guard", description: "" }]);
    assert.equal(guard.results.at(-1).reason, "listed_only");
    await assert.rejects(previewSearch(state, { type: "other" }, invoke));
  });

  test("shows the provider and what each result does", async () => {
    const backend = await backendWithVenice();
    const ui = page();
    const answer = await backend.invoke("search_type_models", { request: { type: "image_recognition" } });
    const chat = await backend.invoke("search_type_models", { request: { type: "conversation" } });
    const option = chat.results.find((item) => item.option);
    const hub = chat.results.find((item) => item.hit);
    const hosted = chat.results.find((item) => item.hosted);
    const blind = answer.results.find((item) => !item.compatible);
    assert.equal(resultAction(option, en, "en-US"), en.searchDownloadLocal);
    assert.equal(resultAction({ ...option, action: "use" }, en, "en-US"), en.searchUseInstalled);
    assert.equal(resultAction(hosted, en, "en-US"), "Use a hosted model from Venice");
    assert.equal(resultAction(blind, en, "en-US"), en.searchNoVision);
    assert.equal(resultAction({ ...blind, reason: "too_large" }, en, "en-US"), en.searchTooLarge);
    assert.equal(resultAction({ ...blind, reason: "listed_only" }, en, "en-US"), en.searchListedOnly);

    const chosen = [];
    const card = (hit, selected = "") => resultButton(ui.document, hit, { selected, copy: en, locale: "en-US", onSelect: (key) => chosen.push(key) });
    const local = card(foundHit(hub), hub.id);
    assert.match(local.className, /active/);
    assert.equal(local.dataset.repo, hub.hit.repo);
    assert.match(local.text(), /Local/);
    local.click();
    assert.deepEqual(chosen, [hub.id]);
    assert.match(card(foundHit(option)).text(), /Comfortable/);
    assert.match(card(foundHit(hosted)).text(), /Venice/);
    assert.match(card(foundHit({ ...hosted, hosted: { ...hosted.hosted, context: null, vision: false } })).text(), /Venice/);
    assert.match(card(foundHit(blind)).className, /incompatible/);
    assert.equal(card({ repo: "a/b" }).dataset.result, "a/b");

    renderSearchScope(ui.document, ui.get, { type: "conversation", provider: "venice", providers: chat.providers, copy: en, locale: "en-US" });
    assert.equal(ui.get("search-label").textContent, "Search Conversation models");
    assert.equal(ui.get("search-scope").textContent, "Searching Venice");
    assert.equal(ui.get("search-format").hidden, true);
    renderSearchScope(ui.document, ui.get, { type: "audio", provider: "gone", providers: [], copy: en, locale: "en-US" });
    assert.equal(ui.get("search-provider").value, "");
    assert.match(ui.get("search-scope").textContent, /None of your providers/);
    renderSearchScope(ui.document, ui.get, { type: "", provider: "", providers: [], copy: en, locale: "en-US" });
    assert.equal(ui.get("search-label").textContent, en.searchLabel);
    assert.equal(ui.get("search-provider").hidden, true);

    renderSearchProblems(ui.document, ui.get, [{ provider: "groq", provider_name: "Groq", message: "offline" }], en, "en-US");
    assert.match(ui.get("search-problems").text(), /Groq could not be searched: offline/);
    renderSearchProblems(ui.document, ui.get, [], en, "en-US");
    assert.equal(ui.get("search-problems").hidden, true);

    renderSearchChoice(ui.get, hosted, en, "en-US", ui);
    assert.equal(ui.get("search-use").title, en.searchUse);
    assert.equal(ui.get("search-choice-provider").textContent, "Venice");
    renderSearchChoice(ui.get, option, en, "en-US", ui);
    assert.equal(ui.get("search-use").title, en.download);
    renderSearchChoice(ui.get, { ...blind, description: "" }, en, "en-US", ui);
    assert.equal(ui.get("search-use").hidden, true);
    renderSearchChoice(ui.get, null, en, "en-US");
    assert.equal(ui.get("search-choice").hidden, true);

    assert.equal(await prepareChoice(backend, option), option.id);
    assert.equal(await prepareChoice(backend, hosted), hosted.id);
    const plain = chat.results.find((item) => item.hosted && !item.hosted.context);
    assert.equal(await prepareChoice(backend, plain), plain.id);
    const models = [{ spec: { id: "a" } }, { spec: { id: "api:x:b" } }, { spec: { id: "api:x:c" } }];
    assert.deepEqual(dropdownChoices(models, "api:x:b").map((item) => item.spec.id), ["a", "api:x:b"]);
  });

  test("holds the Local network controls on its provider", async () => {
    const p = await screen();
    assert.equal(p.get("network-provider").hidden, true);
    await p.change("provider-add", "network");
    assert.equal(p.get("provider-add-note").textContent, en.addNetworkNote);
    await p.press("provider-add-button");
    assert.equal(p.get("network-provider").hidden, false);
    assert.equal(p.get("local-provider").hidden, true);
    assert.ok(p.hooks.network);
    assert.match(p.get("provider-item-network").text(), /Local network only/);
    const search = () => p.preview.invoke("search_type_models", { request: { type: "image_generation", provider: "network" } });
    assert.equal((await search()).problems[0].message, "turn on model sharing first");
    const share = (action, values = {}) => p.preview.invoke("network_action", { request: { action, ...values } });
    await share("enable", { enabled: true });
    await share("allow", { id: "studio" });
    await share("confirm", { id: "studio" });
    const [found] = (await search()).results;
    assert.equal(found.id, "remote:studio:mock-image");
    assert.equal(resultAction(found, en, "en-US"), "Use a model on Studio over the local network");
    assert.match(resultButton(p.document, foundHit(found), { copy: en, locale: "en-US", onSelect() {} }).text(), /Local network/);
    assert.equal(await prepareChoice(p.preview, found), found.id);
    await p.press("provider-remove");
    assert.match(p.hooks.question, /model sharing off/);
    assert.equal((await share("read")).enabled, false);
    await p.providers.refresh();
    assert.ok(!registeredProviders(p.providers.view()).some((item) => item.id === "network"));
    await share("enable", { enabled: true });
    await p.providers.refresh();
    assert.ok(registeredProviders(p.providers.view()).some((item) => item.id === "network"));
    const adopted = previewProviders({ network: { enabled: true } }, { action: "status" });
    assert.ok(adopted.registered.some((item) => item.id === "network"));
  });

  test("lists only local models in the Local dropdown", () => {
    const make = (tag) => new Node(tag);
    const choice = make("select");
    const models = ["a", "api:openrouter:guard", "remote:studio:b"].map((id) => ({ spec: { id, name: id, filename: "x" } }));
    const menu = modelMenu(models, en, (model) => model.spec.name);
    fillModelMenu(choice, make, menu, "api:openrouter:guard", { local: true, placeholder: "Choose a model" });
    assert.equal(choice.value, "");
    assert.equal(choice.children[0].textContent, "Choose a model");
    assert.deepEqual(choice.children.slice(1).flatMap((group) => group.children.map((item) => item.value)), ["a"]);
    fillModelMenu(choice, make, menu, "a", { local: true, placeholder: "Choose a model" });
    assert.equal(choice.value, "a");
    assert.equal(choice.children.length, 1);
  });

  test("shows OpenRouter prices", async () => {
    const backend = createPreviewBackend();
    await backend.invoke("provider_action", { request: { action: "connect", provider: "openrouter", method: "api_key", fields: { api_key: "k" } } });
    const ui = page();
    for (const type of MODEL_TYPES) {
      const answer = await backend.invoke("search_type_models", { request: { type, provider: "openrouter" } });
      const found = answer.results[0];
      const price = priceText(found.hosted.price, "en-US");
      assert.match(price, /\$/);
      assert.ok(resultButton(ui.document, foundHit(found), { copy: en, locale: "en-US", onSelect() {} }).text().includes(price));
      renderSearchChoice(ui.get, found, en, "en-US", ui);
      assert.equal(ui.get("search-choice-price").textContent, price);
      assert.equal(ui.get("search-choice-price").hidden, false);
    }
    const listed = await backend.invoke("provider_action", { request: { action: "models", provider: "openrouter" } });
    assert.deepEqual(listed.map((model) => priceText(model.price, "en-US")), ["$0.50 input / $2.00 output per million tokens", "Free", "Price varies"]);
    assert.equal(priceText(null, "en-US"), "");
    assert.equal(priceText({ from: true, charges: [{ kind: "image", unit: "image", usd: 0.014 }, { kind: "odd", unit: "image", usd: 1 }] }, "en-US"), "From $0.014 per image");
    assert.equal(priceText({ from: true }, "en-US"), "");
    assert.equal(priceText({ free: true }, "pt-BR"), "Grátis");
  });
});
