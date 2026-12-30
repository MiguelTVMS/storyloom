import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import { MCP_CLIENTS, MCP_LABELS, createMcpAccessPanel, mcpSetup, previewMcpAccess } from "../mcp-access.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function panel(backend) {
  const nodes = {};
  const get = (id) => (nodes[id] ||= {
    id, value: "", hidden: false, checked: false, disabled: false, textContent: "", listeners: {}, attributes: {},
    classList: { add() {} },
    setAttribute(name, value) { this.attributes[name] = value; },
    addEventListener(name, fn) { this.listeners[name] = fn; },
  });
  const seen = { notices: [], copied: [], answer: false, language: "en-US", failCopy: false };
  get("mcp-client").value = "claude";
  const control = createMcpAccessPanel({
    get,
    backend,
    copy: () => stringsFor(seen.language, seen.language),
    confirm: async () => seen.answer,
    copyValue: async (text) => {
      if (seen.failCopy) throw new Error("clipboard unavailable");
      seen.copied.push(text);
    },
    notify: (text) => seen.notices.push(text),
  });
  return { get, control, seen };
}

describe("MCP access", () => {
  test("is off by default and shows connection details when on", async () => {
    const html = renderedPage();
    for (const id of Object.keys(MCP_LABELS)) assert.ok(html.includes(`id="${id}"`), id);
    assert.match(html, /<input id="mcp-switch" type="checkbox" \/>/);
    assert.match(html, /id="mcp-details"[^>]*hidden/);
    for (const client of Object.keys(MCP_CLIENTS)) assert.ok(html.includes(`value="${client}"`), client);

    const backend = createPreviewBackend({ delayMs: 0 });
    const { get, control, seen } = panel(backend);
    await control.refresh();
    const toggle = get("mcp-switch");
    assert.equal(toggle.checked, false);
    assert.equal(get("mcp-details").hidden, true);
    assert.equal(get("mcp-url").textContent, "");
    assert.equal(get("settings-category-mcp").textContent, "MCP access");

    toggle.checked = true;
    toggle.listeners.change();
    await control.save();
    assert.equal(toggle.disabled, false);
    assert.equal(get("mcp-details").hidden, false);
    assert.equal(get("mcp-problem").hidden, true);
    assert.equal(get("mcp-url").textContent, "http://127.0.0.1:47652/mcp");
    assert.equal(get("mcp-header").textContent, "Authorization: Bearer 4f1c9a07b2e65d38a0c7e91f3b620001");
    assert.match(get("mcp-setup").textContent, /^claude mcp add --transport http storyloom http:\/\/127\.0\.0\.1:47652\/mcp --header "Authorization: Bearer 4f1c9a07b2e65d38a0c7e91f3b620001"$/);
    assert.equal(get("mcp-copy-url").attributes["aria-label"], "Copy: Server address");

    for (const id of ["mcp-copy-url", "mcp-copy-header", "mcp-copy-setup"]) await get(id).listeners.click();
    assert.deepEqual(seen.copied, [get("mcp-url").textContent, get("mcp-header").textContent, get("mcp-setup").textContent]);
    assert.equal(seen.notices.at(-1), "Copied");
    seen.failCopy = true;
    await get("mcp-copy-url").listeners.click();
    assert.equal(seen.notices.at(-1), "clipboard unavailable");

    const client = get("mcp-client");
    client.value = "codex";
    client.listeners.change();
    assert.match(get("mcp-setup").textContent, /\[mcp_servers\.storyloom\]/);
    assert.match(get("mcp-hint").textContent, /\.codex\/config\.toml/);
    client.value = "unknown";
    client.listeners.change();
    assert.match(get("mcp-setup").textContent, /^claude /);

    seen.language = "pt-BR";
    control.translate();
    assert.equal(get("settings-category-mcp").textContent, "Acesso MCP");
    assert.equal(get("mcp-client-other").textContent, "Outro cliente MCP");

    await get("mcp-new-token").listeners.click();
    assert.match(get("mcp-header").textContent, /4f1c9a07b2e65d38a0c7e91f3b620001$/);
    seen.answer = true;
    await get("mcp-new-token").listeners.click();
    assert.match(get("mcp-header").textContent, /4f1c9a07b2e65d38a0c7e91f3b620002$/);

    toggle.checked = false;
    toggle.listeners.change();
    await control.save();
    assert.equal(get("mcp-details").hidden, true);
    assert.equal(get("mcp-header").textContent, "");
    assert.equal(get("mcp-setup").textContent, "");
    toggle.checked = true;
    toggle.listeners.change();
    await control.save();
    assert.match(get("mcp-header").textContent, /4f1c9a07b2e65d38a0c7e91f3b620002$/);
  });

  test("writes a setup for each tool", () => {
    const view = { name: "storyloom", url: "http://127.0.0.1:47652/mcp", token: "abc" };
    const headers = { Authorization: "Bearer abc" };
    assert.equal(mcpSetup("codex", view), '[mcp_servers.storyloom]\nurl = "http://127.0.0.1:47652/mcp"\nhttp_headers = { "Authorization" = "Bearer abc" }');
    assert.deepEqual(JSON.parse(mcpSetup("grok", view)).mcpServers.storyloom, { url: view.url, headers });
    assert.deepEqual(JSON.parse(mcpSetup("other", view)).mcpServers.storyloom, { type: "http", url: view.url, headers });
    for (const language of ["en-US", "pt-BR"]) {
      for (const hint of Object.values(MCP_CLIENTS)) assert.ok(stringsFor(language, language)[hint]);
      const help = read(`help/${language}/settings.md`);
      assert.match(help, /\{#mcp-access\}/);
      assert.match(help, /\{#mcp-connection\}/);
    }
  });

  test("reports failures and a server that did not start", async () => {
    const state = {};
    assert.throws(() => previewMcpAccess(state, { action: "new_token" }), /turn on MCP access first/);
    assert.throws(() => previewMcpAccess(state, { action: "other" }), /unknown MCP access action/);

    let reply = () => { throw new Error("disk full"); };
    const { get, control, seen } = panel({ invoke: async () => reply() });
    const toggle = get("mcp-switch");
    toggle.checked = true;
    toggle.listeners.change();
    await control.save();
    assert.equal(toggle.checked, false);
    assert.equal(seen.notices.at(-1), "disk full");

    reply = () => { throw "broken"; };
    await control.refresh();
    assert.equal(seen.notices.at(-1), "broken");

    reply = () => ({ enabled: true, running: false, name: "storyloom", url: "http://127.0.0.1:47652/mcp", token: "x" });
    await control.refresh();
    assert.equal(toggle.checked, true);
    assert.equal(get("mcp-problem").hidden, false);
    assert.equal(get("mcp-details").hidden, true);
  });
});
