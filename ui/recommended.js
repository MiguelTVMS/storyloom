import { behaviorField, behaviorValue, hasSlider, showBehavior, syncBehavior } from "./behavior-fields.js";
import { fill } from "./i18n.js";
import { localizeError } from "./core-errors.js";
import { formatSize, isExternalModel } from "./model-view.js";
import { typeModel } from "./model-settings.js";
import { optionSettings, optionTypeModel } from "./model-options.js";

// Matches crates/storyloom-core/src/recommended.json.
export const RECOMMENDED = [
  {
    "kind": "embedding",
    "name": "multilingual-e5-small",
    "repo": "intfloat/multilingual-e5-small",
    "file": null,
    "format": "embedding",
    "model_id": "hf:embed:intfloat/multilingual-e5-small",
    "size_bytes": 492421556,
    "license": "MIT",
    "license_url": null,
    "terms_required": false,
    "settings": {
      "embedding_query_prefix": "query: ",
      "embedding_passage_prefix": "passage: ",
      "embedding_max_length": 512,
      "embedding_pooling": "mean"
    }
  },
  {
    "kind": "guard",
    "name": "Llama Guard 3 1B (Q8_0)",
    "repo": "QuantFactory/Llama-Guard-3-1B-GGUF",
    "file": "Llama-Guard-3-1B.Q8_0.gguf",
    "format": "gguf",
    "model_id": "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
    "size_bytes": 1600166400,
    "license": "Llama 3.2 Community License",
    "license_url": "https://dev.meta.ai/llama/llama3_2/license",
    "terms_required": true,
    "settings": {
      "guard_temperature": 0.0,
      "guard_max_tokens": 20,
      "guard_context_length": 4096
    }
  }
];
export const RECOMMENDED_DEFAULTS = Object.assign(
  { guard_model_id: "" },
  ...RECOMMENDED.map((item) => item.settings),
);

const numeric = (key) => {
  const { label, min, max, step } = behaviorField(key);
  return { key, label, kind: "number", min, max, step };
};

export const TYPE_FIELDS = {
  embedding: [
    { key: "embedding_query_prefix", label: "embeddingQueryPrefix", kind: "text" },
    { key: "embedding_passage_prefix", label: "embeddingPassagePrefix", kind: "text" },
    numeric("embedding_max_length"),
    { key: "embedding_pooling", label: "embeddingPooling", kind: "choice", options: [["mean", "poolingMean"], ["cls", "poolingCls"], ["last", "poolingLast"]] },
  ],
  guard: [
    numeric("guard_temperature"),
    numeric("guard_max_tokens"),
    numeric("guard_context_length"),
  ],
};

export function fieldId(key) {
  return `type-${key.replaceAll("_", "-")}`;
}

export function recommendationFor(kind) {
  return RECOMMENDED.find((item) => item.kind === kind) || null;
}

export function fieldValue(field, raw) {
  const fallback = RECOMMENDED_DEFAULTS[field.key];
  if (field.kind === "text") return [...String(raw ?? "")].slice(0, 200).join("");
  if (field.kind === "choice") return field.options.some(([value]) => value === raw) ? raw : fallback;
  return behaviorValue(field, String(raw ?? "").trim(), fallback);
}

function shownValue(field, value, copy) {
  if (field.kind === "choice") return copy[field.options.find(([id]) => id === value)?.[1]] || String(value);
  if (field.kind === "text") return value === "" ? copy.noPrefix : `"${value}"`;
  return String(value);
}

// The Llama Guard builds that carry Meta's license terms.
export function metaTerms(repo) {
  const known = RECOMMENDED.find((item) => item.terms_required && item.repo.toLowerCase() === String(repo || "").toLowerCase());
  if (known) return { license: known.license, url: known.license_url };
  const compact = String(repo || "").toLowerCase().replace(/[^a-z0-9]/g, "");
  const families = [
    ["llamaguard4", "Llama 4 Community License", "llama4"],
    ["llamaguard31b", "Llama 3.2 Community License", "llama3_2"],
    ["llamaguard3", "Llama 3.1 Community License", "llama3_1"],
    ["llamaguard2", "Llama 3 Community License", "llama3"],
  ];
  const found = families.find(([name]) => compact.includes(name));
  return found ? { license: found[1], url: `https://dev.meta.ai/llama/${found[2]}/license` } : null;
}

export function termsText(license, copy) {
  return fill(copy.metaTerms, { license });
}

export function guardStatus(models, settings, copy, optionsLocale = "") {
  const active = optionsLocale ? optionTypeModel(models, settings, "guard", optionsLocale) : typeModel(models, settings, "guard");
  if (settings.guard_model_id && !active?.installed) return copy.guardMissing;
  return active ? fill(copy.guardOn, { model: active.spec.name }) : copy.guardOff;
}

export function createRecommendation({ get, make, copy, locale, hooks, icon, appOptions = false, searchable = !appOptions }) {
  let kind = "";
  let busy = "";
  let shown = "";
  let result = { kind: "", text: "" };

  function renderTerms(node, terms) {
    const c = copy();
    node.hidden = !terms;
    if (!terms) return;
    node.querySelector("[data-terms]").textContent = termsText(terms.license, c);
    const link = node.querySelector("a");
    link.href = terms.url;
    link.textContent = c.readLicense;
  }

  function write(field, value) {
    const id = fieldId(field.key);
    if (field.kind === "number" && hasSlider(field.key)) showBehavior(get, id, value);
    else get(id).value = value;
  }

  function show(type, models, settings) {
    const item = recommendationFor(type);
    get("recommended-model").hidden = !item;
    for (const name of Object.keys(TYPE_FIELDS)) get(`setup-${name}-settings`).hidden = name !== type;
    get("setup-guard-row").hidden = type !== "guard";
    if (!item) return;
    const c = copy();
    const language = locale();
    kind = type;
    const chosen = settings[`${type}_model_id`] || "";
    const hosted = isExternalModel(chosen);
    get("recommended-model").hidden = Boolean(chosen);
    get("embedding-max-length-row").hidden = hosted;
    get("embedding-pooling-row").hidden = hosted;
    const installed = (models || []).some((model) => model.spec.id === item.model_id && model.installed);
    get("recommended-heading").textContent = c.recommendedModel;
    get("recommended-name").textContent = [item.name, formatSize(item.size_bytes, language), item.license, installed ? c.installed : ""].filter(Boolean).join(" · ");
    get("recommended-repo").textContent = item.repo;
    const fields = TYPE_FIELDS[type];
    get("recommended-applies").textContent = fill(c.recommendedApplies, {
      settings: fields.map((field) => fill(c.settingValue, { label: c[field.label], value: shownValue(field, item.settings[field.key], c) })).join(" · "),
    });
    renderTerms(get("recommended-terms"), metaTerms(item.repo));
    const button = get("install-recommended");
    icon(button, "downloads", busy === type ? c.installingRecommended : c.installRecommended);
    button.disabled = Boolean(busy);
    button.hidden = installed;
    icon(get("browse-recommended"), "search", c.findOtherModels);
    if (!searchable) get("browse-recommended").hidden = true;
    const note = get("recommended-result");
    const applied = settings[`${type}_model_id`] === item.model_id && fields.every((field) => settings[field.key] === item.settings[field.key]);
    note.textContent = result.kind !== type ? "" : result.text ? localizeError(result.text, language) : (applied ? c.recommendedDone : "");
    note.hidden = !note.textContent;
    if (type === "guard") get("guard-hint").textContent = `${c.guardHint} ${guardStatus(models, settings, c, appOptions ? language : "")}`;
    const own = hosted && type === "embedding"
      ? { embedding_query_prefix: chosen.toLowerCase().includes("e5") ? "query: " : "", embedding_passage_prefix: chosen.toLowerCase().includes("e5") ? "passage: " : "" }
      : appOptions ? optionSettings(type, chosen) : {};
    const suggested = { ...item.settings, ...own };
    const next = JSON.stringify([type, language, fields.map((field) => settings[field.key]), own]);
    if (next === shown) return;
    shown = next;
    for (const field of fields) {
      const id = fieldId(field.key);
      const input = get(id);
      get(`${id}-label`).textContent = c[field.label];
      get(`${id}-default`).textContent = fill(c.recommendedValue, { value: shownValue(field, suggested[field.key], c) });
      if (field.kind === "choice") {
        input.replaceChildren(...field.options.map(([value, label]) => {
          const option = make("option");
          option.value = value;
          option.textContent = c[label];
          return option;
        }));
      }
      write(field, settings[field.key] ?? RECOMMENDED_DEFAULTS[field.key]);
    }
  }

  async function install() {
    if (busy || !kind) return;
    const wanted = kind;
    busy = wanted;
    result = { kind: "", text: "" };
    hooks.redraw();
    try {
      await hooks.install(wanted);
      result = { kind: wanted, text: "" };
    } catch (err) {
      const text = String(err?.message || err);
      if (text && !/download paused|download stopped|download cancelled/.test(text)) result = { kind: wanted, text };
    } finally {
      busy = "";
      shown = "";
      hooks.redraw();
    }
  }

  function openLink(event) {
    event.preventDefault();
    hooks.openLink(event.currentTarget.href);
  }

  get("install-recommended").addEventListener("click", install);
  get("browse-recommended").addEventListener("click", () => hooks.browse(kind));
  get("recommended-terms").querySelector("a").addEventListener("click", openLink);
  get("search-terms").querySelector("a").addEventListener("click", openLink);
  // The values on the form, which Save stores.
  function changes(type) {
    const fields = TYPE_FIELDS[type] || [];
    const next = {};
    for (const field of fields) {
      next[field.key] = fieldValue(field, get(fieldId(field.key)).value);
      write(field, next[field.key]);
    }
    return next;
  }

  for (const field of Object.values(TYPE_FIELDS).flat()) {
    const id = fieldId(field.key);
    if (field.kind !== "number" || !hasSlider(field.key)) continue;
    syncBehavior(get, id);
  }

  return { show, install, changes, showTerms: (repo) => renderTerms(get("search-terms"), metaTerms(repo)) };
}
