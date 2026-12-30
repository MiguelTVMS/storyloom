import { format } from "./i18n.js";

export const MAX_GALLERY_IMAGES = 8;

export function galleryCount(value) {
  const count = Math.trunc(Number(value));
  return Number.isFinite(count) ? Math.min(MAX_GALLERY_IMAGES, Math.max(1, count)) : 1;
}

export function galleryRecord(records, id) {
  return (records || []).find((record) => record.id === id) || null;
}

function sourceChat(record, chats) {
  return (record && record.chat_id && (chats || []).find((chat) => chat.id === record.chat_id)) || null;
}

export function galleryAccepted(record, chats) {
  const chat = sourceChat(record, chats);
  return Boolean(chat) && (chat.messages || []).some((message) => message.image_path === record.path && message.image_accepted);
}

export function galleryLabel(record, copy) {
  if (record.prompt) return record.prompt;
  if (record.kind === "video") return copy.videoPreview;
  if (record.kind === "audio") return copy.audioPreview;
  if (record.kind && record.kind !== "image") return copy.filePreview;
  return copy.imagePreview;
}

export function galleryMediaSpec(record) {
  const kind = record && record.kind;
  if (kind === "video") return { tag: "video", controls: true };
  if (kind === "audio") return { tag: "audio", controls: true };
  if (!kind || kind === "image") return { tag: "img", controls: false };
  return { tag: "a", controls: false };
}

export function galleryFormat(record) {
  const path = String((record && record.path) || "");
  const mime = path.match(/^data:[a-z]+\/(?:x-)?([a-z0-9]+)(?:\+[a-z0-9.-]+)?[;,]/i);
  const name = path.split(/[\\/]/).pop();
  const file = name.match(/^.+\.([a-z0-9]{1,5})$/i);
  const format = mime ? mime[1] : file ? file[1] : "";
  const shown = format.toUpperCase();
  return shown === "JPG" ? "JPEG" : shown;
}

// The chat name is the current one, so a renamed chat shows its new name and a removed chat shows none.
export function galleryFacts(record, chats, copy) {
  if (!record) return [];
  const chat = sourceChat(record, chats);
  const facts = [{ label: copy.galleryPrompt, value: record.prompt || copy.galleryNoPrompt }];
  if (chat) facts.push({ label: copy.chatName, value: chat.name });
  return facts;
}

const GENERATION_ORDER = ["steps", "guidance", "width", "height", "seed", "sampler", "scheduler", "negative_prompt", "art_style"];

function settingLabel(key, copy) {
  const shared = {
    steps: copy.imageSteps, guidance: copy.imageGuidance, width: copy.imageWidth, height: copy.imageHeight,
    seed: copy.imageSeed, art_style: copy.artStyle, text_encoder: copy.imagePartEncoder, vae: copy.imagePartVae,
  };
  if (key.startsWith("template.")) return format(copy.imageDetailsTemplate, { name: key.slice("template.".length) });
  const labels = copy.imageDetailsKeys;
  if (Object.hasOwn(shared, key)) return shared[key];
  return Object.hasOwn(labels, key) ? labels[key] : key;
}

function settingValue(key, value, copy) {
  if (!value.trim()) return copy.imageDetailsEmpty;
  if (key === "seed" && value.startsWith("-")) return copy.imageDetailsRandom;
  if (key === "adapt") return value === "true" ? copy.imageDetailsOn : copy.imageDetailsOff;
  if (key === "templates") return value === "edited" ? copy.imageDetailsEdited : copy.imageDetailsDefault;
  return value;
}

/** The gallery facts, followed by the model and settings that generated the image. */
export function galleryDetails(facts, record, generation, copy) {
  const sections = facts.length ? [{ title: "", facts }] : [];
  if (!generation) {
    sections.push({ title: copy.imageDetailsGeneration, facts: [], note: copy.imageDetailsNone });
    return sections;
  }
  const made = [];
  const add = (label, value) => { if (value) made.push({ label, value }); };
  const name = generation.model_name || generation.model_id;
  add(copy.model, name);
  add(copy.imageDetailsComputer, generation.remote ? generation.machine || copy.imageDetailsOtherComputer : copy.networkThisMachine);
  if (generation.model_id !== name) add(copy.imageDetailsModelId, generation.model_id);
  add(copy.imageDetailsRunner, generation.runner);
  add(copy.device, { gpu: copy.railGpu, cpu: copy.railCpu }[generation.device] || generation.device);
  if (generation.prompt !== record.prompt) add(copy.imageDetailsFinalPrompt, generation.prompt);
  sections.push({ title: copy.imageDetailsGeneration, facts: made });
  const rank = (key) => {
    const index = GENERATION_ORDER.indexOf(key);
    if (index >= 0) return index;
    return key.startsWith("template.") ? GENERATION_ORDER.length + 1 : GENERATION_ORDER.length;
  };
  const settings = [...(generation.settings || [])]
    .sort((a, b) => rank(a.key) - rank(b.key))
    .map(({ key, value }) => ({ label: settingLabel(key, copy), value: settingValue(key, String(value ?? ""), copy) }));
  if (settings.length) sections.push({ title: copy.imageDetailsSettings, facts: settings });
  return sections;
}

export function galleryNote(profileId, records, copy) {
  if (!profileId) return copy.gallerySaveFirst;
  return (records || []).length ? "" : copy.galleryEmpty;
}

export function resolvedArtStyle(profile, settings) {
  const persona = String((profile && profile.art_style) || "").trim();
  if (persona) return persona;
  const app = String((settings && settings.art_style) || "").trim();
  return app || "photorealistic";
}

export function withArtStyle(prompt, style) {
  const chosen = String(style || "").trim();
  const text = String(prompt || "").trim();
  if (!chosen) return text;
  const marker = `Art style: ${chosen}`;
  if (text.split("\n").some((line) => line.trim().toLowerCase() === marker.toLowerCase())) return text;
  const styled = text ? `${marker}\n${text}` : marker;
  if (chosen.toLowerCase() === "photorealistic" && !styled.includes("Photorealistic photograph")) {
    return styled.replace(marker, `${marker}\nPhotorealistic photograph, natural skin, real fabric, camera photo, DSLR, 35mm, unedited photo.`);
  }
  return styled;
}
