import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { createNotifications } from "../notifications.js";
import { SAFETY_COPY, SAFETY_HELP_LINK, createSafetyNotice, refusalText, safetyCopy, showRefusal } from "../safety.js";
import { parseAdvancedSettings } from "../settings-form.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function harness(backend, modal = true) {
  const nodes = {};
  const make = () => ({
    textContent: "", hidden: false, disabled: false, listeners: {},
    addEventListener(name, fn) { this.listeners[name] = fn; },
    setAttribute(name) { if (name === "open") this.open = true; },
    removeAttribute(name) { if (name === "open") this.open = false; },
    replaceChildren(...children) { this.children = children; },
  });
  const get = (id) => (nodes[id] ||= make());
  const box = get("safety-notice");
  if (modal) {
    box.showModal = () => { box.open = true; };
    box.close = () => { box.open = false; box.listeners.close(); };
  }
  const state = { language: "en-US", saved: null };
  const notice = createSafetyNotice({ getElementById: get, createElement: make }, backend, {
    language: () => state.language,
    saved: (settings) => { state.saved = settings; },
  });
  return { get, box, state, notice };
}

describe("safety notice", () => {
  test("stays open until acknowledged and stores the acknowledgement", async () => {
    const html = read("index.html");
    for (const id of ["safety-notice", "safety-title", "safety-intro", "safety-points", "safety-law", "safety-software", "safety-forks", "safety-safeguards", "safety-error", "safety-acknowledge"]) {
      assert.ok(html.includes(`id="${id}"`), id);
    }
    const backend = createPreviewBackend({ delayMs: 0 });
    const { get, box, state, notice } = harness(backend);
    notice.translate();
    assert.equal(notice.sync(await backend.invoke("get_settings")), true);
    assert.equal(box.open, true);
    assert.equal(get("safety-points").children.length, 4);
    assert.match(get("safety-law").textContent, /some deepfakes/);
    assert.match(get("safety-software").textContent, /includes no AI model weights/);
    assert.match(get("safety-forks").textContent, /does not control or endorse third-party forks/);
    let prevented = false;
    box.listeners.cancel({ preventDefault() { prevented = true; } });
    assert.ok(prevented);
    box.close();
    assert.equal(box.open, true);
    notice.sync({});
    state.language = "pt-BR";
    notice.translate();
    assert.equal(get("safety-acknowledge").textContent, SAFETY_COPY["pt-BR"].acknowledge);
    assert.match(get("safety-forks").textContent, /não controla nem endossa forks/);

    const first = notice.acknowledge();
    await notice.acknowledge();
    await first;
    assert.equal(box.open, false);
    assert.equal(notice.isOpen(), false);
    assert.equal(state.saved.safety_notice_ack, true);
    const stored = await backend.invoke("get_settings");
    assert.equal(stored.safety_notice_ack, true);
    assert.equal(notice.sync(stored), false);
    notice.sync({ safety_notice_ack: false });
    assert.equal(notice.sync(stored), false);
    assert.equal(box.open, false);
    assert.match(read("app.js"), /showSafetyNotice\(\);\n\s*await refreshLibrary\(\);/);
  });

  test("reports a failed save and works without modal dialogs", async () => {
    let failure = new Error("disk full");
    const backend = { invoke: async () => { throw failure; } };
    const { get, box, notice } = harness(backend, false);
    notice.sync({});
    assert.equal(box.open, true);
    await get("safety-acknowledge").listeners.click();
    assert.equal(get("safety-error").textContent, "disk full");
    assert.equal(get("safety-error").hidden, false);
    assert.equal(notice.isOpen(), true);
    failure = "offline";
    await notice.acknowledge();
    assert.equal(get("safety-error").textContent, "offline");
    notice.sync({ safety_notice_ack: true });
    assert.equal(box.open, false);
  });

  test("shows why an image was refused", () => {
    assert.equal(refusalText("other error", "en-US"), "");
    assert.equal(refusalText(null, "en-US"), "");
    const text = refusalText("Error: Image generation refused (minor_safety): not allowed.", "en-US");
    assert.equal(text, "Image not generated: not allowed.");
    assert.match(refusalText("Image generation refused (hats): sem chapéu", "pt-BR"), /^Imagem não gerada: sem chapéu$/);
    assert.equal(safetyCopy("fr"), SAFETY_COPY["en-US"]);
    const timers = [];
    const notices = createNotifications({ getElementById: () => null }, { setTimeout: (fn) => timers.push(fn), clearTimeout() {} });
    const open = () => {};
    showRefusal(notices, text, "en-US", open);
    notices.release("temporary-1");
    assert.deepEqual(notices.stack(), [text]);
    assert.equal(timers.length, 0);
    assert.equal(SAFETY_HELP_LINK, "storyloom://help/disclaimers/image-safety");
    assert.match(read("app.js"), /showRefusal\(/);
  });

  test("preview requires confirmation before allowing uncertain results", async () => {
    const api = createPreviewBackend({ delayMs: 0 });
    assert.equal((await api.invoke("get_settings")).block_uncertain, true);
    const settings = { block_uncertain: false };
    await assert.rejects(api.invoke("save_settings", { settings }), /Confirm/);
    await api.invoke("save_settings", { settings, confirmedProtections: ["block_uncertain"] });
    assert.equal((await api.invoke("get_settings")).block_uncertain, false);
    assert.throws(() => parseAdvancedSettings('{"block_uncertain":"false"}'));
  });

  test("keeps the repository liability notice in English", () => {
    const notice = read("../LIABILITY.md");
    assert.ok(notice.includes(SAFETY_COPY["en-US"].forks));
    assert.ok(!notice.includes(SAFETY_COPY["pt-BR"].forks));
    assert.equal(notice.match(/^# /gm)?.length, 1);
  });

  test("keeps safety rules out of advanced JSON and documents them in Help", async () => {
    assert.equal(parseAdvancedSettings('{"safety_notice_ack":true}').safety_notice_ack, true);
    for (const language of ["en-US", "pt-BR"]) {
      const disclaimers = read(`help/${language}/disclaimers.md`);
      assert.match(disclaimers, /\{#image-safety\}/);
      assert.match(disclaimers, /\{#first-launch\}/);
      for (const key of ["block_minor_profiles", "block_minor_images", "block_uncertain"]) {
        assert.ok(disclaimers.includes(key));
        assert.ok(read(`help/${language}/settings.md`).includes(key));
        assert.ok(read(`reference/${language}/advanced-settings.md`).includes(key));
      }
      assert.ok(disclaimers.includes(SAFETY_COPY[language].forks), language);
      assert.match(read(`help/${language}/settings.md`), /\{#image-safety-rules\}/);
      assert.match(read(`help/${language}/gallery.md`), /disclaimers\/image-safety/);
      assert.doesNotMatch(read(`help/${language}/model-setups.md`), /image_safety_enabled/);
    }
    const settings = await createPreviewBackend({ delayMs: 0 }).invoke("get_settings");
    for (const key of ["image_safety_enabled", "image_safety_rules", "reference_photo_rule"]) {
      assert.ok(!(key in settings), key);
      for (const language of ["en-US", "pt-BR"]) assert.ok(!read(`reference/${language}/advanced-settings.md`).includes(`| \`${key}\` |`), key);
    }
  });
});

import { providerConsent } from "../provider-consent.js";
import { stringsFor } from "../i18n.js";

test("provider permissions require a desktop decision per provider and purpose and can be revoked", async () => {
  for (const locale of ["en-US", "pt-BR"]) {
    const backend = createPreviewBackend();
    const copy = () => stringsFor(locale);
    const questions = [];
    let accepted = false;
    const permissions = providerConsent({ backend, copy, ask: async (text, buttons) => {
      questions.push(text);
      assert.equal(buttons.find(b => b.primary).value, false);
      return accepted;
    } });
    assert.equal(await permissions.approve("local:chat", "conversation"), true);
    assert.equal(questions.length, 0);
    const changes = () => permissions.changes({}, { assistant_model_id: "cli:grok:chat" });
    assert.equal(await changes(), false);
    assert.deepEqual(await backend.invoke("provider_consent", { request: { action: "list" } }), []);
    accepted = true;
    assert.equal(await changes(), true);
    assert.equal(await permissions.approve("cli:grok:other", "conversation"), true);
    assert.equal(questions.length, 2);
    for (const purpose of ["conversation", "image_recognition", "image_generation", "audio", "embedding", "guard"]) {
      assert.equal(await permissions.approve("api:openai:test", purpose), true);
      assert.ok(questions.at(-1).includes(copy().providerData[purpose]));
    }
    assert.equal(questions.length, 8);
    const make = () => ({ children: [], append(...items) { this.children.push(...items); }, setAttribute() {}, replaceChildren() { this.children = []; } });
    const target = { ...make(), ownerDocument: { createElement: make } };
    await permissions.render(target, assert.fail);
    assert.equal(target.children.length, 7);
    await target.children[0].children[1].onclick();
    assert.equal(target.children.length, 6);
    accepted = false;
    assert.equal(await changes(), false);
    assert.ok(read("help/" + locale + "/settings.md").includes("{#provider-permissions}"));
  }
});
