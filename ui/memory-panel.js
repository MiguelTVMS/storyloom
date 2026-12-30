import { fill } from "./i18n.js";

function memoryIdToken(text) {
  return /^memory-[A-Za-z0-9-]+$/.test(String(text || "").trim());
}

export function readableMemoryText(text) {
  const parts = [];
  for (const raw of String(text || "").split("|")) {
    let part = raw.trim();
    part = part.replace(/^(past|current):\s*/i, "").trim();
    if (!part || memoryIdToken(part) || /^(past|current)$/i.test(part)) continue;
    if (part.includes("memory-")) return "";
    parts.push(part);
  }
  return parts.length === 1 ? parts[0] : "";
}

export function readableMemoryList(memories) {
  const kept = [];
  for (const memory of memoryRows(memories)) {
    if (memory.stale || memory.superseded) continue;
    const text = readableMemoryText(memory.text);
    if (!text) continue;
    const same = kept.find((item) => item.text.toLowerCase() === text.toLowerCase());
    if (same) {
      if (same.tense === "past" && memory.tense !== "past") {
        same.tense = "current";
        same.id = memory.id;
      }
      continue;
    }
    kept.push({ ...memory, text });
  }
  return {
    current: kept.filter((memory) => memory.tense !== "past"),
    past: kept.filter((memory) => memory.tense === "past"),
  };
}

export function memoryRows(memories) {
  return (memories || []).map((memory) => ({
    id: memory.id,
    text: memory.text,
    kind: memory.kind || "fact",
    scope: memory.scope || "chat",
    persona_id: memory.persona_id || null,
    pinned: Boolean(memory.pinned),
    origin: memory.origin === "model" || (!memory.origin && memory.user_edited === false) ? "model" : "user",
    superseded: Boolean(memory.superseded_by),
    stale: Boolean(memory.stale),
    tense: memory.tense === "past" ? "past" : "current",
    sources: memory.source_message_ids || [],
    createdAt: memory.created_at || 0,
  }));
}

export function profilesUsingBank(profiles, bankId) {
  return (profiles || []).filter((profile) => profile.memory_bank_id === bankId);
}

export function bankUsageText(profiles, bankId, copy) {
  const names = profilesUsingBank(profiles, bankId).map((profile) => profile.name);
  if (!names.length) return copy.bankUnused;
  return fill(copy.bankUsedBy, { names: names.join(", ") });
}

export function setupSwitches(setup) {
  return {
    summarization: Boolean(setup && setup.summarization),
    memoryExtraction: Boolean(setup && setup.memory_extraction),
    embeddingSearch: Boolean(setup && setup.embedding_search),
    historyFallback: Boolean(setup && setup.history_fallback),
    compressionPrompt: (setup && setup.compression_prompt) || "",
  };
}
