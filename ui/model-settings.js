import { behaviorValue, showBehavior, syncBehavior } from "./behavior-fields.js";
import { fill } from "./i18n.js";
import { conversationSource, guardCapable, isExternalModel, isRemoteModel, localModels, modelCleared, modelReadsImages, modelsForType, modelUses, typeSelection } from "./model-view.js";
import { SAMPLING_DEFAULTS, samplingValue } from "./setup-controls.js";

// The files list and settings can request the same expensive inspection together.
const inspections = new WeakMap();
export function inspectImageLayout(backend, id) {
  if (!inspections.has(backend)) inspections.set(backend, { pending: new Map(), queue: [], active: 0 });
  const pool = inspections.get(backend);
  if (pool.pending.has(id)) return pool.pending.get(id);
  let start;
  const request = new Promise((resolve, reject) => {
    start = async () => {
      pool.active++;
      try {
        resolve(await backend.invoke("image_model_layout", { model_id: id }));
      } catch (error) {
        reject(error);
      } finally {
        pool.active--;
        pool.pending.delete(id);
        pool.queue.shift()?.();
      }
    };
  });
  pool.pending.set(id, request);
  if (pool.active < 2) start();
  else pool.queue.push(start);
  return request;
}

export const IMAGE_DEFAULTS = { steps: 4, cfg: 1, width: 512, height: 512 };
export const SEED_DEFAULT = 42;
export const VOICE_DEFAULT = "af_heart";
export const SPEED_DEFAULT = 1;

export const MEDIA_FIELDS = ["steps", "cfg", "width", "height", "seed", "speed"];

// Which controls make sense on the page of each model type.
const SAMPLING = ["temperature", "top_p", "top_k", "max_tokens"];

export function typeControls(type, model, offered = null) {
  const uses = modelUses(model);
  const conversation = type === "conversation";
  const recognition = type === "image_recognition";
  const image = type === "image_generation";
  const audio = type === "audio";
  const embedding = type === "embedding";
  const guard = type === "guard";
  const direct = embedding || guard;
  const id = model?.spec?.id || "";
  const external = isExternalModel(id);
  const network = conversation && isRemoteModel(id);
  let samples = conversation ? SAMPLING : recognition ? ["temperature", "max_tokens"] : [];
  if (conversation && external) samples = offered || (conversationSource(id) === "cli" ? [] : SAMPLING);
  if (recognition && external) samples = samples.filter((name) => (offered || (conversationSource(id) === "cli" ? [] : SAMPLING)).includes(name));
  return {
    setup: !audio && !guard && !(external && (image || embedding)),
    gpu: (conversation || recognition || image) && !external && !network,
    thinking: conversation && !external,
    context: conversation,
    sampling: samples.length > 0,
    samples,
    filtering: conversation,
    recognition: conversation && Boolean(model) && !modelReadsImages(model),
    summarization: conversation && uses.summarization,
    memory: conversation && uses.memory,
    history: conversation && uses.tools,
    image,
    audio,
    embedding,
    guard,
    recommend: direct,
    save: true,
  };
}

// The guard models, then any other installed local model that can serve as one.
export function guardChoices(models, settings) {
  const chosen = typeSelection(settings, "guard").modelId;
  const usable = (model) => guardCapable(model) && (model.installed || model.spec.id === chosen);
  const named = modelsForType(models, "guard").filter(usable);
  const others = (models || []).filter((model) => usable(model) && !named.includes(model));
  return { named, others };
}

export function typeModel(models, settings, type) {
  if (modelCleared(settings, type)) return null;
  if (type === "guard") {
    const { named, others } = guardChoices(models, settings);
    const chosen = typeSelection(settings, "guard").modelId;
    if (chosen) return [...named, ...others].find((item) => item.spec.id === chosen) || null;
    return localModels(named).find((item) => item.installed) || null;
  }
  const choices = modelsForType(models, type);
  const chosen = choices.find((item) => item.spec.id === typeSelection(settings, type).modelId);
  if (chosen) return chosen;
  const installed = localModels(choices).filter((item) => item.installed);
  if (type === "audio") {
    // Matches the model the app speaks with when none is chosen.
    const real = installed.find((item) => item.spec.id === "kokoro-82m-4bit")
      || installed.find((item) => item.spec.id === "chatterbox-multilingual-q8");
    const mock = installed.find((item) => item.spec.id === "mock-audio");
    if (real || mock) return real || mock;
  }
  return installed[0] || choices.find((item) => item.installed) || choices[0] || null;
}

// Stores the model chosen for a type. Audio and guard models have no setup of their own.
export function typeChoice(type, modelId, setupId) {
  const choice = { [`${type}_model_id`]: modelId || "" };
  if (type !== "audio" && type !== "guard") choice[`${type}_setup_id`] = setupId || "";
  return choice;
}

// The settings that set a model type to None.
export function clearedChoice(settings, type) {
  const kept = (settings?.cleared_model_types || []).filter((item) => item !== type);
  return { cleared_model_types: [...kept, type], ...(type === "conversation" ? { conversation_chosen: false } : {}) };
}

// Image recognition keeps values customized in Settings while its setup is at the defaults.
export function recognitionSampling(setup, settings) {
  const pick = (key) => {
    const saved = setup?.[key] ?? SAMPLING_DEFAULTS[key];
    const custom = Math.abs(Number(saved) - SAMPLING_DEFAULTS[key]) > 1e-4;
    return custom ? Number(saved) : samplingValue(settings?.[key], SAMPLING_DEFAULTS[key]);
  };
  return { temperature: pick("temperature"), max_tokens: pick("max_tokens") };
}

const round = (value) => Math.round(Number(value) * 100) / 100;
const same = (a, b) => round(a) === round(b);

export function storedImage(settings) {
  const s = settings || {};
  return {
    steps: s.image_steps ?? IMAGE_DEFAULTS.steps,
    cfg: round(s.image_cfg ?? IMAGE_DEFAULTS.cfg),
    width: s.image_width ?? IMAGE_DEFAULTS.width,
    height: s.image_height ?? IMAGE_DEFAULTS.height,
  };
}

export function shownImage(settings, layout) {
  const stored = storedImage(settings);
  const pick = (values) => ({ steps: values.steps, cfg: round(values.cfg), width: values.width, height: values.height });
  return {
    stored: { ...stored, cfg: settings?.image_cfg ?? IMAGE_DEFAULTS.cfg },
    shown: layout?.effective ? pick(layout.effective) : stored,
    recommended: layout?.recommended ? pick(layout.recommended) : null,
  };
}


// Steps with guidance, and width with height, are adapted in pairs while they keep their defaults.
export function savedImage(state, values) {
  const read = (name) => (same(samplingValue(values[name], state.shown[name]), state.shown[name])
    ? state.shown[name]
    : behaviorValue(name, values[name], state.shown[name]));
  const now = Object.fromEntries(Object.keys(IMAGE_DEFAULTS).map((name) => [name, read(name)]));
  const next = {};
  for (const pair of [["steps", "cfg"], ["width", "height"]]) {
    const matches = (other) => other && pair.every((key) => same(now[key], other[key]));
    // A custom pair equal to the recommendation stays pinned until Use recommended is pressed.
    const recommended = state.recommended && pair.every((key) => same(state.stored[key], IMAGE_DEFAULTS[key]));
    if (state.reset && matches(state.recommended)) {
      for (const key of pair) next[`image_${key}`] = IMAGE_DEFAULTS[key];
      continue;
    }
    const source = matches(state.shown) ? state.stored : recommended && matches(state.recommended) ? IMAGE_DEFAULTS : now;
    for (const key of pair) next[`image_${key}`] = source[key];
  }
  return next;
}

export const QWEN_VOICES = ["vivian", "serena", "ryan", "aiden", "eric", "dylan", "uncle_fu", "ono_anna", "sohee"];

function modelText(model) {
  const spec = model?.spec || {};
  return `${spec.id || ""} ${spec.name || ""} ${(spec.files || []).join(" ")}`.toLowerCase();
}

export function audioKind(model) {
  if (isExternalModel(model?.spec?.id)) return "hosted";
  const text = modelText(model);
  if ((model?.spec?.files || []).some((file) => file.endsWith(".gguf"))) return "gguf";
  if (text.includes("qwen3-tts") || text.includes("qwen3_tts") || text.includes("speech_tokenizer/")) return "qwen";
  if (text.includes("chatterbox")) return "gguf";
  return "kokoro";
}

export function mfluxImage(model) {
  return modelText(model).includes("mflux");
}

export function audioVoices(model, current) {
  if (audioKind(model) === "qwen") return [...new Set([...QWEN_VOICES, current || VOICE_DEFAULT])];
  const files = (model?.spec?.files || [])
    .map((file) => /^voices\/([A-Za-z0-9_]+)\.(?:safetensors|pt|npz)$/.exec(file))
    .filter(Boolean)
    .map((match) => match[1]);
  return [...new Set([...(files.length ? files : [VOICE_DEFAULT]), current || VOICE_DEFAULT])];
}

export function savedAudio(values, saved = SPEED_DEFAULT) {
  const kept = same(samplingValue(values.speed, saved), saved);
  return {
    audio_voice: String(values.voice || "").trim() || VOICE_DEFAULT,
    audio_speed: kept ? saved : behaviorValue("speed", values.speed, SPEED_DEFAULT),
  };
}

export function speechLanguages(copy) {
  return [["auto", copy.speechLanguageAuto], ["en-US", copy.english], ["pt-BR", copy.portuguese]];
}

// Binds the image and audio controls of the model pages.
export function createMediaSettings({ get, make, backend, copy }) {
  let state = shownImage({}, null);
  let key = "";
  let token = 0;
  let speed = SPEED_DEFAULT;
  let kind = "kokoro";
  let chosenLanguage = "auto";

  const field = (name) => get(`media-${name}`);

  function write(name, value) {
    showBehavior(get, `media-${name}`, value);
  }

  function label() {
    const c = copy();
    for (const name of MEDIA_FIELDS) {
      const recommended = name === "seed" ? fill(c.defaultValue, { value: SEED_DEFAULT })
        : name === "speed" ? fill(c.defaultValue, { value: SPEED_DEFAULT })
          : state.recommended ? fill(c.defaultValue, { value: state.recommended[name] }) : "";
      get(`media-${name}-default`).textContent = recommended;
    }
    get("media-reset").hidden = !state.recommended;
    get("media-voice-default").textContent = fill(c.defaultValue, { value: kind === "qwen" ? QWEN_VOICES[0] : VOICE_DEFAULT });
    const language = get("media-language");
    const value = language.value || chosenLanguage;
    language.replaceChildren(...speechLanguages(c).map(([id, text]) => {
      const option = make("option");
      option.value = id;
      option.textContent = text;
      return option;
    }));
    language.value = value;
  }

  function showImage(settings, layout) {
    state = shownImage(settings, layout);
    for (const name of Object.keys(IMAGE_DEFAULTS)) write(name, state.shown[name]);
    label();
  }

  async function show(type, model, settings, force = false) {
    const id = model?.spec?.id || "";
    const next = JSON.stringify([type, id, Boolean(model?.installed), storedImage(settings), settings.image_seed, settings.audio_voice, settings.audio_speed, settings.speech_language, settings.adapt, settings.device]);
    if (next === key && !force) {
      label();
      return;
    }
    key = next;
    const mine = ++token;
    if (type === "audio") {
      kind = audioKind(model);
      get("media-voice-row").hidden = kind === "gguf" || kind === "hosted";
      get("media-speed-row").hidden = kind !== "kokoro";
      chosenLanguage = settings.speech_language || "auto";
      get("media-language").value = chosenLanguage;
      speed = samplingValue(settings.audio_speed, SPEED_DEFAULT);
      const voice = settings.audio_voice || VOICE_DEFAULT;
      get("media-voice").value = voice;
      get("media-voices").replaceChildren(...audioVoices(model, voice).map((value) => {
        const option = make("option");
        option.value = value;
        return option;
      }));
      write("speed", round(samplingValue(settings.audio_speed, SPEED_DEFAULT)));
      label();
      return;
    }
    if (type !== "image_generation") return;
    const hosted = isExternalModel(id);
    get("media-steps-row").hidden = hosted;
    get("media-seed-row").hidden = hosted;
    get("media-cfg-row").hidden = hosted || mfluxImage(model);
    write("seed", settings.image_seed ?? SEED_DEFAULT);
    showImage(settings, null);
    if (!model?.installed || isRemoteModel(id) || hosted) return;
    try {
      const layout = await inspectImageLayout(backend, id);
      if (mine !== token) return;
      const edited = Object.keys(IMAGE_DEFAULTS).some((name) => !same(field(name).value, state.shown[name]));
      if (!edited) showImage(settings, layout);
    } catch (_err) {
      // The saved values stay on the form when the model layout cannot be read.
    }
  }

  function values() {
    const read = Object.fromEntries(MEDIA_FIELDS.map((name) => [name, field(name).value]));
    return { ...read, voice: get("media-voice").value };
  }

  function changes(type) {
    if (type === "image_generation") {
      const form = values();
      return { ...savedImage(state, form), image_seed: Math.trunc(samplingValue(form.seed, SEED_DEFAULT)) };
    }
    if (type === "audio") return { ...savedAudio(values(), speed), speech_language: get("media-language").value || "auto" };
    return {};
  }

  for (const name of MEDIA_FIELDS) syncBehavior(get, `media-${name}`);
  get("media-reset").addEventListener("click", () => {
    if (!state.recommended) return;
    state.reset = true;
    for (const name of Object.keys(IMAGE_DEFAULTS)) write(name, state.recommended[name]);
  });

  return { show, changes };
}
