import { physicalFacts } from "./profile-traits.js";

export function lastPreview(chat, imageLabel = "") {
  if (!chat || !chat.messages || chat.messages.length === 0) return "";
  for (let index = chat.messages.length - 1; index >= 0; index -= 1) {
    const message = chat.messages[index];
    if (message.hidden) continue;
    if (message.text) return message.text.replace(/\[([^\]\n]+)\]\((?:storyloom|drph):\/\/[^\s)]+\)/g, "$1");
    if (message.image_path) return imageLabel;
  }
  return "";
}

export function messageSide(role) {
  return role === "user" ? "user" : "assistant";
}

export function speakerName(role, userName, aiName) {
  return role === "user" ? userName : aiName;
}

export function characterFacts(profile, labels) {
  if (!profile) return [];
  const rows = [
    ["tone", labels.tone, profile.tone],
    ["style", labels.style, profile.speaking_style],
    ["relationship", labels.relationship, profile.relationship],
  ];
  return rows
    .filter((row) => row[2] && String(row[2]).trim())
    .map(([key, label, value]) => ({ key, label, value: String(value).trim() }))
    .concat(physicalFacts(profile, labels));
}

export function initials(name) {
  const trimmed = (name || "").trim();
  return trimmed ? trimmed[0].toUpperCase() : "?";
}

export function findProfile(profiles, id) {
  return (profiles || []).find((profile) => profile.id === id) || null;
}

export function chatReadOnly(chat, profiles) {
  if (!chat || chat.helper) return false;
  const ids = [...(chat.user_profile_ids || []), ...(chat.ai_profile_ids || [])];
  return ids.some((id) => !(profiles || []).some((profile) => profile.id === id));
}

export function nextCharacter(chat, profiles) {
  const ids = chat.ai_profile_ids || [];
  const visible = (chat.messages || []).filter(m => !m.hidden);
  const last = visible.at(-1);
  if (ids.length > 1 && last?.role === "user") {
    for (const match of last.text.matchAll(/(?:^|\s)@([a-z0-9_]+)/gi)) {
      const matchId = ids.find(id => findProfile(profiles, id)?.handle === match[1].toLowerCase());
      if (matchId) return matchId;
    }
  }
  const previous = visible.findLast(m => ids.includes(m.speaker_id));
  return ids[(ids.indexOf(previous?.speaker_id) + 1) % ids.length];
}

export function chatProfiles(chat, profiles) {
  if (!chat) return { user: null, ai: null };
  return {
    user: findProfile(profiles, (chat.user_profile_ids || [])[0]),
    ai: findProfile(profiles, nextCharacter(chat, profiles)),
  };
}

export function shortcutMod(event, isMac) {
  return isMac ? event.metaKey : event.ctrlKey;
}

export function isMacPlatform(platform) {
  return /mac|iphone|ipad/i.test(platform || "");
}

export function canRegenerate(message) {
  return Boolean(message && (message.role === "assistant" || message.role === "user"));
}

function isDigit(char) {
  return Boolean(char && char >= "0" && char <= "9");
}

function isSingleStar(text, index) {
  return text[index] === "*" && text[index - 1] !== "*" && text[index + 1] !== "*";
}

function sceneOpen(text, index) {
  const next = text[index + 1];
  return isSingleStar(text, index) && Boolean(next) && next !== " " && !isDigit(text[index - 1]) && !isDigit(next);
}

function sceneClose(text, index) {
  const previous = text[index - 1];
  return isSingleStar(text, index) && Boolean(previous) && previous !== " " && !isDigit(previous) && !isDigit(text[index + 1]);
}

export function sceneParts(text) {
  const source = String(text || "");
  const parts = [];
  let index = 0;
  let plain = "";
  const flush = () => {
    if (!plain) return;
    parts.push({ kind: "speech", text: plain });
    plain = "";
  };
  while (index < source.length) {
    if (sceneOpen(source, index)) {
      let close = -1;
      for (let cursor = index + 1; cursor < source.length; cursor += 1) {
        if (sceneClose(source, cursor)) {
          close = cursor;
          break;
        }
      }
      if (close > index + 1) {
        flush();
        parts.push({ kind: "scene", text: source.slice(index + 1, close) });
        index = close + 1;
        continue;
      }
    }
    plain += source[index];
    index += 1;
  }
  flush();
  return parts;
}

function appendSpeech(node, text) {
  const source = String(text || "");
  const pattern = /\*\*([^*]+)\*\*/g;
  let last = 0;
  let match = pattern.exec(source);
  while (match) {
    if (match.index > last) node.append(document.createTextNode(source.slice(last, match.index)));
    const strong = document.createElement("strong");
    strong.textContent = match[1];
    node.append(strong);
    last = match.index + match[0].length;
    match = pattern.exec(source);
  }
  if (last < source.length) node.append(document.createTextNode(source.slice(last)));
}

export function fillMessage(node, text, scenes = true) {
  node.replaceChildren();
  if (!scenes) {
    if (text) appendSpeech(node, text);
    return node;
  }
  sceneParts(text).forEach((part) => {
    if (part.kind === "scene") {
      const span = document.createElement("span");
      span.className = "scene";
      span.textContent = part.text;
      node.append(span);
    } else {
      appendSpeech(node, part.text);
    }
  });
  return node;
}

function lastVisible(chat) {
  const visible = ((chat && chat.messages) || []).filter((message) => !message.hidden);
  return visible[visible.length - 1] || null;
}

function plainText(value) {
  return String(value || "").toLowerCase().normalize("NFD").replace(/\p{M}/gu, "");
}

function dayStart(date) {
  return new Date(date.getFullYear(), date.getMonth(), date.getDate());
}

export function formatMessageTime(ms, locale) {
  if (!ms) return "";
  return new Intl.DateTimeFormat(locale, { hour: "numeric", minute: "2-digit" }).format(new Date(ms));
}

export function formatFullTime(ms, locale) {
  if (!ms) return "";
  return new Intl.DateTimeFormat(locale, { dateStyle: "full", timeStyle: "short" }).format(new Date(ms));
}

// Native chat IDs include the creation time even before the first turn.
function chatTimestamp(chat) {
  const created = /^chat-(\d{13})-\d+$/.exec(chat.id)?.[1];
  return lastVisible(chat)?.created_at || chat.created_at || Number(created || 0);
}

export function chatRecency(chat, now = Date.now()) {
  const time = chatTimestamp(chat);
  const days = Math.round((dayStart(new Date(now)) - dayStart(new Date(time))) / 86400000);
  return { time, heading: days <= 0 ? "chatToday" : days === 1 ? "chatYesterday" : "chatEarlier" };
}

export function formatListTime(ms, locale, now = Date.now()) {
  if (!ms) return "";
  const date = new Date(ms);
  const days = Math.round((dayStart(new Date(now)) - dayStart(date)) / 86400000);
  if (days <= 0) return formatMessageTime(ms, locale);
  if (days === 1) return new Intl.RelativeTimeFormat(locale, { numeric: "auto" }).format(-1, "day");
  if (days < 7) return new Intl.DateTimeFormat(locale, { weekday: "short" }).format(date);
  return new Intl.DateTimeFormat(locale, { day: "numeric", month: "numeric", year: "2-digit" }).format(date);
}

export function chatRow(chat, profiles, { locale, imageLabel, now } = {}) {
  const { ai } = chatProfiles(chat, profiles);
  return {
    name: chat.name,
    initials: initials(ai ? ai.name : chat.name),
    persona: chat.ai_profile_ids?.length > 1 ? chat.ai_profile_ids.map(id => findProfile(profiles,id)?.name).filter(Boolean).join(", ") : ai ? [ai.name, ai.relationship].filter(Boolean).join(" · ") : "",
    preview: sceneParts(lastPreview(chat, imageLabel)).map((part) => part.text).join(""),
    time: formatListTime(chatTimestamp(chat), locale, now),
  };
}

export const CHAT_FILTERS = {
  all: () => true,
  waiting: (chat) => {
    const last = lastVisible(chat);
    return Boolean(last && last.role === "user");
  },
  images: (chat) => (chat.messages || []).some((message) => !message.hidden && message.image_path),
};

export function filterChats(chats, profiles, { query = "", filter = "all" } = {}) {
  const wanted = plainText(query).trim();
  const matches = CHAT_FILTERS[filter] || CHAT_FILTERS.all;
  return (chats || []).filter((chat) => {
    // The setup assistant has its own panel.
    if (chat.helper || !matches(chat)) return false;
    if (!wanted) return true;
    const row = chatRow(chat, profiles);
    return plainText(`${row.name}\n${row.persona}\n${row.preview}`).includes(wanted);
  });
}

export function conversationTitle(chat, profiles, fallback) {
  if (!chat) return { name: fallback, detail: "", initials: "" };
  const { ai } = chatProfiles(chat, profiles);
  if (chat.ai_profile_ids?.length > 1) {
    const members = chat.ai_profile_ids.map(id => findProfile(profiles,id)).filter(Boolean);
    return { name: chat.name, detail: members.map(p => "@" + (p.handle || p.name)).join(" "), initials: initials(chat.name) };
  }
  if (!ai) return { name: chat.name || fallback, detail: "", initials: initials(chat.name) };
  return {
    name: chat.name || ai.name,
    detail: [ai.name, ai.relationship].filter(Boolean).join(" · "),
    initials: initials(ai.name),
  };
}

function speakerLabels(userName, aiName) {
  return [userName, aiName, "User", "You"].map((name) => String(name || "").trim()).filter(Boolean);
}

function startsWithLabel(text, name) {
  const label = String(name || "").trim();
  if (!label || !text.startsWith(label)) return false;
  const rest = text.slice(label.length).replace(/^ /, "");
  return rest.startsWith(":");
}

function stripLeadingLabel(text, name) {
  const label = String(name || "").trim();
  if (!label) return text;
  for (const prefix of [`${label}:`, `${label} :`]) {
    if (text.startsWith(prefix)) return text.slice(prefix.length).replace(/^\s+/, "");
  }
  return text;
}

export function visibleReplyTurn(text, userName, aiName, finished = true) {
  const labels = speakerLabels(userName, aiName);
  let reply = stripLeadingLabel(String(text || "").replace(/^\s+/, ""), aiName);
  if (startsWithLabel(reply, userName) || startsWithLabel(reply, "User") || startsWithLabel(reply, "You")) {
    return { text: "", ended: true };
  }
  const lines = reply.split("\n");
  let offset = 0;
  for (let index = 0; index < lines.length; index += 1) {
    if (index > 0 && labels.some((label) => startsWithLabel(lines[index], label))) {
      return { text: reply.slice(0, offset).trim(), ended: true };
    }
    offset += lines[index].length + (index < lines.length - 1 ? 1 : 0);
  }
  if (!finished) {
    const line = reply.includes("\n") ? reply.slice(reply.lastIndexOf("\n") + 1) : reply;
    let hold = 0;
    for (const label of labels) {
      for (const marker of [`${label}:`, `${label} :`]) {
        if (marker.startsWith(line) && line.length < marker.length) {
          const newline = reply.length > line.length ? 1 : 0;
          hold = Math.max(hold, line.length + newline);
        }
      }
    }
    if (hold > 0) reply = reply.slice(0, reply.length - hold);
    return { text: reply, ended: false };
  }
  return { text: reply.trim(), ended: false };
}

const PANEL_KEY = "drph.panel";

export function readPanelHidden(storage, narrow = false) {
  const value = storage && storage.getItem(PANEL_KEY);
  if (value === "hidden") return true;
  if (value === "shown") return false;
  return Boolean(narrow);
}

export function storePanelHidden(storage, hidden) {
  storage.setItem(PANEL_KEY, hidden ? "hidden" : "shown");
}
