import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import {
  IMAGE_DEFAULTS, MEDIA_FIELDS, inspectImageLayout, audioKind, mfluxImage, audioVoices, createMediaSettings, recognitionSampling,
  savedAudio, savedImage, shownImage, storedImage, typeChoice, typeControls, typeModel,
} from "../model-settings.js";
import { formatLabel, modelMatchesType } from "../model-view.js";

const model = (id, format, installed = true, files) => ({ spec: { id, name: id, format, files }, installed });

function form(backend) {
  const nodes = {};
  const get = (id) => (nodes[id] ||= {
    value: "", hidden: false, textContent: "", children: [], listeners: {},
    addEventListener(name, fn) { this.listeners[name] = fn; },
    replaceChildren(...children) { this.children = children; },
  });
  const control = createMediaSettings({ get, make: () => ({}), backend, copy: () => stringsFor("en-US", "en-US") });
  return { get, control };
}

describe("model settings by type", () => {
  test("hides local controls for hosted media models", async () => {
    const { get, control } = form({ invoke: () => { throw new Error("no layout"); } });
    const image = model("api:openrouter:draw", "image");
    assert.equal(typeControls("image_generation", image).setup, false);
    await control.show("image_generation", image, {});
    assert.ok(get("media-steps-row").hidden && get("media-seed-row").hidden && get("media-cfg-row").hidden);
    const voice = model("api:groq:speak", "audio");
    assert.equal(audioKind(voice), "hosted");
    await control.show("audio", voice, {});
    assert.ok(get("media-voice-row").hidden);
  });


  test("shows only the controls each type uses", () => {
    const chat = model("tool-chat", "gguf");
    const conversation = typeControls("conversation", chat);
    assert.ok(conversation.context && conversation.sampling && conversation.filtering && conversation.summarization && conversation.memory && conversation.history && conversation.thinking);
    const recognition = typeControls("image_recognition", chat);
    assert.ok(recognition.sampling && recognition.gpu);
    assert.ok(!recognition.context && !recognition.filtering && !recognition.summarization && !recognition.thinking);
    assert.ok(typeControls("image_generation").image && !typeControls("image_generation").sampling);
    assert.ok(typeControls("audio").audio && !typeControls("audio").setup && !typeControls("audio").gpu);
    assert.ok(typeControls("embedding").embedding && typeControls("embedding").save);
    assert.equal(modelMatchesType(model("whisper", "gguf"), "audio"), false);
    assert.equal(modelMatchesType(model("mock-audio", "audio"), "audio"), true);
    assert.equal(formatLabel("embedding", stringsFor("pt-BR", "en-US")), "Modelo de embeddings");

    const html = renderedPage();
    assert.doesNotMatch(html, /id="setup-embedding"/);
    assert.doesNotMatch(html, /id="media-(style|frequency)/);
    for (const id of ["settings-art-style", "profile-art-style", "settings-media", "persona-media", "chat-media"]) assert.match(html, new RegExp(`id="${id}"`));
    for (const name of MEDIA_FIELDS) {
      for (const id of [`media-${name}`, `media-${name}-slider`, `media-${name}-default`, `media-${name}-label`]) assert.match(html, new RegExp(`id="${id}"`));
    }
  });

  test("chooses the model for a type", () => {
    const mock = model("mock-audio", "audio");
    const kokoro = model("kokoro-82m-4bit", "audio");
    const other = model("other", "audio");
    assert.equal(typeModel([other, mock, kokoro], {}, "audio"), kokoro);
    assert.equal(typeModel([other, mock], {}, "audio"), mock);
    assert.equal(typeModel([other], {}, "audio"), other);
    assert.equal(typeModel([other, mock], { audio_model_id: "other" }, "audio"), other);
    const remote = model("remote:a:b", "image");
    assert.equal(typeModel([model("x", "image", false), remote], {}, "image_generation"), remote);
    const missing = model("x", "image", false);
    assert.equal(typeModel([missing], {}, "image_generation"), missing);
    assert.equal(typeModel([], {}, "embedding"), null);
    assert.deepEqual(typeChoice("audio", "a", "s"), { audio_model_id: "a" });
    assert.deepEqual(typeChoice("conversation", null, null), { conversation_model_id: "", conversation_setup_id: "" });
  });

  test("keeps customized recognition sampling", () => {
    assert.deepEqual(recognitionSampling(null, { temperature: 0.3, max_tokens: 200 }), { temperature: 0.3, max_tokens: 200 });
    assert.deepEqual(recognitionSampling({ temperature: 1.2, max_tokens: 32 }, { temperature: 0.3 }), { temperature: 1.2, max_tokens: 32 });
    assert.deepEqual(recognitionSampling({}, null), { temperature: 0.7, max_tokens: 64 });
  });

  test("keeps adaptive image defaults and custom values", () => {
    assert.deepEqual(storedImage(null), IMAGE_DEFAULTS);
    const recommended = { steps: 30, cfg: 6, width: 768, height: 768 };
    const settings = { image_steps: 4, image_cfg: 1, image_width: 512, image_height: 512 };
    const state = shownImage(settings, { recommended, effective: recommended });
    assert.deepEqual(savedImage(state, recommended), settings);
    assert.deepEqual(savedImage(state, { ...recommended, steps: "20" }), { ...settings, image_steps: 20, image_cfg: 6 });
    assert.deepEqual(savedImage(state, { ...recommended, cfg: "" }), settings);
    assert.deepEqual(savedImage(state, { ...recommended, width: "10" }), { ...settings, image_width: 64, image_height: 768 });

    const custom = { ...settings, image_steps: 200, image_cfg: 1.2345 };
    const kept = shownImage(custom, null);
    assert.equal(kept.recommended, null);
    assert.deepEqual(savedImage(kept, kept.shown), custom);
    assert.equal(savedImage(kept, { ...kept.shown, cfg: "2" }).image_cfg, 2);

    const pinned = shownImage({ ...settings, image_steps: 8, image_cfg: 2 }, { recommended, effective: { ...recommended, steps: 8, cfg: 2 } });
    assert.equal(savedImage(pinned, recommended).image_steps, 30);
    pinned.reset = true;
    assert.deepEqual(savedImage(pinned, recommended), settings);
    const partial = { ...state, reset: true };
    assert.equal(savedImage(partial, { ...recommended, steps: 9 }).image_steps, 9);
  });

  test("reads the audio values", () => {
    assert.deepEqual(audioVoices(model("k", "audio", true, ["config.json", "voices/pf_dora.safetensors", "voices/am_adam.pt"]), ""), ["pf_dora", "am_adam", "af_heart"]);
    assert.deepEqual(audioVoices(null, "af_heart"), ["af_heart"]);
    assert.deepEqual(savedAudio({}), { audio_voice: "af_heart", audio_speed: 1 });
    assert.deepEqual(savedAudio({ voice: "pf_dora", speed: "5" }, 1), { audio_voice: "pf_dora", audio_speed: 2 });
    assert.equal(savedAudio({ speed: "3" }, 3).audio_speed, 3);
  });

  test("binds the image controls", async () => {
    const backend = createPreviewBackend();
    const { get, control } = form(backend);
    const settings = await backend.invoke("get_settings");
    const image = model("mock-image", "image");
    await control.show("image_generation", image, settings);
    assert.equal(get("media-steps").value, 20);
    assert.equal(get("media-steps-default").textContent, "Default 20");
    get("media-steps").value = "12";
    get("media-steps").listeners.input();
    assert.equal(get("media-steps-slider").value, "12");
    get("media-cfg-slider").value = "5";
    get("media-cfg-slider").listeners.input();
    await control.show("image_generation", image, settings);
    assert.equal(get("media-cfg").value, "5");
    assert.equal(control.changes("image_generation").image_steps, 12);
    get("media-reset").listeners.click();
    assert.equal(control.changes("image_generation").image_steps, 4);
    get("media-seed").value = "-1";
    assert.equal(control.changes("image_generation").image_seed, -1);
    get("media-seed").value = "";
    assert.deepEqual(Object.keys(control.changes("image_generation")).sort(), ["image_cfg", "image_height", "image_seed", "image_steps", "image_width"]);
    assert.equal(control.changes("image_generation").image_seed, 42);

    await control.show("image_generation", model("remote:a:b", "image"), {});
    assert.equal(get("media-reset").hidden, true);
    get("media-reset").listeners.click();
    assert.equal(get("media-seed").value, 42);
    await control.show("conversation", image, settings);
    assert.deepEqual(control.changes("conversation"), {});
  });

  test("ignores late or failed layouts", async () => {
    const waiting = [];
    const backend = { invoke: () => new Promise((resolve, reject) => waiting.push({ resolve, reject })) };
    const { get, control } = form(backend);
    const layout = { recommended: IMAGE_DEFAULTS, effective: { ...IMAGE_DEFAULTS, steps: 30 } };
    const first = control.show("image_generation", model("a", "image"), {});
    const second = control.show("image_generation", model("b", "image"), {});
    waiting[0].resolve(layout);
    await first;
    assert.equal(get("media-steps").value, 4);
    get("media-width").value = "700";
    waiting[1].resolve(layout);
    await second;
    assert.equal(get("media-width").value, "700");
    const third = control.show("image_generation", model("c", "image"), {});
    waiting[2].reject(new Error("missing"));
    await third;
    assert.equal(get("media-steps").value, 4);
  });

  test("binds the audio controls", async () => {
    const { get, control } = form(createPreviewBackend());
    await control.show("audio", model("mock-audio", "audio"), {});
    assert.equal(get("media-voice").value, "af_heart");
    assert.deepEqual(get("media-voices").children.map((child) => child.value), ["af_heart"]);
    get("media-speed").value = "1.5";
    assert.deepEqual(control.changes("audio"), { audio_voice: "af_heart", audio_speed: 1.5, speech_language: "auto" });
    await control.show("audio", null, { audio_voice: "pf_dora", audio_speed: 0.8 });
    assert.equal(get("media-speed").value, 0.8);
  });

  test("adapts media controls to each model", async () => {
    const { get, control } = form(createPreviewBackend());
    const qwen = model("qwen3-tts-0.6b-customvoice-8bit", "audio");
    const chatterbox = model("chatterbox-multilingual-q8", "audio", true, ["chatterbox-Q8_0.gguf"]);
    assert.equal(typeModel([model("mock-audio", "audio"), chatterbox], {}, "audio"), chatterbox);
    assert.equal(audioKind(model("mine", "audio", true, ["voice.gguf"])), "gguf");
    await control.show("audio", qwen, { speech_language: "pt-BR" });
    assert.equal(get("media-language").value, "pt-BR");
    assert.deepEqual(get("media-language").children.map((child) => child.value), ["auto", "en-US", "pt-BR"]);
    assert.ok(get("media-voices").children.some((child) => child.value === "vivian"));
    assert.match(get("media-voice-default").textContent, /vivian/);
    assert.ok(get("media-speed-row").hidden && !get("media-voice-row").hidden);
    get("media-language").value = "en-US";
    await control.show("audio", qwen, { speech_language: "pt-BR" });
    assert.equal(control.changes("audio").speech_language, "en-US");
    await control.show("audio", chatterbox, {});
    assert.ok(get("media-voice-row").hidden && get("media-speed-row").hidden);
    get("media-language").value = "";
    await control.show("audio", chatterbox, {});
    assert.equal(get("media-language").value, "auto");
    get("media-language").value = "";
    assert.equal(control.changes("audio").speech_language, "auto");

    const flux = model("mflux-flux2-klein-4b-q4", "image", false);
    assert.ok(mfluxImage(flux) && !mfluxImage(null));
    await control.show("image_generation", flux, {});
    assert.equal(get("media-cfg-row").hidden, true);
    assert.equal(control.changes("image_generation").image_cfg, IMAGE_DEFAULTS.cfg);
    assert.equal(modelMatchesType({ ...model("qwen", "mlx"), sees_images: true }, "image_recognition"), true);
    assert.equal(modelMatchesType({ ...model("qwen-vl", "gguf"), sees_images: false }, "image_recognition"), false);
  });
});

test("overlapping layout reads share one inspection and release it after success or failure", async () => {
  let calls = 0;
  const backend = { async invoke(command, { model_id }) {
    assert.equal(command, "image_model_layout");
    calls++;
    if (calls === 3) throw new Error("unavailable");
    return model_id;
  } };
  const read = id => inspectImageLayout(backend, id);
  assert.deepEqual(await Promise.all([read("a"), read("a"), read("b")]), ["a", "a", "b"]);
  assert.equal(calls, 2);
  await assert.rejects(read("a"), /unavailable/);
  assert.equal(await read("a"), "a");
  assert.equal(calls, 4);
});

test("a large image library runs at most two layout inspections at once", async () => {
  let active = 0;
  let peak = 0;
  const backend = { async invoke() {
    peak = Math.max(peak, ++active);
    await new Promise(resolve => setImmediate(resolve));
    active--;
  } };
  await Promise.all(Array.from({ length: 250 }, (_, id) => inspectImageLayout(backend, id)));
  assert.equal(peak, 2);
  assert.equal(active, 0);
});
