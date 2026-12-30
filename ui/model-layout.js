import { iconSvg, setIconButton } from "./icons.js";
import { LISTED_MODEL_TOOLS, MODEL_TOOLS, MODEL_TYPES, modelTypeLabel } from "./model-view.js";

const TYPE_ICONS = {
  conversation: "chats",
  image_recognition: "vision",
  image_generation: "image-generation",
  audio: "audio",
  embedding: "memory",
  guard: "key",
};

// Icon buttons on the Models screen: [id, icon, label].
export const MODEL_ACTIONS = [
  ["open-search", "search", "searchTypeModels"],
  ["download-model", "downloads", "download"],
  ["use-recommended-context", "rollback", "useRecommendedContext"],
  ["media-reset", "rollback", "useRecommendedContext"],
  ["save-setup", "save", "saveSetup"],
  ["reindex-embeddings", "regenerate", "reindex"],
  ["enable-mocks", "check", "useMocks"],
  ["search-back", "previous", "searchBack"],
];

export function labelModelActions(get, copy) {
  for (const [id, icon, label] of MODEL_ACTIONS) setIconButton(get(id), icon, copy[label]);
}

function mark(node, active) {
  node.classList.toggle("active", active);
  if (active) node.setAttribute("aria-current", "true");
  else node.removeAttribute("aria-current");
}

// One list for every model type and tool, so none of them is tucked away.
export function renderModelList(document, get, { panel, mode, type, searchType, copy, onType }) {
  const list = get("models");
  const shown = panel === "search" ? searchType : panel === "model" && mode === "setup" ? type : "";
  const key = MODEL_TYPES.map((name) => modelTypeLabel(name, copy)).join("|");
  if (list.dataset.labels !== key) {
    list.dataset.labels = key;
    list.replaceChildren(...MODEL_TYPES.map((name) => {
      const button = document.createElement("button");
      button.type = "button";
      button.id = `model-type-${name}`;
      button.className = "rail-link";
      button.dataset.modelType = name;
      const icon = document.createElement("span");
      icon.innerHTML = iconSvg(TYPE_ICONS[name]);
      const label = document.createElement("span");
      label.textContent = modelTypeLabel(name, copy);
      button.append(icon, label);
      button.addEventListener("click", () => onType(name));
      return button;
    }));
  }
  for (const name of MODEL_TYPES) mark(get(`model-type-${name}`), name === shown);
  for (const name of MODEL_TOOLS) get(`${name}-panel`).hidden = panel !== name;
  for (const name of LISTED_MODEL_TOOLS) mark(get(`open-${name}`), panel === name);
  get("open-search").hidden = panel !== "model" || mode !== "setup";
}

const CARDS = {
  "setup-behavior": ["setup-gpu-field", "model-thinking-field", "setup-context-row", "setup-context-field", "setup-sampling", "setup-image", "setup-audio", "setup-embedding-row", "setup-embedding-settings", "setup-guard-row", "setup-guard-settings"],
  "setup-duties": ["setup-tasks", "setup-recognition", "setup-compression-field"],
};

// Hides each configuration card that has nothing to show.
export function syncSetupCards(get) {
  get("setup-gpu-rows").hidden = get("setup-gpu-field").hidden;
  for (const [card, parts] of Object.entries(CARDS)) get(card).hidden = parts.every((id) => get(id).hidden);
}
