import assert from "node:assert/strict";
import { test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import {
  PART_AUTO, PART_TYPED, createPartDrafts, createPartRow, partFileName, partMenu, partStatus, partStatusText, shownPart,
} from "../image-parts.js";

const copy = stringsFor("en-US");

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], dataset: {}, attributes: {}, listeners: {}, value: "", hidden: false, textContent: "", className: "" });
    this.classList = { add: (name) => { this.className = `${this.className} ${name}`.trim(); } };
  }
  append(...nodes) { this.children.push(...nodes); }
  replaceChildren(...nodes) { this.children = nodes; }
  setAttribute(name, value) { this.attributes[name] = value; }
  addEventListener(name, fn) { this.listeners[name] = fn; }
  fire(name, event = {}) { return this.listeners[name](event); }
  click() { this.clicked = this.fire("click"); return this.clicked; }
  focus() { this.focused = true; }
  all() { return [this, ...this.children.flatMap((child) => child.all())]; }
  find(className) { return this.all().find((node) => node.className.split(" ").includes(className)); }
  button(action) { return this.all().find((node) => node.attributes["aria-label"] === `${action}: vae`); }
}

const doc = { createElement: (tag) => new Node(tag) };

const part = {
  role: "vae",
  present: true,
  status: "present",
  chosen: false,
  path: "/m/a.safetensors",
  automatic: "/m/a.safetensors",
  options: [],
  choices: [{ path: "/m/a.safetensors", name: "a.safetensors", size_bytes: 1 }, { path: "/m/b.safetensors", size_bytes: 0 }],
};

function setup({ original = part, drafted = true, pick = async () => null, fail = "", searchable = true, found = [] } = {}) {
  const calls = [];
  const statuses = [];
  let saved = 0;
  const backend = {
    async invoke(command, args) {
      calls.push([command, args]);
      if (command === fail) throw "broken";
      if (command === "pick_image_part") return pick();
      if (command === "check_image_part") {
        if (args.path.includes("gone")) return { status: "missing" };
        return { path: args.path, status: args.path.endsWith(".part") ? "incomplete" : "present" };
      }
      return {};
    },
  };
  const drafts = drafted ? createPartDrafts(backend) : null;
  const row = createPartRow("img", original, {
    doc, backend, copy, drafts,
    label: (role) => role,
    size: (bytes) => `${bytes} B`,
    status: (text) => statuses.push(text),
    saved: () => { saved += 1; },
    searchable: () => searchable,
    search: async () => found,
    download: async (_part, option) => calls.push(["download", option]),
  });
  const select = row.find("image-part-select");
  const pickValue = (value) => { select.value = value; return select.fire("change"); };
  return { row, select, pickValue, calls, statuses, drafts, saved: () => saved };
}

test("describes part status and menu", () => {
  assert.equal(partFileName("C:\\m\\a.gguf"), "a.gguf");
  assert.equal(partFileName(null), "");
  assert.equal(partStatus({ present: true }), "present");
  assert.equal(partStatus({ present: false }), "missing");
  assert.equal(partStatusText("present", copy), copy.imagePartPresent);
  assert.equal(partStatusText("incomplete", copy), copy.imagePartIncompleteFile);
  assert.equal(partStatusText("unsupported", copy), copy.imagePartUnsupported);
  assert.equal(partStatusText("missing", copy), copy.imagePartMissing);
  assert.equal(shownPart(part, undefined), part);
  assert.equal(shownPart({ ...part, automatic: null }, "").status, "missing");
  const menu = partMenu({ ...part, chosen: true, path: "/x/c.gguf" }, copy, String);
  assert.equal(menu.value, "/x/c.gguf");
  assert.deepEqual(menu.items.map((item) => item.value), [PART_AUTO, "/m/a.safetensors", "/m/b.safetensors", "/x/c.gguf", PART_TYPED]);
  const twins = partMenu({ automatic: null, choices: [{ path: "/one/v.bin", name: "v.bin" }, { path: "/two/v.bin", name: "v.bin" }] }, copy, String);
  assert.match(twins.items[0].label, new RegExp(copy.imagePartNoAutomatic));
  assert.equal(twins.items[1].label, "one/v.bin · 0");
  assert.equal(partMenu({}, copy, String).items.length, 2);
});

test("keeps drafts until saved", async () => {
  const { row, select, pickValue, calls, drafts } = setup();
  const reset = row.button(copy.imagePartUseAutomatic);
  assert.equal(reset.hidden, true);
  assert.equal(await drafts.save("img"), false);
  await pickValue("/m/b.safetensors");
  assert.equal(row.find("image-part-path").textContent, "/m/b.safetensors");
  assert.equal(row.find("image-part-pending").hidden, false);
  assert.equal(select.value, "/m/b.safetensors");
  assert.equal(reset.hidden, false);
  await reset.click();
  assert.equal(drafts.get("img", "vae"), undefined);
  await pickValue("/m/b.safetensors");
  await pickValue(PART_AUTO);
  await pickValue("/m/b.safetensors");
  assert.equal(await drafts.save("img"), true);
  assert.deepEqual(calls.at(-1), ["use_image_parts", { model_id: "img", parts: { vae: "/m/b.safetensors" } }]);

  const other = { ...part, role: "transformer" };
  drafts.set("img", part, "/a");
  drafts.set("img", other, "/b");
  drafts.drop("img", "vae");
  assert.equal(drafts.get("img", "transformer"), "/b");
  drafts.drop("img", "transformer");
  assert.equal(await drafts.save("img"), false);
  drafts.set("img", part, "/a");
  drafts.clear();
  assert.equal(drafts.get("img", "vae"), undefined);
});

test("saves at once and shows rejected files", async () => {
  const view = setup({ original: { ...part, chosen: true, path: "/x/gone", present: false, status: "missing" }, drafted: false, pick: async () => "/n/new.gguf" });
  assert.equal(view.row.dataset.partStatus, "missing");
  await view.row.button(copy.imagePartBrowse).click();
  assert.deepEqual(view.calls.at(-1), ["use_image_part", { model_id: "img", role: "vae", path: "/n/new.gguf" }]);
  assert.equal(view.saved(), 1);

  view.pickValue(PART_TYPED);
  const typed = view.row.find("image-part-typed");
  const input = typed.children[0];
  assert.equal(typed.hidden, false);
  assert.equal(input.focused, true);
  const use = view.row.button(copy.imagePartUseFile);
  input.value = " ";
  await use.click();
  input.value = "\"/x/half.gguf.part\"";
  input.fire("keydown", { key: "a" });
  input.fire("keydown", { key: "Enter" });
  await use.clicked;
  assert.equal(view.row.dataset.partStatus, "incomplete");
  assert.match(view.statuses.at(-1), /half\.gguf\.part/);
  input.value = "/x/gone";
  await use.click();
  assert.equal(view.row.dataset.partStatus, "missing");
  await view.pickValue(PART_AUTO);
  assert.equal(view.calls.at(-1)[1].path, "");
});

test("handles the picker, failures, and downloads", async () => {
  const cancelled = setup();
  await cancelled.row.button(copy.imagePartBrowse).click();
  assert.equal(cancelled.calls.length, 1);

  const unsupported = setup({ pick: async () => { throw new Error("none"); } });
  await unsupported.row.button(copy.imagePartBrowse).click();
  assert.equal(unsupported.row.find("image-part-typed").hidden, false);

  const failing = setup({ fail: "check_image_part" });
  const first = failing.pickValue("/m/b.safetensors");
  await failing.pickValue("/m/a.safetensors");
  await first;
  assert.deepEqual(failing.statuses, ["broken"]);

  const option = { label: "VAE", size_bytes: 5 };
  const missing = { ...part, present: false, status: "missing", path: null, automatic: null, options: [option] };
  const view = setup({ original: missing, found: [option, option] });
  const matches = view.row.find("image-part-matches");
  assert.equal(matches.children.length, 1);
  await matches.children[0].click();
  assert.deepEqual(view.calls.at(-1), ["download", option]);
  await view.row.button(copy.imagePartSearch).click();
  assert.equal(matches.children.length, 2);
  const empty = setup({ original: { ...missing, options: undefined } });
  await empty.row.button(copy.imagePartSearch).click();
  assert.equal(empty.statuses.at(-1), copy.imagePartNone);
  const plain = setup({ original: missing, searchable: false });
  assert.equal(plain.row.button(copy.imagePartSearch), undefined);

  const single = setup({ original: { role: "model", present: true, path: "/m/one.gguf" } });
  assert.equal(single.select, undefined);
});

test("preview backend answers the part commands", async () => {
  const backend = createPreviewBackend();
  assert.equal((await backend.invoke("check_image_part", { path: "a.gguf.part" })).status, "incomplete");
  assert.equal((await backend.invoke("check_image_part", { path: "a.gguf" })).status, "present");
  assert.equal((await backend.invoke("check_image_part", {})).status, "unsupported");
  assert.equal(await backend.invoke("pick_image_part"), null);
  assert.equal((await backend.invoke("use_image_parts", { model_id: "m", parts: {} })).ready, true);
});
