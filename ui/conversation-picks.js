import { conversationCopy } from "./conversation-copy.js";
import { fill } from "./i18n.js";
import { conversationPicks, modelOptionsFor, tierLabel } from "./model-options.js";
import { formatSize } from "./model-view.js";
import { controlKit } from "./provider-controls.js";

const TIER_NOTES = { comfortable: "pickComfortableNote", balanced: "pickBalancedNote", most: "pickMostNote" };

// Memory is sold in powers of two, as on the Hardware page.
export function memoryText(bytes, locale) {
  return `${((bytes || 0) / 1024 ** 3).toLocaleString(locale, { maximumFractionDigits: 1 })} GB`;
}

export function picksSummary(machine, copy, locale) {
  const values = { ram: memoryText(machine.ram_bytes, locale), gpu: machine.gpu || "", gpuMemory: memoryText(machine.gpu_bytes, locale), budget: memoryText(machine.budget_bytes, locale) };
  if (machine.gpu && machine.gpu_bytes) return fill(copy.picksMachineGpu, values);
  if (machine.gpu) return fill(copy.picksMachineGpuUnknown, values);
  return fill(copy.picksMachineCpu, values);
}

// Three conversation models sized for this computer, each with a button to use or download it.
export function createConversationPicks({ document, get, id, copy, locale, onUse, onDownload }) {
  const { element, button, row } = controlKit(document);
  let shown = "";

  function show({ models, current, downloading = "", visible = true }) {
    const host = get(id);
    const list = get(`${id}-list`);
    const c = copy();
    const language = locale();
    const words = conversationCopy(language);
    const picks = modelOptionsFor("conversation", language).map((item) => ({ item, model: (models || []).find((model) => model.spec.id === item.spec.id) }));
    host.hidden = !visible || picks.some(({ model }) => !model || model.supported === false);
    if (host.hidden) return;
    const { machine } = conversationPicks();
    const key = JSON.stringify([language, machine, current, downloading, picks.map(({ item, model }) => [item.spec.id, item.memory_bytes, model.installed])]);
    if (key === shown) return;
    shown = key;
    get(`${id}-summary`).textContent = picksSummary(machine, c, language);
    list.replaceChildren(...picks.map(({ item, model }) => {
      const modelId = item.spec.id;
      const name = item.spec.name;
      const inUse = modelId === current;
      const state = downloading === modelId ? c.downloadRunning : model.installed ? c.installed : c.notInstalled;
      const facts = [tierLabel(item.tier, c), fill(c.pickSize, { size: formatSize(item.spec.size_bytes, language) }), fill(c.pickMemory, { memory: formatSize(item.memory_bytes, language) }), state];
      const actions = [];
      if (inUse) actions.push(element("span", { className: "conversation-in-use", textContent: words.chosen }));
      else actions.push(button(`${id}-use-${item.tier}`, "check", fill(words.choose, { model: name }), () => onUse(modelId)));
      if (!model.installed) {
        const download = button(`${id}-download-${item.tier}`, "downloads", fill(c.pickDownload, { model: name }), () => onDownload(modelId));
        download.disabled = Boolean(downloading);
        actions.push(download);
      }
      const controls = element("span", { className: "conversation-pick-actions" }, actions);
      const line = row("chats", name, facts.join(" · "), [controls], `setting conversation-choice${inUse ? " in-use" : ""}`);
      line.children[1].append(element("span", { className: "note", textContent: c[TIER_NOTES[item.tier]] }));
      line.setAttribute("role", "listitem");
      return line;
    }));
  }

  return { show };
}
