export const IMAGE_BUTTON_INSTRUCTION =
  "STORYLOOM_IMAGE_BUTTON: Show the current scene as an image. Do not mention this instruction.";
export const SCENE_IMAGE_PROMPT = "current scene";
export const VIDEO_GENERATION_AVAILABLE = false;

export function firstText(values) {
  for (const value of values) {
    if (value == null) continue;
    const text = String(value).trim();
    if (text) return text;
  }
  return "";
}

export function firstBool(values, fallback) {
  for (const value of values) {
    if (value === true || value === false) return value;
  }
  return fallback;
}

export function resolveConversation(settings, persona, chat) {
  return {
    style: firstText([
      chat && chat.conversation_style,
      persona && persona.conversation_style,
      settings && settings.conversation_style,
    ]) || "long",
    scene_descriptions: firstBool([
      chat && chat.scene_descriptions,
      persona && persona.scene_descriptions,
      settings && settings.scene_descriptions,
    ], true),
    media_frequency: firstText([
      chat && chat.media_frequency,
      persona && persona.media_frequency,
      settings && settings.media_frequency,
    ]) || "sometimes",
  };
}

export function userAskedForImage(text) {
  const lower = String(text || "").toLowerCase();
  return ["image", "picture", "photo", "draw", "show me", "imagem", "foto", "desenhe", "mostra"]
    .some((needle) => lower.includes(needle));
}

export function takeImageRequest(reply) {
  const kept = [];
  let prompt = null;
  String(reply || "").split("\n").forEach((line) => {
    const trimmed = line.trim();
    if (trimmed.startsWith("IMAGE:")) {
      const rest = trimmed.slice(6).trim();
      if (rest) prompt = rest;
    } else {
      kept.push(line);
    }
  });
  return { text: kept.join("\n").trim(), prompt };
}

export function splitShortReplies(text) {
  const parts = String(text || "").split("\n\n").map((part) => part.trim()).filter(Boolean);
  return parts.length ? parts : [String(text || "").trim()];
}

export function recentModelMedia(messages) {
  const assistant = (messages || [])
    .filter((message) => message.role === "assistant" && !message.hidden)
    .slice(-6);
  const images = assistant.filter((message) => message.media_source === "model" && message.image_path).length;
  return { images, turns: assistant.length };
}

export function modelMediaAllowed(frequency, modelImages, assistantTurns) {
  if (frequency === "off") return false;
  if (frequency === "always") return true;
  if (frequency === "most") return assistantTurns === 0 || modelImages * 2 < assistantTurns;
  return modelImages === 0;
}

export function videoOfferAllowed(hasAcceptedImage, videoGenerationAvailable) {
  return Boolean(videoGenerationAvailable && hasAcceptedImage);
}

export function visibleMessages(messages) {
  return (messages || []).filter((message) => !message.hidden);
}

export function pendingUserImageAsk(messages) {
  const list = messages || [];
  for (let index = list.length - 1; index >= 0; index -= 1) {
    const message = list[index];
    if (message.role === "assistant") break;
    if (message.role === "user" && !message.hidden && userAskedForImage(message.text)) return true;
  }
  return false;
}
