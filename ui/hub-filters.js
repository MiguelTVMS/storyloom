import { fill } from "./i18n.js";
import { setIconButton } from "./icons.js";
import { controlKit } from "./form-controls.js";

// Hugging Face values offered by the advanced Local search filters.
export const HUB_VALUES = {
  task: ["audio-text-to-text", "image-text-to-text", "image-text-to-image", "image-text-to-video", "visual-question-answering", "document-question-answering", "video-text-to-text", "visual-document-retrieval", "any-to-any", "depth-estimation", "image-classification", "object-detection", "image-segmentation", "text-to-image", "image-to-text", "image-to-image", "image-to-video", "unconditional-image-generation", "video-classification", "text-to-video", "zero-shot-image-classification", "mask-generation", "zero-shot-object-detection", "text-to-3d", "image-to-3d", "image-feature-extraction", "keypoint-detection", "video-to-video", "text-classification", "token-classification", "table-question-answering", "question-answering", "zero-shot-classification", "translation", "summarization", "feature-extraction", "text-generation", "fill-mask", "sentence-similarity", "text-ranking", "text-to-speech", "text-to-audio", "automatic-speech-recognition", "audio-to-audio", "audio-classification", "voice-activity-detection", "tabular-classification", "tabular-regression", "time-series-forecasting", "reinforcement-learning", "robotics", "graph-ml"],
  library: ["pytorch", "tf", "jax", "safetensors", "transformers", "peft", "gguf", "tensorboard", "diffusers", "onnx", "mlx", "stable-baselines3", "sentence-transformers", "ml-agents", "keras", "joblib", "tf-keras", "transformers.js", "coreml", "openvino", "timm", "adapter-transformers", "setfit", "tflite", "sample-factory", "microduck", "nemo", "flair", "rust", "litert", "sklearn", "fastai", "espnet", "executorch", "spacy", "bertopic", "litert-lm", "open_clip", "fasttext", "keras-hub", "speechbrain", "asteroid", "PaddleOCR", "llamafile", "allennlp", "paddlepaddle", "fairseq", "coreai", "stanza", "pyannote-audio", "optimum_habana", "unity-sentis", "span-marker", "optimum_graphcore", "paddlenlp", "dduf", "asimov", "unitree-rl", "univa"],
  license: ["apache-2.0", "mit", "other", "openrail", "creativeml-openrail-m", "cc-by-nc-4.0", "cc-by-4.0", "gemma", "openrail++", "llama2", "llama3", "llama3.1", "llama3.2", "cc-by-nc-sa-4.0", "bsd-3-clause", "cc-by-sa-4.0", "afl-3.0", "gpl-3.0", "agpl-3.0", "bigscience-bloom-rail-1.0", "bigscience-openrail-m", "artistic-2.0", "llama3.3", "bigcode-openrail-m", "cc", "cc-by-nc-nd-4.0", "cc0-1.0", "wtfpl", "unlicense", "bsd-2-clause", "bsl-1.0", "bsd", "llama4", "openmdw-1.1", "cc-by-sa-3.0", "gpl", "c-uda", "cc-by-2.0", "bsd-3-clause-clear", "cc-by-nc-2.0", "cdla-permissive-2.0", "cc-by-nd-4.0", "gpl-2.0", "apple-amlr", "cc-by-3.0", "cc-by-nc-3.0", "lgpl-3.0", "mpl-2.0", "cc-by-2.5", "fair-noncommercial-research-license", "cc-by-nc-sa-3.0", "odc-by", "osl-3.0", "cc-by-nc-nd-3.0", "pddl", "gfdl", "ecl-2.0", "ms-pl", "cc-by-nc-sa-2.0", "grok2-community", "apple-ascl", "deepfloyd-if-license", "etalab-2.0", "cdla-sharing-1.0", "epl-2.0", "eupl-1.2", "cdla-permissive-1.0", "odbl", "lgpl", "openmdw-1.0", "eupl-1.1", "zlib", "lgpl-2.1", "lppl-1.3c", "epl-1.0", "isc", "ncsa", "intel-research", "h-research", "lgpl-lr", "postgresql", "ofl-1.1"],
  language: ["en", "zh", "es", "fr", "ja", "de", "ko", "pt", "it", "ru", "ar", "hi", "tr", "vi", "pl", "th", "multilingual", "nl", "id", "sv"],
  apps: ["llama.cpp", "llama-app", "lmstudio", "jan", "drawthings", "diffusionbee", "joyfusion", "vllm", "ollama", "mlx-lm", "docker-model-runner", "lemonade", "sglang", "unsloth", "pi", "hermes-agent", "atomic-chat", "openclaw"],
  inference_provider: ["all", "deepinfra", "baseten", "cerebras", "featherless-ai", "fireworks-ai", "fal-ai", "cohere", "together", "coreweave", "digitalocean", "wavespeed", "parasail", "primeintellect", "liquid", "mistral", "replicate", "reka", "amazon-bedrock", "cloudflare", "hf-inference", "perplexity", "groq", "novita", "nscale", "openrouter", "ovhcloud", "publicai", "scaleway", "zai-org", "featherless", "fireworks", "z-ai", "nebius", "deepseek", "moonshotai", "tencent"],
};

export const HUB_SORTS = [
  ["recommended", "sortRecommended"], ["trending", "sortTrending"], ["downloads", "sortDownloads"], ["likes", "sortLikes"],
  ["likes30d", "sortLikes30d"], ["updated", "sortUpdated"], ["created", "sortCreated"], ["oldest", "sortOldest"],
  ["most_params", "sortMostParams"], ["least_params", "sortLeastParams"], ["id", "sortId"], ["id_desc", "sortIdDesc"],
];

// Matches FILTERS in crates/storyloom-core/src/hub_filters.rs.
export const HUB_FILTERS = [
  { key: "task", label: "filterTask", values: HUB_VALUES.task },
  { key: "library", label: "filterLibrary", values: HUB_VALUES.library },
  { key: "license", label: "filterLicense", values: HUB_VALUES.license },
  { key: "language", label: "filterLanguage", values: HUB_VALUES.language },
  { key: "min_parameters", label: "filterMinParameters", values: ["100M", "500M", "1B", "3B", "6B", "9B", "12B", "24B", "32B", "64B", "128B", "256B", "500B"] },
  { key: "max_parameters", label: "filterMaxParameters", values: ["500M", "1B", "3B", "6B", "9B", "12B", "24B", "32B", "64B", "128B", "256B", "500B"] },
  { key: "quantization", label: "filterQuantization", values: ["2-bit", "3-bit", "4-bit", "6-bit", "8-bit", "fp8", "awq", "gptq", "bitsandbytes", "nvfp4", "mxfp4"] },
  { key: "relation", label: "filterRelation", values: ["base", "adapter", "finetune", "quantized", "merge", "drafter"] },
  { key: "base_model", label: "filterBaseModel" },
  { key: "author", label: "filterAuthor" },
  { key: "apps", label: "filterApps", values: HUB_VALUES.apps },
  { key: "hardware", label: "filterHardware", values: ["rtx-4090", "rtx-5090", "a100-80gb", "h100", "apple-m4-max-64gb"] },
  { key: "inference_provider", label: "filterInferenceProvider", values: HUB_VALUES.inference_provider },
  { key: "inference", label: "filterInference", choices: [["warm", "inferenceWarm"], ["cold", "inferenceCold"], ["frozen", "inferenceFrozen"]] },
  { key: "deploy", label: "filterDeploy", values: ["endpoints_compatible", "deploy:azure", "deploy:sagemaker"] },
  { key: "tags", label: "filterTags", values: ["moe", "decision-model", "merge", "4-bit", "8-bit", "custom_code", "eval-results", "co2_eq_emissions"] },
  { key: "dataset", label: "filterDataset" },
  { key: "paper", label: "filterPaper" },
  { key: "region", label: "filterRegion", choices: [["us", "regionUs"], ["eu", "regionEu"]] },
  { key: "gated", label: "filterGated", choices: [["false", "gatedNo"], ["true", "gatedYes"]] },
  { key: "created_after", label: "filterCreatedAfter", type: "date" },
  { key: "created_before", label: "filterCreatedBefore", type: "date" },
  { key: "repo", label: "filterRepo" },
  { key: "min_downloads", label: "filterMinDownloads", type: "number" },
  { key: "min_likes", label: "filterMinLikes", type: "number" },
  { key: "updated_after", label: "filterUpdatedAfter", type: "date" },
];

// The Advanced filters control of Local model search.
export function createHubFilters({ document, get, copy, onApply }) {
  const kit = controlKit(document);
  const { element, option } = kit;
  const toggle = get("search-advanced");
  const panel = get("search-filters");
  const inputs = {};
  const labels = {};
  const clear = kit.button("search-filters-clear", "cancel", "", () => {
    reset();
    submit();
  });
  clear.classList.add("quiet");
  const apply = kit.button("search-filters-apply", "search", "", () => submit(), true);

  const fields = HUB_FILTERS.map((field) => {
    const id = `search-filter-${field.key.replaceAll("_", "-")}`;
    const name = copy()[field.label];
    const input = field.choices
      ? kit.select(id, name, [], "", () => count(), { submit })
      : kit.input(id, name, "", () => count(), { type: field.type || "text", min: field.type === "number" ? 0 : undefined, submit });
    const holder = kit.field(name, input, "search-filter");
    if (field.values) {
      const list = element("datalist", { id: `${id}-values` }, field.values.map((value) => element("option", { value })));
      input.setAttribute("list", list.id);
      holder.append(list);
    }
    input.addEventListener(field.choices ? "input" : "change", count);
    inputs[field.key] = input;
    labels[field.key] = holder.children[0];
    return holder;
  });
  const picker = kit.select("filter-field", copy().advancedFilters, [], "", () => choose());
  const pills = element("div", { className:"editor-pills" });
  const choose = () => fields.forEach((field, index) => {
    field.hidden = HUB_FILTERS[index].key !== picker.value;
  });
  panel.after?.(pills);
  panel.replaceChildren(picker, element("div", { className: "search-filter-grid" }, fields), element("div", { className: "actions" }, [clear, apply]));

  function values() {
    return Object.fromEntries(Object.entries(inputs).map(([key, input]) => [key, String(input.value || "").trim()]).filter(([, value]) => value));
  }

  function count() {
    const used = Object.keys(values()).length;
    pills.replaceChildren();
    for (const [key, value] of Object.entries(values())) {
      const pill = element("div", {className:"trait"});
      const edit = element("button", {type:"button", textContent:labels[key].textContent + " · " + (inputs[key].selectedOptions?.[0]?.textContent || value)});
      edit.addEventListener("click", () => {
        picker.value = key;
        choose();
        open(true);
        inputs[key].focus();
      });
      const remove = kit.button("", "cancel", copy().delete + " " + labels[key].textContent, () => {
        inputs[key].value = "";
        count();
        submit();
      });
      pill.append(edit, remove);
      pills.append(pill);
    }
    toggle.textContent = used ? fill(copy().advancedFiltersCount, { count: used }) : copy().advancedFilters;
  }

  function open(shown) {
    panel.hidden = !shown;
    toggle.setAttribute("aria-expanded", String(shown));
  }

  function reset() {
    for (const input of Object.values(inputs)) input.value = "";
    count();
  }

  function relabel() {
    const words = copy();
    const selected = picker.value;
    picker.replaceChildren(...HUB_FILTERS.map(field => option(field.key, words[field.label])));
    picker.value = selected || HUB_FILTERS[0].key;
    picker.setAttribute("aria-label", words.advancedFilters);
    choose();
    for (const field of HUB_FILTERS) {
      labels[field.key].textContent = words[field.label];
      const input = inputs[field.key];
      input.setAttribute("aria-label", words[field.label]);
      if (!field.choices) continue;
      const value = input.value;
      input.replaceChildren(
        option("", words.filterAny),
        ...field.choices.map(([id, label]) => option(id, words[label])),
      );
      input.value = value;
    }
    setIconButton(clear, "cancel", words.clearFilters);
    setIconButton(apply, "search", words.applyFilters);
    count();
  }

  toggle.addEventListener("click", () => open(panel.hidden));
  function submit() {
    open(false);
    toggle.focus();
    onApply();
  }

  open(false);
  relabel();

  return {
    values,
    reset,
    relabel,
    show(local) {
      toggle.hidden = !local;
      pills.hidden = !local;
      if (!local) open(false);
    },
  };
}
