import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { controlKit, expandForms, form, formMarkup, mountForms } from "../form-controls.js";
import { PAGE_FORMS } from "../page-forms.js";

class Node {
  constructor(tag) {
    Object.assign(this, { tag, children: [], attributes: {}, listeners: {}, className: "", textContent: "", value: "", innerHTML: "" });
    const classes = new Set();
    this.classList = { add: (name) => classes.add(name), has: (name) => classes.has(name) };
  }
  append(...children) { this.children.push(...children); }
  replaceChildren(...children) { this.children = children; }
  setAttribute(name, value) { this.attributes[name] = value; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
  fire(name, event = {}) { return this.listeners[name]?.({ preventDefault() {}, ...event }); }
}

const document = { createElement: (tag) => new Node(tag) };

describe("form controls", () => {
  test("builds setting rows, fields, and controls from one kit", () => {
    const kit = controlKit(document);
    const picked = [];
    const typed = [];
    const checked = [];
    const select = kit.select("kind", "Kind", [["a", "A"], ["b", "B"]], "b", (value) => picked.push(value));
    select.value = "a";
    select.fire("change");
    const input = kit.input("name", "Name", "Ada", (value) => typed.push(value), { placeholder: "Name", submit: () => typed.push("enter") });
    input.value = "Bea";
    input.fire("input");
    input.fire("keydown", { key: "Enter" });
    input.fire("keydown", { key: "Tab" });
    const secret = kit.input("key", "Key", "", () => {}, { secret: true });
    const box = kit.check("on", "On", true, (value) => checked.push(value));
    box.checked = false;
    box.fire("change");
    const row = kit.row("settings", "Theme", "Follows the system.", [select]);
    const plain = kit.row("settings", "Name", "");
    const field = kit.field("Style", input);
    const note = kit.note("Saved", "saved-note");
    const help = kit.help("theme-help", "Open help", () => picked.push("help"));
    help.fire("click");
    const control = kit.control(input, box);
    assert.deepEqual(picked, ["a", "help"]);
    assert.deepEqual(typed, ["Bea", "enter"]);
    assert.deepEqual(checked, [false]);
    assert.equal(select.attributes["aria-label"], "Kind");
    assert.equal(input.autocomplete, "off");
    assert.equal(secret.type, "password");
    assert.equal(secret.autocomplete, "new-password");
    assert.equal(row.className, "setting");
    assert.equal(row.children[1].children.length, 2);
    assert.equal(plain.children[1].children.length, 1);
    assert.equal(field.className, "field");
    assert.equal(field.children[0].textContent, "Style");
    assert.equal(note.id, "saved-note");
    assert.equal(note.attributes.role, "status");
    assert.equal(help.classList.has("help-link"), true);
    assert.equal(control.className, "setting-control conversation-control");
    assert.equal(kit.button("save", "save", "Save", () => {}, true).className, "primary");
  });

  test("builds text areas, chips, and bounded inputs", () => {
    const kit = controlKit(document);
    const seen = [];
    const area = kit.textarea("notes", "Notes", "a", (value) => seen.push(value));
    area.fire("input");
    assert.equal(kit.textarea("plain", "Plain", "b").listeners.input, undefined);
    const chip = kit.chip("text", "Text", true, () => (seen.push("chip"), "done"));
    assert.equal(chip.fire("click"), "done");
    const amount = kit.input("amount", "Amount", "3", null, { type: "number", min: 1, max: 9, step: 2 });
    const choice = kit.select("kind", "Kind", [], "", () => {}, { submit: () => seen.push("enter") });
    choice.fire("keydown", { key: "Enter" });
    const set = kit.fieldset("Group", [amount]);
    const row = kit.row("", "Name", "", [amount], "setting", "label");
    assert.deepEqual(seen, ["a", "chip", "enter"]);
    assert.equal(chip.attributes["aria-pressed"], "true");
    assert.deepEqual([amount.min, amount.max, amount.step], ["1", "9", "2"]);
    assert.equal(set.children[0].textContent, "Group");
    assert.equal(row.tag, "label");
    assert.equal(row.children[0].className, "setting-text");
    assert.equal(kit.element("div", { id: "" }).id, undefined);
  });

  test("mounts the Settings, Models, and Providers forms", () => {
    const raw = readFileSync(new URL("../index.html", import.meta.url), "utf8");
    const names = [...raw.matchAll(/data-form="([^"]+)"/g)].map(([, name]) => name);
    for (const name of Object.keys(PAGE_FORMS)) assert.ok(names.includes(name), name);
    const holders = names.map((name) => Object.assign(new Node("div"), { getAttribute: () => name }));
    const other = Object.assign(new Node("div"), { getAttribute: () => "other" });
    holders.push(other);
    mountForms({ ...document, querySelectorAll: () => holders }, PAGE_FORMS);
    const ids = [];
    const walk = (node) => {
      if (typeof node === "string") return;
      if (node.attributes.id) ids.push(node.attributes.id);
      node.children.forEach(walk);
    };
    holders.forEach(walk);
    for (const id of ["web-search-switch", "save-settings", "setup-temperature-slider", "media-voice", "provider-add", "runtime-gguf-action", "network-switch", "search-sort", "enable-mocks"]) {
      assert.ok(ids.includes(id), id);
    }
    const all = [...renderedPage().matchAll(/\sid="([^"]+)"/g)].map(([, id]) => id);
    assert.equal(new Set(all).size, all.length);
    assert.equal(other.children.length, 0);
    assert.match(readFileSync(new URL("../app.js", import.meta.url), "utf8"), /^mountForms\(document, PAGE_FORMS\);$/m);
  });

  test("describes rows and writes them as markup", () => {
    const row = form.setting({ label: "theme", tag: "div", control: form.input("mode") });
    assert.equal(row.children[1].attrs["aria-labelledby"], "mode-label");
    const kept = form.setting({ label: "theme", tag: "div", control: form.input("mode", { "aria-labelledby": "other" }) });
    assert.equal(kept.children[1].attrs["aria-labelledby"], "other");
    assert.equal(form.setting({ label: "theme" }).children[0].children[0].attrs.id, undefined);
    assert.equal(form.field("f", "theme", form.textarea("t", 2)).children[0].attrs.id, "t-label");
    assert.equal(form.text("p", "x", "missingKey").children.length, 0);
    assert.equal(formMarkup(form.node("p", { title: 'a "b"' }, "<c>")), '<p title="a &quot;b&quot;">&lt;c&gt;</p>');
    assert.equal(expandForms('<div data-form="two"></div>', {}), '<div data-form="two"></div>');
    assert.equal(expandForms('<div data-form="one"></div>', { one: [form.check("on", { checked: true })] }), '<div data-form="one"><input id="on" type="checkbox" checked /></div>');
  });
});
