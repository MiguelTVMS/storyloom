import { fill } from "./i18n.js";

const SETUP_FORMATS = ["gguf", "mlx"];
const TEXT_FORMATS = ["gguf", "mlx", "vision"];

export const MODEL_TOOLS = ["providers", "downloads", "search", "runners", "hardware"];
// Matches MODEL_SEARCH in crates/storyloom-core/src/model_options.rs.
export const MODEL_SEARCH = true;
export const SHOWN_MODEL_TOOLS = MODEL_TOOLS.filter((tool) => MODEL_SEARCH || tool !== "search");
// Search opens from a model page, so it has no entry of its own in the Models list.
export const LISTED_MODEL_TOOLS = MODEL_TOOLS.filter((tool) => tool !== "search");

export const MODEL_CAPABILITIES = ["text", "image", "tools", "image_generation", "embedding"];

// Later types can be added here.
export const MODEL_TYPES = ["conversation", "image_recognition", "image_generation", "audio", "embedding", "guard"];

export function modelReadsImages(model) {
  return modelCapabilities(model).includes("image");
}

export function isRemoteModel(id) {
  return String(id || "").startsWith("remote:");
}

// API provider and command-line models.
export function isExternalModel(id) {
  const value = String(id || "");
  return value.startsWith("api:") || value.startsWith("cli:");
}

// The model type a provider model was chosen for, or "" for chat models.
export function externalType(model) {
  if (!isExternalModel(model?.spec?.id)) return "";
  if (model.provider_type) return model.provider_type;
  return { image: "image_generation", audio: "audio", embedding: "embedding" }[model.spec.format] || "";
}

// Choices the core cleared when their provider was removed.
export function releasedChoices(shown, saved) {
  const keys = ["image_generation_model_id", "audio_model_id", "embedding_model_id", "guard_model_id"];
  const gone = keys.filter((key) => (isExternalModel(shown[key]) || isRemoteModel(shown[key])) && saved && !saved[key]);
  if (!gone.length) return null;
  const fields = [...gone, "image_generation_setup_id", "embedding_setup_id", "embedding_query_prefix", "embedding_passage_prefix"];
  return Object.fromEntries(fields.filter((key) => key in saved).map((key) => [key, saved[key]]));
}

export function conversationSource(id) {
  const value = String(id || "");
  if (value.startsWith("api:")) return "api";
  if (value.startsWith("cli:")) return "cli";
  return isRemoteModel(value) ? "network" : "local";
}

export function localModels(models) {
  return (models || []).filter((model) => conversationSource(model.spec?.id) === "local");
}

export function modelStateLabel(model, copy) {
  if (isExternalModel(model.spec?.id)) return fill(copy.externalModelStatus, { owner: model.spec.filename || "" });
  if (isRemoteModel(model.spec?.id)) return fill(copy.networkModelStatus, { machine: model.spec.filename || "" });
  return model.missing ? copy.downloadModelAgain : model.installed ? copy.installed : copy.notInstalled;
}

export function companionModel(model) {
  if (isExternalModel(model?.spec?.id)) return false;
  const blob = `${model?.spec?.id || ""} ${model?.spec?.name || ""} ${model?.spec?.filename || ""} ${model?.path || ""}`.toLowerCase();
  return blob.includes("-ple-") || blob.includes("_ple_") || blob.includes("ple-q") || blob.includes("strata-ple");
}

const GUARD_NAMES = ["llamaguard", "qwen3guard", "qwenguard", "shieldgemma", "graniteguardian", "safeguard", "safetyguard", "guardreasoner", "wildguard", "polyguard", "contentsafety", "contentmoderation"];
const OTHER_GUARDS = ["prompt", "scam", "fraud", "code", "injection", "tool", "jailbreak"];

// Matches looks_like_guard in the app core.
export function looksLikeGuard(text) {
  const words = String(text || "").toLowerCase().split(/\s+/).map((part) => part.split("/").pop()).join(" ").split(/[^a-z0-9]+/).filter(Boolean);
  const compact = words.join("");
  if (GUARD_NAMES.some((name) => compact.includes(name))) return true;
  return words.some((word, index) => word === "guard" && !(index > 0 && OTHER_GUARDS.includes(words[index - 1])));
}

function namedGuard(model) {
  return SETUP_FORMATS.includes(model?.spec?.format) && looksLikeGuard(`${model.spec.id || ""} ${model.spec.name || ""}`);
}

export function guardCapable(model) {
  const id = model?.spec?.id || "";
  if (isExternalModel(id)) return externalType(model) === "guard";
  return SETUP_FORMATS.includes(model?.spec?.format) && conversationSource(id) === "local" && id !== "mock-chat"
    && !companionModel(model) && modelCapabilities(model).includes("text");
}

export function isGuardModel(model) {
  return (namedGuard(model) || externalType(model) === "guard") && guardCapable(model);
}

export function modelMatchesType(model, type) {
  if (isExternalModel(model?.spec?.id)) {
    const chosen = externalType(model);
    if (chosen) return type === chosen;
    return type === "conversation" || (type === "image_recognition" && modelReadsImages(model));
  }
  if (companionModel(model) && type === "conversation") return false;
  const capabilities = modelCapabilities(model);
  if (type === "conversation") return capabilities.includes("text") && !namedGuard(model);
  if (type === "image_recognition") return capabilities.includes("image");
  if (type === "image_generation") return capabilities.includes("image_generation");
  if (type === "audio") return model?.spec?.format === "audio";
  if (type === "embedding") return capabilities.includes("embedding");
  if (type === "guard") return isGuardModel(model);
  return false;
}

export function modelsForType(models, type) {
  return (models || []).filter((model) => modelMatchesType(model, type));
}

export function visibleModelTypes(conversationModel) {
  return MODEL_TYPES.filter((type) => type !== "image_recognition" || !modelReadsImages(conversationModel));
}

export function modelTypeLabel(type, copy) {
  if (type === "conversation") return copy.modelTypeConversation;
  if (type === "image_recognition") return copy.modelTypeImageRecognition;
  if (type === "image_generation") return copy.capabilityImageGeneration;
  if (type === "audio") return copy.modelTypeAudio;
  if (type === "embedding") return copy.capabilityEmbedding;
  if (type === "guard") return copy.modelTypeGuard;
  return type;
}

export function typeSelection(settings, type) {
  const source = settings || {};
  return {
    modelId: source[`${type}_model_id`] || "",
    setupId: source[`${type}_setup_id`] || "",
  };
}

// Whether a model type was set to None.
export function modelCleared(settings, type) {
  const source = settings || {};
  return (source.cleared_model_types || []).includes(type) && !source[`${type}_model_id`];
}

export function setupForType(setups, modelId, setupId) {
  const list = setups || [];
  const chosen = setupId ? list.find((setup) => setup.id === setupId) : null;
  if (chosen && (!modelId || chosen.model_id === modelId)) return chosen;
  return list.find((setup) => setup.model_id === modelId) || null;
}

export function modelCapabilities(model) {
  if (!model) return [];
  const format = model.spec?.format || "";
  if (isExternalModel(model.spec?.id)) {
    const chosen = externalType(model);
    if (chosen && chosen !== "guard") return [chosen];
    return format === "vision" ? ["text", "image"] : ["text"];
  }
  const suffix = isRemoteModel(model.spec?.id) ? ` (${model.spec.filename})` : "";
  const name = String(model.spec?.name || "");
  const own = suffix && name.endsWith(suffix) ? name.slice(0, -suffix.length) : name;
  const blob = `${model.spec?.id || ""} ${own}`.toLowerCase();
  const found = [];
  const embedding = format === "embedding" || (format !== "image" && format !== "audio" && /(^|[^a-z])(embed|embedding|bge-|e5-|gte-|minilm)/.test(blob));
  if (embedding) found.push("embedding");
  if (!embedding && ["gguf", "mlx", "vision"].includes(format)) found.push("text");
  const sees = typeof model.sees_images === "boolean"
    ? model.sees_images
    : blob.includes("vision") || blob.includes("-vl") || blob.includes("vl-");
  if (format === "vision" || sees) found.push("image");
  if (!embedding && ["gguf", "mlx", "vision"].includes(format) && (blob.includes("tool") || blob.includes("function-call"))) {
    found.push("tools");
  }
  if (format === "image") found.push("image_generation");
  if (format === "audio" || blob.includes("audio") || blob.includes("whisper")) found.push("audio");
  return found;
}

export function modelMatchesCapability(model, capability) {
  if (!capability || capability === "all") return true;
  return modelCapabilities(model).includes(capability);
}

export function capabilityText(model, copy) {
  return modelCapabilities(model).map((name) => capabilityLabel(name, copy)).join(", ");
}

export function capabilityIcon(name) {
  if (name === "image") return "vision";
  if (name === "image_generation") return "image-generation";
  if (name === "embedding") return "search";
  if (name === "audio") return "audio";
  if (name === "tools" || name === "text") return name;
  return "";
}

export function formatLabel(format, copy) {
  if (format === "image") return copy.imageModel;
  if (format === "audio") return copy.audioModel;
  if (format === "vision") return copy.visionModel;
  if (format === "embedding") return copy.embeddingModel;
  return String(format || "").toUpperCase();
}

export function formatSize(bytes, locale) {
  if (!bytes) return "";
  const units = ["B", "KB", "MB", "GB", "TB"];
  let value = bytes;
  let unit = 0;
  while (value >= 1000 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return `${value.toLocaleString(locale, { maximumFractionDigits: value < 10 ? 1 : 0 })} ${units[unit]}`;
}

export function hubRepo(model) {
  const id = String(model?.spec?.id || "");
  const tagged = /^(?:hf|local):(?:gguf|mlx|image|audio|vision):([A-Za-z0-9._-]+\/[A-Za-z0-9._-]+)(?::.+)?$/.exec(id);
  if (tagged) return tagged[1];
  const url = String(model?.spec?.url || "");
  const page = /^https:\/\/huggingface\.co\/([A-Za-z0-9._-]+\/[A-Za-z0-9._-]+)(?:\/|$)/.exec(url);
  return page ? page[1] : "";
}

export function modelPageUrl(model) {
  const repo = hubRepo(model);
  return repo ? `https://huggingface.co/${repo}` : "";
}

export function downloadedBytes(models) {
  return localModels(models).filter((model) => model.installed).reduce((sum, model) => sum + Number(model.spec?.size_bytes || 0), 0);
}

export function downloadedSpaceText(models, copy, locale) {
  const size = formatSize(downloadedBytes(models), locale) || "0 B";
  return fill(copy.downloadedModelsSpace, { size });
}

export function pickModel(models, selectedId) {
  const list = models || [];
  return list.find((model) => model.spec.id === selectedId) || list.find((model) => model.installed) || list[0] || null;
}

export function modelFacts(model, copy, locale) {
  if (!model) return [];
  const { spec } = model;
  if (isExternalModel(spec.id)) {
    return [
      { label: copy.modelStatus, value: modelStateLabel(model, copy) },
      { label: copy.modelId, value: spec.id },
      { label: copy.modelCanDo, value: capabilityText(model, copy) },
    ];
  }
  const remote = isRemoteModel(spec.id);
  return [
    { label: copy.modelFormat, value: formatLabel(spec.format, copy) },
    { label: copy.modelStatus, value: modelStateLabel(model, copy) },
    { label: copy.modelSize, value: formatSize(spec.size_bytes, locale) },
    { label: copy.modelId, value: spec.id },
    { label: remote ? copy.networkMachine : copy.modelFile, value: model.path || spec.filename },
    { label: copy.modelSource, value: spec.url },
    { label: copy.modelCanDo, value: capabilityText(model, copy) },
  ].filter((fact) => fact.value);
}

export function supportedGpus(hardware) {
  const listed = (hardware?.gpus || []).filter((gpu) => gpu?.name);
  if (listed.length) return listed;
  return hardware?.gpu?.name ? [hardware.gpu] : [];
}

export function gpuChoiceVisible(hardware) {
  return supportedGpus(hardware).length > 1;
}

function gpuMemoryText(bytes, locale) {
  if (!bytes) return "";
  return `${(bytes / 1024 ** 3).toLocaleString(locale, { maximumFractionDigits: 1 })} GB`;
}

function gpuFactValue(gpu, copy, locale) {
  if (!gpu?.name) return "";
  return [gpu.name, gpuMemoryText(gpu.memory_bytes, locale), gpu.cores && fill(copy.gpuCoreCount, { count: gpu.cores }), gpu.metal && "Metal"].filter(Boolean).join(" · ");
}

export function hardwareReason(recommendation, copy) {
  const reasons = copy.hardwareReasons;
  const code = recommendation.reason_code;
  return Object.hasOwn(reasons, code) ? reasons[code] : recommendation.reason;
}

export function hardwareFacts(status, copy, locale) {
  if (!status) return [];
  const { hardware, recommendation, settings } = status;
  const gpus = supportedGpus(hardware);
  // RAM is sold in powers of two, so formatSize would show 137 GB for 128 GB.
  const ram = (hardware.ram_bytes || 0) / 1024 ** 3;
  const gpuFacts = gpus.map((gpu, index) => ({
    label: gpus.length > 1 ? fill(copy.hardwareGpuNumber, { number: index + 1 }) : copy.hardwareGpu,
    value: gpuFactValue(gpu, copy, locale),
  }));
  return [
    { label: copy.hardwareCpu, value: hardware.cpu_brand },
    { label: copy.hardwareCores, value: hardware.cpu_cores && String(hardware.cpu_cores) },
    { label: copy.hardwareRam, value: ram && `${ram.toLocaleString(locale, { maximumFractionDigits: 1 })} GB` },
    { label: copy.desktopReserve, value: status.desktop_reserve_bytes && `${(status.desktop_reserve_bytes / 1024 ** 3).toLocaleString(locale, { maximumFractionDigits: 1 })} GiB` },
    { label: copy.modelBudget, value: status.model_budget_bytes != null && `${(status.model_budget_bytes / 1024 ** 3).toLocaleString(locale, { maximumFractionDigits: 1 })} GiB` },
    { label: copy.runnerLimit, value: status.local_runner_limit && String(status.local_runner_limit) },
    ...gpuFacts,
    { label: copy.device, value: String(status.device || "").toUpperCase() },
    { label: copy.hardwareFormats, value: recommendation.formats.map((format) => formatLabel(format, copy)).join(", ") },
    { label: copy.hardwareReason, value: hardwareReason(recommendation, copy) },
    { label: copy.dataFolder, value: status.data_dir },
    { label: copy.mockModels, value: status.mock || settings.use_mock ? copy.inUse : copy.notInUse },
  ].filter((fact) => fact.value);
}

export function modelUses(model) {
  const format = model ? model.spec.format : "";
  const capabilities = modelCapabilities(model);
  const embedding = capabilities.includes("embedding") && !capabilities.includes("text");
  const external = isExternalModel(model?.spec?.id);
  const chat = external && !externalType(model);
  const text = TEXT_FORMATS.includes(format) && !embedding && (!external || chat);
  return {
    setups: external ? chat : SETUP_FORMATS.includes(format) && !namedGuard(model),
    text,
    vision: capabilities.includes("image"),
    image: format === "image",
    audio: capabilities.includes("audio"),
    tools: capabilities.includes("tools") || chat,
    embedding,
    summarization: text,
    memory: text,
  };
}

// Chat picks an installed real chat model before the mock, even while mocks are on.
export function mockBannerHidden(status, preview) {
  const realChat = status.models.some((model) => model.installed && modelUses(model).setups && model.spec.id !== "mock-chat");
  return realChat || !(status.mock || status.settings.use_mock || preview);
}

// A setup can name a model that is no longer listed. It is shown with every
// chat model, otherwise nothing in the app could open or delete it.
export function formatCount(value, locale) {
  return Number(value || 0).toLocaleString(locale);
}

export function formatUpdated(value, locale) {
  if (!value) return "";
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "";
  return date.toLocaleDateString(locale, { year: "numeric", month: "short", day: "numeric" });
}

export function fitLabel(fit, copy) {
  if (fit === "fits") return copy.fitFits;
  if (fit === "tight") return copy.fitTight;
  if (fit === "too_large") return copy.fitTooLarge;
  return copy.fitUnknown;
}

export function capabilityLabel(name, copy) {
  if (name === "image") return copy.capabilityImage;
  if (name === "vision") return copy.capabilityVision;
  if (name === "tools") return copy.capabilityTools;
  if (name === "reasoning") return copy.capabilityReasoning;
  if (name === "text") return copy.capabilityText;
  if (name === "image_generation") return copy.capabilityImageGeneration;
  if (name === "embedding") return copy.capabilityEmbedding;
  if (name === "audio") return copy.audioModel || name;
  return name;
}

export function downloadButtonLabel(option, copy, locale) {
  const size = option ? formatSize(option.size_bytes, locale) : "";
  return size ? fill(copy.downloadWithSize, { size }) : copy.download;
}

export function runnerChoiceLabel(runner) {
  const name = runner?.spec?.name || "";
  const backend = String(runner?.backend || "").trim().toLowerCase();
  if (!backend || backend === "mock") return name;
  const label = backend === "cuda" ? "CUDA" : backend === "mlx" ? "MLX" : backend.toUpperCase();
  return name ? `${name} (${label})` : label;
}

export function runtimeChoices(runners, formats, useMock = false) {
  return (runners || []).filter((runner) => {
    if (runner.spec?.id === "mock" && !useMock) return false;
    return runner.supported !== false
      && (runner.spec?.formats || []).some((format) => formats.includes(format));
  });
}

export function setupFileName(setup, models) {
  const model = (models || []).find((item) => item.spec.id === setup?.model_id);
  return model?.spec.name || setup?.model_id || "";
}

export function setupChoiceLabel(setup, models) {
  const file = setupFileName(setup, models);
  if (!setup?.name) return file;
  return file ? `${setup.name} · ${file}` : setup.name;
}

export function setupsForModel(setups, models, modelId) {
  const known = new Set((models || []).filter((model) => modelUses(model).setups).map((model) => model.spec.id));
  return (setups || []).filter((setup) => setup.model_id === modelId || !known.has(setup.model_id));
}

const IMAGE_PART_FAMILIES = {
  qwen_image21: ["qwen3vl8", "qwenimage21"],
  qwen_image: ["qwen25vl", "qwenimage"],
  ideogram46: ["qwen3vl8", "flux2"],
  ideogram4: ["qwen3vl8", "flux2"],
  z_image: ["qwen34b", "flux1"],
  z_image_turbo: ["qwen34b", "flux1"],
  flux2: ["mistralsmall", "flux2"],
  flux2_klein4: ["qwen34b", "flux2"],
  flux2_klein9: ["qwen38b", "flux2"],
  flux3: ["qwen3vl4", "flux2"],
};

const IMAGE_PART_SEARCHES = {
  qwen3vl8: ["Qwen3-VL-8B-Instruct-GGUF", (key) => key.includes("qwen3vl8b")],
  qwen3vl4: ["Qwen3-VL-4B-Instruct-GGUF", (key) => key.includes("qwen3vl4b")],
  qwen25vl: ["Qwen2.5-VL-7B-Instruct-GGUF", (key) => key.includes("qwen25vl")],
  qwen34b: ["Qwen3-4B-GGUF", (key) => key.includes("qwen34b")],
  qwen38b: ["Qwen3-8B-GGUF", (key) => key.includes("qwen38b")],
  mistralsmall: ["Mistral-Small-3.2-24B-GGUF", (key) => key.includes("mistralsmall")],
  qwenimage21: ["Qwen-Image-2.1", (key) => key.includes("qwenimage21")],
  qwenimage: ["Qwen-Image", (key) => key.includes("qwenimage") && !key.includes("qwenimage21")],
  flux2: ["flux2-vae", (key) => key.includes("flux2")],
  flux1: ["flux1-vae", (key) => key.includes("flux1")],
};

// The Hugging Face search for a missing image part of a known model family.
export function imagePartSearch(role, family) {
  if (role === "vision_projector") {
    const [query, test] = IMAGE_PART_SEARCHES[family === "qwen_image21" ? "qwen3vl8" : "qwen25vl"];
    const compact = (text) => String(text || "").toLowerCase().replace(/[^a-z0-9]/g, "");
    return {
      query,
      projector: true,
      matches(filename, repo = "") {
        const name = String(filename || "").toLowerCase();
        if (!name.endsWith(".gguf") || !name.includes("mmproj")) return false;
        const key = compact(name.split("/").pop());
        return test(key.includes("qwen") ? key : compact(repo));
      },
    };
  }
  const parts = IMAGE_PART_FAMILIES[family];
  if (!parts || (role !== "text_encoder" && role !== "vae")) return null;
  const encoder = role === "text_encoder";
  const [query, test] = IMAGE_PART_SEARCHES[parts[encoder ? 0 : 1]];
  return {
    query,
    matches(filename) {
      const name = String(filename || "").toLowerCase();
      const key = name.replace(/[^a-z0-9]/g, "");
      if (encoder) return name.endsWith(".gguf") && !name.includes("mmproj") && test(key);
      return name.endsWith(".safetensors") && name.includes("vae") && test(key);
    },
  };
}
