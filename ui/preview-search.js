import { previewPage, previewProviders } from "./conversation-providers.js";
import { modelOptionsFor } from "./model-options.js";
import { SEARCH_CATEGORIES } from "./model-search.js";
import { MODEL_TYPES, modelMatchesType } from "./model-view.js";
import { previewRemoteModels } from "./network.js";
import { servingProviders } from "./provider-controls.js";

const matches = (query, ...fields) => {
  const text = fields.join(" ").toLowerCase();
  return String(query || "").toLowerCase().split(/\s+/).filter(Boolean).every((word) => text.includes(word));
};

const PREVIEW_OUTPUTS = { image_generation: "image", audio: "speech", embedding: "embeddings", guard: "classification" };

function previewDetails(type) {
  return {
    description: "A preview model served by OpenRouter.", author: "example", created: "2025-03-04T00:00:00.000Z",
    inputs: ["text"], outputs: [PREVIEW_OUTPUTS[type] || "text"],
  };
}

function found(provider, id, name, extra) {
  return {
    id, provider: provider.id, provider_name: provider.name, provider_label: provider.label, provider_kind: provider.kind,
    name, description: "", action: "use", compatible: true, reason: "", url: "", ...extra,
  };
}

// The preview copy of the scoped model search in storyloom-core.
export async function previewSearch(state, request, invoke) {
  const type = request.type;
  if (!MODEL_TYPES.includes(type)) throw new Error(`unknown model type: ${type}`);
  const providers = servingProviders(previewProviders(state, { action: "status" }), type);
  const chosen = providers.filter((item) => !request.provider || item.id === request.provider);
  if (request.provider && !chosen.length) throw new Error(`the ${request.provider} provider is not available for ${type}`);
  const category = SEARCH_CATEGORIES[type];
  const results = [];
  const problems = [];
  for (const provider of chosen) {
    if (provider.kind === "local") {
      const installed = state.optionModels || [];
      const filtered = Object.keys(request.filters || {}).length > 0;
      const options = filtered ? [] : modelOptionsFor(type, state.settings?.language || "en-US");
      for (const item of options) {
        if (!matches(request.query, item.spec.name, item.repo) || (request.format && (["image", "audio"].includes(item.spec.format) ? "gguf" : item.spec.format) !== request.format)) continue;
        const here = installed.includes(item.spec.id);
        results.push(found(provider, item.spec.id, item.spec.name, {
          description: item.repo,
          url: `https://huggingface.co/${item.repo}`,
          action: here ? "use" : "download",
          option: { type, tier: item.tier, model_id: item.spec.id, name: item.spec.name, format: item.spec.format, repo: item.repo, size_bytes: item.spec.size_bytes, license: item.license, license_url: item.license_url, terms_required: item.terms_required, memory_bytes: item.memory_bytes, installed: here },
        }));
      }
      const hits = type === "audio" && !filtered ? [] : await invoke(request.query ? "search_models" : "recommend_models", { query: request.query, category, format: request.format || null, sort: request.sort });
      for (const hit of hits) {
        if (options.some((item) => item.repo === hit.repo) || !matches(request.query, hit.repo, hit.description)) continue;
        const listed = type === "audio" || type === "guard";
        results.push(found(provider, hit.repo, hit.name, {
          description: hit.description, action: "download", hit, url: `https://huggingface.co/${hit.repo}`, compatible: !listed, reason: listed ? "listed_only" : "",
        }));
      }
      continue;
    }
    if (provider.kind === "network") {
      if (!state.network?.enabled) problems.push({ provider: provider.id, provider_name: provider.name, provider_label: provider.label, message: "turn on model sharing first" });
      for (const model of previewRemoteModels(state)) {
        const { id, name, filename } = model.spec;
        if (!modelMatchesType(model, type) || !matches(request.query, name, id)) continue;
        results.push(found(provider, id, name, { description: filename, remote: { id, model: filename, name, vision: false, context: null, kind: type, details: { format: model.spec.format, size_bytes: model.spec.size_bytes } } }));
      }
      continue;
    }
    try {
      const models = previewProviders(state, provider.kind === "cli" ? { action: "cli_models", tool: provider.id } : { action: "models", provider: provider.id, type });
      for (const model of models) {
        if (!matches(request.query, model.name, model.model)) continue;
        const blind = type === "image_recognition" && !model.vision;
        const hosted = provider.id === "openrouter" ? { ...model, details: previewDetails(type) } : model;
        results.push(found(provider, model.id, model.name, { description: model.model, hosted, url: previewPage(state, provider.id, model.model, type), compatible: !blind, reason: blind ? "no_vision" : "" }));
      }
    } catch (err) {
      problems.push({ provider: provider.id, provider_name: provider.name, provider_label: provider.label, message: err.message });
    }
  }
  results.sort((left, right) => Number(!left.compatible) - Number(!right.compatible));
  return { type, category, providers, results, problems };
}
