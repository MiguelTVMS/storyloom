import { fill } from "./i18n.js";

export function replyActivity(phase, copy) {
  const raw = String(phase || "");
  const split = raw.indexOf(":");
  const name = split === -1 ? raw : raw.slice(0, split);
  const detail = split === -1 ? "" : raw.slice(split + 1);
  if (name === "loading") {
    const label = copy.loadingModel || "";
    const percent = Number(detail);
    const text = detail !== "" && Number.isFinite(percent)
      ? fill(copy.loadingModelProgress || "", { percent: Math.max(0, Math.min(100, Math.round(percent))) })
      : label;
    return { phase: "loading", text };
  }
  if (name === "thinking") return { phase: "thinking", text: copy.thinking || "" };
  if (name === "waiting") return { phase: "waiting", text: copy.waitingForModel || "" };
  if (name === "waiting-memory") return { phase: "waiting", text: copy.waitingForMemory || "" };
  return { phase: "", text: "" };
}

export function replyActivityText(phase, copy) {
  return replyActivity(phase, copy).text;
}
