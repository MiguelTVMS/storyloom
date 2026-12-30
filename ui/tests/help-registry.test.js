import assert from "node:assert/strict";
import { cpSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { after, describe, test } from "node:test";

import { bindReferenceJumps, createHelpLoader, HELP_LANGUAGES, HELP_TOPICS, helpAttempts, REFERENCE_PAGES, referencePath } from "../help.js";
import { handleHelpMcp, helpRoot, listHelpTopics, readHelpFile } from "../help-mcp.js";
import { MANIFEST } from "../i18n.js";
import { renderReadme } from "../model-readme.js";

const ui = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function fakeFetch(pages) {
  const asked = [];
  const fetchPage = async (path) => {
    asked.push(path);
    const found = pages[path];
    if (found instanceof Error) throw found;
    if (found === undefined) return new Response("", { status: 404 });
    // Tauri serves Markdown with the HTML content type.
    return new Response(found, { headers: { "content-type": "text/html" } });
  };
  return { asked, loader: createHelpLoader(fetchPage) };
}

describe("help registry", () => {
  test("lists the topics on disk from the manifest", () => {
    assert.deepEqual(HELP_TOPICS, MANIFEST.help.map((id) => ({ id, file: `${id}.md` })));
    for (const language of HELP_LANGUAGES) {
      const files = readdirSync(join(helpRoot(), language)).filter((name) => name.endsWith(".md")).sort();
      assert.deepEqual(files, HELP_TOPICS.map((topic) => topic.file).sort());
    }
  });

  test("falls back to English per topic in the UI", async () => {
    assert.deepEqual(helpAttempts("pt-BR"), ["pt-BR", "en-US"]);
    assert.deepEqual(helpAttempts("en-US"), ["en-US"]);
    const { asked, loader } = fakeFetch({
      "help/pt-BR/chats.md": "# Conversas",
      "help/en-US/chats.md": "# Chats",
      "help/en-US/profiles.md": "# Profiles",
      "help/pt-BR/memory.md": "  ",
      "help/en-US/memory.md": "# Memory",
      "help/pt-BR/gallery.md": ui("index.html"),
      "help/en-US/gallery.md": "# Gallery",
      "help/pt-BR/models.md": new Error("offline"),
      "help/en-US/models.md": "# Models",
    });
    assert.deepEqual(await loader.load("pt-BR", "chats"), { language: "pt-BR", markdown: "# Conversas" });
    assert.deepEqual(await loader.load("pt-BR", "chats"), { language: "pt-BR", markdown: "# Conversas" });
    assert.equal(asked.length, 1);
    for (const [topic, title] of [["profiles", "Profiles"], ["memory", "Memory"], ["gallery", "Gallery"], ["models", "Models"]]) {
      assert.deepEqual(await loader.load("pt-BR", topic), { language: "en-US", markdown: `# ${title}` });
    }
    assert.equal(await loader.load("pt-BR", "search"), null);
    assert.equal(await createHelpLoader().load("en-US", "chats"), null);
  });

  test("marks the Help article with the language it shows", () => {
    const app = ui("app.js");
    assert.match(app, /article\.lang = current\.language;/);
    assert.match(app, /referencePath\(locale\(\), "advanced-settings"\)/);
  });

  describe("help MCP", () => {
    const root = mkdtempSync(join(tmpdir(), "storyloom-help-"));
    cpSync(helpRoot(), root, { recursive: true });
    after(() => rmSync(root, { recursive: true, force: true }));

    test("falls back to English per topic", () => {
      rmSync(join(root, "pt-BR", "chats.md"));
      writeFileSync(join(root, "pt-BR", "profiles.md"), "\n");
      assert.equal(readHelpFile("pt-BR", "chats", root).language, "en-US");
      assert.equal(readHelpFile("pt-BR", "profiles", root).markdown, ui("help/en-US/profiles.md"));
      assert.equal(readHelpFile("pt-BR", "memory", root).language, "pt-BR");
      const listed = listHelpTopics("pt-BR", root);
      assert.deepEqual(listed.slice(0, 3).map((item) => item.language), ["en-US", "en-US", "pt-BR"]);
      assert.equal(listed[0].title, "Chats");
      const call = (name, args) => handleHelpMcp({ id: 1, method: "tools/call", params: { name, arguments: args } }, root);
      assert.ok(!call("find_link", { language: "pt-BR", query: "helper chat", kind: "help" }).result.isError);
      rmSync(join(root, "en-US", "chats.md"));
      assert.throws(() => readHelpFile("pt-BR", "chats", root), /Missing help page: chats\.md/);
      assert.ok(call("read_help", { language: "pt-BR", topic: "chats" }).result.isError);
    });
  });

  test("ships the advanced settings reference in every language", async () => {
    assert.deepEqual(REFERENCE_PAGES, ["advanced-settings"]);
    const references = createHelpLoader(async (path) => new Response(path.endsWith("advanced-settings.md") && path.includes("en-US") ? "# Ref" : ""), referencePath);
    assert.deepEqual(await references.load("pt-BR", "advanced-settings"), { language: "en-US", markdown: "# Ref" });
    assert.equal(referencePath("pt-BR", "advanced-settings"), "reference/pt-BR/advanced-settings.md");
    assert.equal(referencePath("xx", "advanced-settings"), "reference/en-US/advanced-settings.md");
    const rows = (language) => [...ui(referencePath(language, "advanced-settings")).matchAll(/^\| (`[^`]+`) \|/gm)].map((match) => match[1]);
    const english = rows("en-US");
    assert.ok(english.length > 50);
    for (const language of HELP_LANGUAGES) assert.deepEqual(rows(language), english, language);
    assert.match(ui(referencePath("pt-BR", "advanced-settings")), /^# Configurações avançadas/);
    for (const language of HELP_LANGUAGES) {
      const html = renderReadme(ui(referencePath(language, "advanced-settings")), "");
      for (const [, jump] of html.matchAll(/data-readme-jump="([^"]+)"/g)) {
        assert.ok(html.includes(`data-readme-anchor="${jump}"`), `${language}: #${jump}`);
      }
    }
  });

  test("follows section links inside a reference page", () => {
    let click;
    const seen = [];
    const heading = { getAttribute: () => "values", scrollIntoView: () => seen.push("values") };
    bindReferenceJumps({ addEventListener: (_type, handler) => { click = handler; }, querySelectorAll: () => [heading] });
    const press = (jump) => click({
      target: { closest: () => (jump ? { getAttribute: () => jump } : null) },
      preventDefault: () => seen.push("prevented"),
    });
    press(null);
    click({ target: {} });
    press("missing");
    press("values");
    assert.deepEqual(seen, ["prevented", "prevented", "values"]);
  });
});
