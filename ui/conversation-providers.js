import { MODEL_TYPES } from "./model-view.js";

// The preview copy of the conversation providers. The desktop app reads the same shape from storyloom-core.

const SECRETS = ["api_key", "wallet_key", "client_secret"];

function method(id, fields = [], browser = false) {
  return {
    id,
    browser,
    fields: fields.map((name) => ({
      id: name.replace("?", ""),
      secret: SECRETS.includes(name),
      optional: name.endsWith("?"),
    })),
  };
}

const KEY = method("api_key", ["api_key"]);
const ENV = method("environment");
const WEB = method("oauth", [], true);
const FILES = ["certificate_file", "key_file"];
const IDENTITY = ["identity_provider_id", "service_account_id"];
const wallet = (id) => method(id, ["wallet_key"]);

function preset(id, name, base_url, environment, methods, topK = true) {
  return { id, name, base_url, environment, methods, topK };
}

export const PREVIEW_PRESETS = [
  preset("openai", "OpenAI", "https://api.openai.com/v1", "OPENAI_API_KEY", [
    KEY, ENV, WEB,
    method("workload", ["token_file", ...IDENTITY]),
    method("x509", [...FILES, ...IDENTITY]),
    method("mtls", ["api_key", ...FILES]),
  ], false),
  preset("openrouter", "OpenRouter", "https://openrouter.ai/api/v1", "OPENROUTER_API_KEY", [
    WEB, KEY, ENV, method("workload", ["token_file", "federation_policy_id"]),
  ]),
  preset("groq", "Groq", "https://api.groq.com/openai/v1", "GROQ_API_KEY", [KEY, ENV], false),
  preset("together", "Together", "https://api.together.ai/v1", "TOGETHER_API_KEY", [KEY, ENV]),
  preset("venice", "Venice", "https://api.venice.ai/api/v1", "VENICE_API_KEY", [
    KEY, ENV, wallet("x402_base"), wallet("x402_solana"), wallet("staked_wallet"),
  ]),
  preset("nanogpt", "NanoGPT", "https://api.nano-gpt.com/api/v1", "NANOGPT_API_KEY", [
    WEB, method("device", [], true), KEY, ENV,
  ]),
  preset("huggingface", "Hugging Face", "https://router.huggingface.co/v1", "HF_TOKEN", [
    KEY, ENV, method("hf_cli"),
    method("oauth", ["client_id"], true),
    method("device", ["client_id"], true),
    method("token_exchange", ["client_id", "client_secret", "member_email"]),
  ]),
  preset("custom", "Custom", "", "", [
    KEY,
    method("environment", ["variable"]),
    method("header", ["header_name", "api_key"]),
    method("oauth", ["authorize_url", "token_url", "client_id", "scope?"], true),
    method("client_credentials", ["token_url", "client_id", "client_secret", "scope?"]),
    method("certificate", FILES),
    method("none"),
  ]),
];

const TOOLS = [
  { id: "claude", name: "Claude Code", acp: false, login_command: "claude auth login" },
  { id: "codex", name: "Codex", acp: false, login_command: "codex login" },
  { id: "grok", name: "Grok Build", acp: true, login_command: "grok login" },
];

function store(state) {
  // The preview already holds local models, like an existing install, unless it starts fresh.
  state.providers ||= {
    connections: {},
    registered: state.fresh ? {} : { local: { enabled: true, label: "", off_types: [], venice_prompt: false } },
    models: [],
    login: null,
    waiting: null,
    tools: { claude: { found: true, logged_in: true }, codex: { found: true, logged_in: false }, grok: { found: true, logged_in: true } },
  };
  const network = state.network;
  if (!state.providers.networkRemoved && (network?.enabled || network?.allowed?.length)) remember(state.providers, "network");
  return state.providers;
}

// Registers Local network when model sharing is turned on.
export function previewSharingStarted(state) {
  const saved = store(state);
  saved.networkRemoved = false;
  remember(saved, "network");
}

function findPreset(id) {
  const found = PREVIEW_PRESETS.find((item) => item.id === id);
  if (!found) throw new Error(`unknown API provider: ${id}`);
  return found;
}

function sampling(item, saved) {
  if (item.id === "openai" && saved?.method === "oauth") return [];
  return ["temperature", "top_p", ...(item.topK ? ["top_k"] : []), "max_tokens"];
}

function parts(id) {
  const match = /^(api|cli):([^:]+):(.+)$/.exec(String(id || ""));
  if (!match) throw new Error("that model id is incomplete");
  return { source: match[1], owner: match[2], model: match[3] };
}

const HOSTED_TYPES = ["conversation", "image_recognition"];
const EVERY = [
  { id: "local", kind: "local", name: "Local" },
  { id: "network", kind: "network", name: "Local network" },
  ...PREVIEW_PRESETS.map(({ id, name }) => ({ id, kind: "api", name })),
  ...TOOLS.map(({ id, name }) => ({ id, kind: "cli", name })),
];

function known(id) {
  const found = EVERY.find((item) => item.id === id);
  if (!found) throw new Error(`unknown provider: ${id}`);
  return found;
}

function registered(saved, id) {
  return Boolean(saved.registered[id] || saved.connections[id]) || saved.models.some((model) => parts(model.id).owner === id);
}

function remember(saved, id) {
  saved.registered[id] ||= { enabled: true, label: "", off_types: [], venice_prompt: false };
  return saved.registered[id];
}

// Matches supported in crates/storyloom-core/src/providers/registry.rs.
const EXTRA_TYPES = { network: ["image_generation", "audio", "embedding"], groq: ["audio", "guard"], together: ["audio"], venice: ["image_generation", "audio", "embedding"] };

function supportedBy(saved, item) {
  if (item.kind === "local") return MODEL_TYPES;
  if (item.kind === "cli" || (item.id === "openai" && saved.connections.openai?.method === "oauth")) return HOSTED_TYPES;
  return EXTRA_TYPES[item.id] ? [...HOSTED_TYPES, ...EXTRA_TYPES[item.id]] : MODEL_TYPES;
}

const MEDIA = { image_generation: "Image", audio: "Audio", embedding: "Embedding", guard: "Guard" };

// A shorter preview of crates/storyloom-core/src/providers/pages.rs.
export function previewPage(state, provider, model, type) {
  const pages = {
    openai: `https://developers.openai.com/api/docs/models/${model}`,
    codex: `https://developers.openai.com/api/docs/models/${model}`,
    openrouter: `https://openrouter.ai/${model}`,
    groq: `https://console.groq.com/docs/model/${model}`,
    together: `https://api.together.ai/playground/models/${model}`,
    venice: `https://venice.ai/models/${model}`,
    nanogpt: `https://nano-gpt.com/models/${{ image_generation: "image", audio: "audio", embedding: "embeddings" }[type] || "text"}/${model}`,
    huggingface: `https://huggingface.co/${model}`,
    claude: "https://platform.claude.com/docs/en/models/overview",
    grok: `https://docs.grok.com/developers/models/${model}`,
  };
  return pages[provider] || new URL(store(state).connections.custom.base_url).origin;
}

function registry(saved) {
  return EVERY.filter((item) => registered(saved, item.id)).map((item) => {
    const own = saved.registered[item.id] || { enabled: true, label: "", off_types: [], venice_prompt: false };
    const supported = supportedBy(saved, item);
    return {
      ...item,
      name: own.label || item.name,
      label: own.label,
      enabled: own.enabled,
      connected: item.kind !== "api" || Boolean(saved.connections[item.id]),
      supported,
      types: supported.filter((type) => !own.off_types.includes(type)),
      venice_prompt: own.venice_prompt,
    };
  });
}

function view(saved) {
  return JSON.parse(JSON.stringify({
    providers: PREVIEW_PRESETS.map(({ topK, ...item }) => {
      const connection = saved.connections[item.id];
      return {
        ...item,
        base_url: item.id === "custom" ? connection?.base_url || "" : item.base_url,
        environment_set: item.id === "openrouter",
        connected: Boolean(connection),
        method: connection?.method || "",
        account: connection?.account || "",
        fields: connection?.fields || {},
        sampling: sampling({ ...item, topK }, connection),
      };
    }),
    models: saved.models.map((model) => {
      const { source, owner } = parts(model.id);
      const connection = saved.connections[owner];
      return {
        ...model,
        source,
        provider: owner,
        sampling: source === "api" ? sampling(findPreset(owner), connection) : [],
        connected: source === "cli" || Boolean(connection),
      };
    }),
    registered: registry(saved),
    available: EVERY.filter((item) => !registered(saved, item.id)),
    login: saved.login,
  }));
}

function choice(source, owner, model, name, vision, context) {
  return { id: `${source}:${owner}:${model}`, model, name, vision, context };
}

function priced(model, index) {
  const charge = (kind, unit, usd) => ({ kind, unit, usd });
  const prices = {
    image_generation: [charge("image", "image", 0.04)],
    audio: [charge("input", "million_characters", 15)],
    embedding: [charge("input", "million_tokens", 0.02)],
  };
  const charges = prices[model.kind] || [charge("input", "million_tokens", 0.5), charge("output", "million_tokens", 2)];
  const price = index === 1 ? { free: true, charges: [] } : index === 2 ? { variable: true, charges: [] } : { free: false, charges };
  return { ...model, price };
}

export function previewProviders(state, request) {
  const saved = store(state);
  switch (request.action) {
    case "status":
      if (saved.waiting) {
        saved.waiting.polls -= 1;
        if (saved.waiting.polls <= 0) {
          remember(saved, saved.waiting.provider);
          saved.connections[saved.waiting.provider] = saved.waiting.connection;
          saved.waiting = null;
          saved.login = null;
        }
      }
      return view(saved);
    case "connect": {
      const item = findPreset(request.provider);
      const spec = item.methods.find((entry) => entry.id === request.method);
      if (!spec) throw new Error(`${item.name} does not support the ${request.method} sign-in`);
      const fields = {};
      for (const field of spec.fields) {
        const value = String(request.fields?.[field.id] || "").trim();
        if (!value && !field.optional) throw new Error(`${field.id.replace("_", " ")} is missing`);
        if (value && !field.secret) fields[field.id] = value;
      }
      if (item.id === "custom" && !/^https?:\/\/[^/?#@]+/.test(String(request.base_url || ""))) {
        throw new Error("enter a full http or https address");
      }
      if (spec.id === "environment" && item.id !== "custom" && item.id !== "openrouter") {
        throw new Error(`the ${item.environment} environment variable is not set`);
      }
      const connection = {
        method: spec.id,
        base_url: item.id === "custom" ? request.base_url : "",
        fields,
        account: spec.id.startsWith("x402") ? "0x9d8A62f656a8d1615C1294fd71e9CFb3E4855A4F" : "",
      };
      saved.login = null;
      saved.waiting = null;
      if (spec.browser) {
        saved.login = { provider: item.id, waiting: true, code: spec.id === "device" ? "ABCD-1234" : "", error: "" };
        saved.waiting = { provider: item.id, connection, polls: 3 };
      } else {
        remember(saved, item.id);
        saved.connections[item.id] = connection;
      }
      return view(saved);
    }
    case "disconnect":
      findPreset(request.provider);
      if (saved.connections[request.provider]) remember(saved, request.provider);
      delete saved.connections[request.provider];
      saved.login = null;
      saved.waiting = null;
      return { ...view(saved), revoked: true };
    case "cancel_login":
      saved.login = null;
      saved.waiting = null;
      return view(saved);
    case "models": {
      const item = findPreset(request.provider);
      if (!saved.connections[item.id]) throw new Error(`sign in to ${item.name} first`);
      if (MEDIA[request.type]) {
        if (!supportedBy(saved, known(item.id)).includes(request.type)) throw new Error(`this provider cannot serve ${request.type}`);
        const name = MEDIA[request.type];
        const model = { ...choice("api", item.id, `${item.id}/${name.toLowerCase()}-1`, `${item.name} ${name}`, false, null), kind: request.type };
        return [item.id === "openrouter" ? priced(model, 0) : model];
      }
      const listed = [
        choice("api", item.id, "story-large", `${item.name} Story Large`, true, 131072),
        choice("api", item.id, "chat-small", `${item.name} Chat Small`, false, 32768),
        choice("api", item.id, "plain-medium", `${item.name} Plain Medium`, false, null),
      ];
      return item.id === "openrouter" ? listed.map(priced) : listed;
    }
    case "clis":
      return TOOLS.map((tool) => ({ ...tool, ...saved.tools[tool.id] }));
    case "cli_login": {
      const tool = saved.tools[request.tool];
      if (!tool?.found) throw new Error("that command-line tool was not found");
      tool.logged_in = true;
      return { tool: request.tool, started: true };
    }
    case "cli_models": {
      const tool = TOOLS.find((item) => item.id === request.tool && saved.tools[item.id].found);
      if (!tool) throw new Error("that command-line tool was not found");
      return [
        choice("cli", tool.id, "default", `${tool.name} Default`, true, 200000),
        choice("cli", tool.id, "fast", `${tool.name} Fast`, false, 128000),
      ];
    }
    case "choose": {
      const { source, owner, model } = parts(request.id);
      if (source === "api" && !saved.connections[findPreset(owner).id]) throw new Error(`sign in to ${findPreset(owner).name} first`);
      if (source === "cli" && !saved.tools[owner]) throw new Error(`unknown command-line tool: ${owner}`);
      const kind = request.type && !HOSTED_TYPES.includes(request.type) ? request.type : "";
      if (kind && !supportedBy(saved, known(owner)).includes(kind)) throw new Error(`this provider cannot serve ${kind}`);
      remember(saved, owner);
      saved.models = saved.models.filter((item) => item.id !== request.id);
      const chosen = choice(source, owner, model, String(request.name || "").trim() || model, Boolean(request.vision) && !kind, request.context || null);
      saved.models.push(kind ? { ...chosen, kind } : chosen);
      return view(saved);
    }
    case "register":
      remember(saved, known(request.provider).id);
      if (request.provider === "network") saved.networkRemoved = false;
      return view(saved);
    case "configure": {
      const item = known(request.provider);
      if (!registered(saved, item.id)) throw new Error(`add the ${item.id} provider first`);
      const wrong = (request.off_types || []).find((type) => !supportedBy(saved, item).includes(type));
      if (wrong) throw new Error(`this provider cannot serve ${wrong}`);
      const own = remember(saved, item.id);
      if (request.enabled !== undefined) own.enabled = request.enabled;
      if (request.label !== undefined) own.label = String(request.label).trim().slice(0, 60);
      if (request.off_types !== undefined) own.off_types = [...request.off_types];
      if (request.venice_prompt !== undefined) own.venice_prompt = request.venice_prompt && item.id === "venice";
      return view(saved);
    }
    case "remove": {
      const item = known(request.provider);
      if (item.id === "local") throw new Error("the Local provider cannot be removed. Turn it off instead");
      delete saved.connections[item.id];
      delete saved.registered[item.id];
      if (item.id === "network") {
        saved.networkRemoved = true;
        if (state.network) state.network.enabled = false;
      }
      saved.models = saved.models.filter((model) => parts(model.id).owner !== item.id);
      return { ...view(saved), revoked: true };
    }
    default:
      throw new Error(`unknown provider action: ${request.action}`);
  }
}

export function previewProviderModels(state) {
  return store(state).models.map((model) => {
    const { source, owner } = parts(model.id);
    const name = source === "api" ? findPreset(owner).name : TOOLS.find((tool) => tool.id === owner).name;
    const format = { image_generation: "image", audio: "audio", embedding: "embedding" }[model.kind] || (model.vision ? "vision" : "gguf");
    return {
      spec: { id: model.id, name: `${model.name} (${name})`, format, filename: name },
      installed: true,
      ...(model.kind === "guard" ? { provider_type: "guard" } : {}),
    };
  });
}

export function previewProviderLimit(state, id) {
  const context = store(state).models.find((model) => model.id === id)?.context || null;
  return { model_id: id, context_limit: context, recommended_context: Math.min(context || 32768, 32768) };
}
