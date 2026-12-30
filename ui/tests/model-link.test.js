import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import { createModelSearch, createRepoLink, repoHits, repoSearchFields } from "../model-search.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function make(backend) {
  const events = [];
  const calls = [];
  const search = createModelSearch({
    backend: {
      invoke(command, args) {
        calls.push([command, args]);
        return backend.invoke(command, args);
      },
    },
    onStart: (command) => events.push(`start:${command}`),
    onResults: () => events.push("results"),
    onError: (message) => events.push(`error:${message}`),
    onSelect: () => events.push("select"),
    onDetail: () => events.push("detail"),
    onDetailError: (message) => events.push(`detail-error:${message}`),
  });
  return { search, events, calls };
}

const failing = (broken, replies) => ({
  async invoke(command) {
    if (command in broken) throw broken[command];
    return replies[command];
  },
});

describe("model link", () => {
  test("searches the exact repository with open filters", () => {
    assert.deepEqual(repoSearchFields("org/model"), { query: "org/model", format: "", category: "all", sort: "recommended" });
    assert.equal(repoSearchFields("org/model", "likes").sort, "likes");
  });

  test("lists the repository first and adds it when missing", () => {
    const hits = [{ repo: "org/model-2" }, { repo: "Org/Model" }, {}];
    assert.deepEqual(repoHits(hits, "org/model").map((hit) => hit.repo), ["Org/Model", "org/model-2", undefined]);

    const detail = { name: "n", publisher: "p", description: "d", options: [{ format: "image" }], downloads: 3, likes: 2, updated_at: "t", staff_pick: true, capabilities: ["tools"] };
    const [added, other] = repoHits([{ repo: "x/y" }], "org/model", detail, "audio");
    assert.deepEqual([added.repo, added.name, added.publisher, added.description, added.format], ["org/model", "n", "p", "d", "image"]);
    assert.deepEqual([added.downloads, added.likes, added.updated_at, added.staff_pick, added.capabilities], [3, 2, "t", true, ["tools"]]);
    assert.equal(other.repo, "x/y");

    const [bare] = repoHits([], "org/model", null, "audio");
    assert.deepEqual([bare.name, bare.publisher, bare.format, bare.downloads], ["model", "org", "audio", 0]);
    const [plain] = repoHits([], "single");
    assert.deepEqual([plain.name, plain.format], ["single", ""]);
  });

  test("opens the repository inside the app", () => {
    const listeners = {};
    const attributes = {};
    const node = { dataset: {}, setAttribute: (name, value) => { attributes[name] = value; }, addEventListener: (name, fn) => { listeners[name] = fn; } };
    const opened = [];
    const link = createRepoLink({ createElement: (tag) => Object.assign(node, { tag }) }, {
      repo: "org/model", page: "https://huggingface.co/org/model", label: "Open", open: (repo) => opened.push(repo),
    });
    assert.equal(link.tag, "a");
    assert.equal(link.textContent, "https://huggingface.co/org/model");
    assert.equal(attributes.href, "#search-panel");
    assert.equal(attributes["aria-label"], "Open https://huggingface.co/org/model");
    assert.equal(link.dataset.repo, "org/model");
    let prevented = 0;
    const event = { preventDefault: () => { prevented += 1; } };
    listeners.click(event);
    listeners.auxclick(event);
    assert.deepEqual(opened, ["org/model"]);
    assert.equal(prevented, 2);
  });

  test("runs the search, selects the model, and restores it later", async () => {
    const { search, events, calls } = make(createPreviewBackend());
    await search.openRepo("example/tiny-image");
    assert.deepEqual(calls, [
      ["search_models", { query: "example/tiny-image", format: null, category: "all", sort: "recommended" }],
      ["hub_model", { repo: "example/tiny-image" }],
    ]);
    assert.deepEqual(events, ["start:search_models", "results", "select", "detail"]);
    assert.equal(search.state.hits[0].repo, "example/tiny-image");
    assert.equal(search.state.selected, "example/tiny-image");
    assert.equal(search.state.detail.repo, "example/tiny-image");
    assert.equal(search.state.loading, false);

    search.state.option = 1;
    await search.openRepo("example/tiny-image");
    assert.equal(calls.length, 2);
    assert.equal(search.state.option, 1);

    await search.select("example/tiny-gguf");
    await search.openRepo("example/tiny-image");
    assert.equal(calls.length, 3);
    assert.equal(search.state.detail.repo, "example/tiny-image");

    await search.run({ query: "other" });
    await search.openRepo("example/tiny-image", { sort: "recommended", format: "image" });
    assert.equal(calls.length, 4);
    assert.equal(search.state.hits[0].repo, "example/tiny-image");
    assert.equal(search.state.selected, "example/tiny-image");

    await search.open({});
    assert.equal(calls.length, 4);
  });

  test("replaces a search that is still running", async () => {
    const pending = [];
    const { search } = make({ invoke: (command, args) => new Promise((resolve) => pending.push({ command, args, resolve })) });
    const opening = search.open({ query: "" });
    const first = search.openRepo("a/one");
    const second = search.openRepo("a/two");
    pending[3].resolve([]);
    pending[4].resolve({ repo: "a/two" });
    await second;
    pending[1].resolve([]);
    pending[2].resolve({ repo: "a/one" });
    pending[0].resolve([{ repo: "z/z" }]);
    await Promise.all([opening, first]);
    assert.equal(search.state.selected, "a/two");
    assert.deepEqual(search.state.hits.map((hit) => hit.repo), ["a/two"]);
    assert.equal(search.state.detail.repo, "a/two");
  });

  test("still shows the model when one request fails, and retries next time", async () => {
    const noSearch = make(failing({ search_models: new Error("offline") }, { hub_model: { repo: "a/b" } }));
    await noSearch.search.openRepo("a/b", { format: "audio" });
    assert.equal(noSearch.search.state.failed, false);
    assert.equal(noSearch.search.state.hits[0].format, "audio");
    assert.equal(noSearch.search.state.detail.repo, "a/b");
    await noSearch.search.openRepo("a/b");
    assert.equal(noSearch.calls.length, 4);

    const noCard = make(failing({ hub_model: "gated" }, { search_models: [{ repo: "a/b" }] }));
    await noCard.search.openRepo("a/b");
    assert.equal(noCard.search.state.selected, "a/b");
    assert.equal(noCard.events.at(-1), "detail-error:gated");

    const neither = make(failing({ search_models: "offline", hub_model: "gated" }, {}));
    await neither.search.openRepo("a/b");
    assert.equal(neither.search.state.failed, true);
    assert.equal(neither.search.state.loading, false);
    assert.equal(neither.search.state.selected, "");
    assert.equal(neither.events.at(-1), "error:offline");

    const noReadme = make(failing({}, { search_models: [], hub_model: { repo: "a/b", readme_failed: true } }));
    await noReadme.search.openRepo("a/b");
    await noReadme.search.openRepo("a/b");
    assert.equal(noReadme.calls.length, 4);
  });

  test("is wired, labelled, and explained in both languages", () => {
    const app = read("app.js");
    assert.match(app, /createRepoLink\(document/);
    assert.doesNotMatch(app, /open_model_page/);
    assert.equal(stringsFor("en-US").modelPage, "Open in Model Search");
    assert.equal(stringsFor("pt-BR").modelPage, "Abrir na Busca de modelos");
    for (const language of ["en-US", "pt-BR"]) {
      assert.match(read(`help/${language}/downloads.md`), /\{#model-link\}/);
      assert.match(read(`help/${language}/search.md`), /storyloom:\/\/help\/downloads\/model-link/);
    }
  });
});
