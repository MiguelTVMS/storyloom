import { fill } from "./i18n.js";
import { setIconButton } from "./icons.js";

export const MCP_CLIENTS = {
  claude: "mcpClaudeHint",
  codex: "mcpCodexHint",
  grok: "mcpGrokHint",
  other: "mcpOtherHint",
};

export const MCP_LABELS = {
  "settings-category-mcp": "mcpTitle",
  "mcp-heading": "mcpTitle",
  "mcp-access-label": "mcpAccess",
  "mcp-access-note": "mcpAccessNote",
  "mcp-problem": "mcpProblem",
  "mcp-connection-heading": "mcpConnection",
  "mcp-disclosure": "mcpDisclosure",
  "mcp-url-label": "mcpAddress",
  "mcp-url-note": "mcpAddressNote",
  "mcp-header-label": "mcpHeader",
  "mcp-header-note": "mcpHeaderNote",
  "mcp-setup-label": "mcpSetup",
  "mcp-setup-note": "mcpSetupNote",
  "mcp-client-other": "mcpOther",
};

export function previewMcpAccess(state, request) {
  state.mcpAccess ||= { enabled: false, tokens: 0 };
  const saved = state.mcpAccess;
  switch (request.action) {
    case "read":
      break;
    case "enable":
      saved.enabled = Boolean(request.enabled);
      if (saved.enabled && !saved.tokens) saved.tokens = 1;
      break;
    case "new_token":
      if (!saved.enabled) throw new Error("turn on MCP access first");
      saved.tokens += 1;
      break;
    default:
      throw new Error(`unknown MCP access action: ${request.action}`);
  }
  return {
    enabled: saved.enabled,
    running: saved.enabled,
    name: "storyloom",
    url: saved.enabled ? "http://127.0.0.1:47652/mcp" : "",
    token: saved.enabled ? `4f1c9a07b2e65d38a0c7e91f3b62${saved.tokens.toString(16).padStart(4, "0")}` : "",
  };
}

export function mcpAuthorization(view) {
  return `Bearer ${view.token}`;
}

export function mcpSetup(client, view) {
  const { name, url } = view;
  const authorization = mcpAuthorization(view);
  const headers = { Authorization: authorization };
  switch (client) {
    case "claude":
      return `claude mcp add --transport http ${name} ${url} --header "Authorization: ${authorization}"`;
    case "codex":
      return `[mcp_servers.${name}]\nurl = "${url}"\nhttp_headers = { "Authorization" = "${authorization}" }`;
    case "grok":
      return JSON.stringify({ mcpServers: { [name]: { url, headers } } }, null, 2);
    default:
      return JSON.stringify({ mcpServers: { [name]: { type: "http", url, headers } } }, null, 2);
  }
}

export function createMcpAccessPanel({ get, backend, copy, confirm, copyValue, notify }) {
  let state = null;
  let wanted = null;
  const toggle = get("mcp-switch");
  const client = get("mcp-client");

  function send(action, values = {}) {
    return backend.invoke("mcp_access_action", { request: { action, ...values } });
  }

  function render() {
    const c = copy();
    for (const [id, key] of Object.entries(MCP_LABELS)) get(id).textContent = c[key];
    setIconButton(get("mcp-copy-url"), "copy", fill(c.mcpCopy, { item: c.mcpAddress }));
    setIconButton(get("mcp-copy-header"), "copy", fill(c.mcpCopy, { item: c.mcpHeader }));
    setIconButton(get("mcp-copy-setup"), "copy", fill(c.mcpCopy, { item: c.mcpSetup }));
    setIconButton(get("mcp-new-token"), "regenerate", c.mcpNewToken);
    toggle.checked = wanted ?? Boolean(state?.enabled);
    get("mcp-problem").hidden = !(state?.enabled && !state.running);
    get("mcp-details").hidden = !state?.running;
    if (!state?.running) {
      get("mcp-url").textContent = "";
      get("mcp-header").textContent = "";
      get("mcp-setup").textContent = "";
      return;
    }
    get("mcp-url").textContent = state.url;
    get("mcp-header").textContent = `Authorization: ${mcpAuthorization(state)}`;
    const chosen = Object.hasOwn(MCP_CLIENTS, client.value) ? client.value : "claude";
    get("mcp-hint").textContent = c[MCP_CLIENTS[chosen]];
    get("mcp-setup").textContent = mcpSetup(chosen, state);
  }

  let queue = Promise.resolve();
  function run(action, values) {
    queue = queue.then(async () => {
      try {
        state = await send(action, values);
      } catch (err) {
        notify(String(err.message || err));
      }
      render();
    });
    return queue;
  }

  async function copyFrom(id) {
    const node = get(id);
    try {
      await copyValue(node.textContent);
      notify(copy().mcpCopied);
    } catch (err) {
      notify(String(err.message || err));
    }
  }

  toggle.addEventListener("change", () => {
    wanted = toggle.checked === Boolean(state?.enabled) ? null : toggle.checked;
  });
  // MCP access changes when Settings are saved.
  async function save() {
    if (wanted === null) return;
    const enabled = wanted;
    wanted = null;
    toggle.disabled = true;
    await run("enable", { enabled });
    toggle.disabled = false;
  }
  client.addEventListener("change", render);
  get("mcp-copy-url").addEventListener("click", () => copyFrom("mcp-url"));
  get("mcp-copy-header").addEventListener("click", () => copyFrom("mcp-header"));
  get("mcp-copy-setup").addEventListener("click", () => copyFrom("mcp-setup"));
  get("mcp-new-token").addEventListener("click", async () => {
    if (await confirm(copy().mcpNewTokenQuestion)) await run("new_token");
  });

  render();
  return { refresh: () => run("read"), translate: render, save };
}
