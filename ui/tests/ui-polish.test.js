import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { form } from "../form-controls.js";
import { renderHelpNav } from "../help.js";
import { iconSvg } from "../icons.js";
import { columnSizes, keyResize } from "../layout.js";
import { createAppModal } from "../modal.js";
import { revealStackedDetail } from "../search-view.js";
import { renderedPage } from "./form-page.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function fakeDocument() {
  const nodes = new Map();
  const make = (tag, id = "") => {
    const listeners = {};
    const node = {
      tag, id, hidden: false, open: false, dataset: {}, attributes: {}, children: [], className: "", textContent: "",
      setAttribute(name, value) { this.attributes[name] = value; },
      removeAttribute(name) { delete this.attributes[name]; },
      append(child) { this.children.push(child); },
      replaceChildren(...children) { this.children = children; },
      addEventListener(type, listener) { listeners[type] = listener; },
      click() { listeners.click?.(); },
      focus() { doc.focused = this.id; },
      show() { this.open = true; },
      showModal() { this.open = true; },
      close() { this.open = false; },
    };
    return node;
  };
  const doc = { focused: "", createElement: (tag) => make(tag), getElementById: (id) => nodes.get(id) };
  for (const id of ["app-modal", "app-modal-text", "app-modal-actions", "app-modal-help"]) nodes.set(id, make("div", id));
  return doc;
}

describe("interface polish", () => {
  test("lists the sections of the open Help topic under that topic", () => {
    const doc = fakeDocument();
    const nav = doc.createElement("nav");
    const opened = [];
    const pages = [
      { id: "chats", language: "en-US", markdown: "# Chats {#chats}\n\n## What it is {#what-it-is}\n" },
      { id: "memory", language: "en-US", markdown: "# Memory {#memory}\n\n## How to use {#how-to-use}\n" },
    ];
    renderHelpNav(doc, nav, pages, "chats", (topic, section) => opened.push(`${topic}/${section}`));
    assert.deepEqual(nav.children.map((node) => node.textContent), ["Chats", "What it is", "Memory"]);
    assert.equal(nav.children[0].attributes["aria-current"], "true");
    assert.equal(nav.children[1].dataset.section, "what-it-is");
    nav.children[1].click();
    nav.children[2].click();
    assert.deepEqual(opened, ["chats/what-it-is", "memory/"]);
    renderHelpNav(doc, nav, pages, "", () => {});
    assert.equal(nav.children.length, 2);
  });

  test("resizes a focused column divider with the arrow keys", () => {
    const sizes = columnSizes();
    assert.equal(keyResize(sizes, "chat_rail", { key: "ArrowRight" }, false).chat_rail, 296);
    assert.equal(keyResize(sizes, "chat_rail", { key: "ArrowLeft", shiftKey: true }, false).chat_rail, 232);
    assert.equal(keyResize(sizes, "chat_panel", { key: "ArrowLeft" }, true).chat_panel, 316);
    assert.equal(keyResize(sizes, "chat_rail", { key: "Tab" }, false), null);
    assert.match(read("app.js"), /keyResize\(columnState, splitter\.dataset\.split/);
  });

  test("names each confirmation choice and focuses Cancel first", async () => {
    const doc = fakeDocument();
    const modal = createAppModal(doc, { setIconButton(button, _icon, label) { button.title = label; } });
    const pending = modal.confirm({
      text: "Delete?",
      actions: [
        { id: "yes", icon: "delete", label: "Delete", value: true, primary: true },
        { id: "no", icon: "cancel", label: "Cancel", value: false },
      ],
    });
    const [yes, no] = doc.getElementById("app-modal-actions").children;
    assert.equal(yes.className, "app-modal-choice primary");
    assert.equal(no.className, "app-modal-choice");
    assert.equal(yes.children[0].textContent, "Delete");
    assert.equal(doc.focused, "no");
    no.click();
    assert.equal(await pending, false);
    modal.confirm({ text: "Nothing", actions: [] });
    modal.close();
    modal.notice("Saved", { cancel: "Close" });
    assert.equal(doc.getElementById("app-modal-actions").children[0].className, "icon-button quiet");
  });

  test("uses icons that exist and keeps header actions as icon buttons", () => {
    const app = read("app.js");
    for (const [, name] of app.matchAll(/icon: "([^"]+)"/g)) assert.ok(iconSvg(name), name);
    const page = renderedPage();
    assert.match(page, /id="copy-profile" class="icon-button quiet"/);
    assert.match(page, /id="hide-panel" class="icon-button quiet"/);
    assert.match(app, /setIconButton\(\$\("copy-profile"\), "copy", copy\.copy\)/);
    assert.match(app, /setIconButton\(\$\("hide-panel"\), "cancel", copy\.hidePanel\)/);
    assert.doesNotMatch(page, /model-config-note/);
  });

  test("gives model search a translated placeholder", () => {
    assert.deepEqual(form.placeholder("search"), { placeholder: "Search", "data-i18n-placeholder": "search" });
    assert.match(renderedPage(), /id="search-query"[^>]*placeholder="Search models" data-i18n-placeholder="conversation\.searchType"/);
  });

  test("scrolls to a search result opened under the list", () => {
    let scrolled = 0;
    const layout = (top) => (id) => (id === "search-results"
      ? { getBoundingClientRect: () => ({ bottom: 500 }) }
      : { getBoundingClientRect: () => ({ top }), scrollIntoView: () => { scrolled += 1; } });
    assert.equal(revealStackedDetail(layout(508)), true);
    assert.equal(revealStackedDetail(layout(0)), false);
    assert.equal(scrolled, 1);
  });

  test("keeps narrow windows usable and small buttons square", () => {
    const css = read("styles.css");
    assert.match(css, /\.chats-screen, \.profiles-screen, \.memory-screen, \.models-screen, \.settings-screen, \.panel-hidden \.chats-screen \{\s*grid-template-columns: minmax\(0, 1fr\);/);
    assert.doesNotMatch(css, /\.panel-hidden \.chats-screen \{[^}]*--model-rail/);
    assert.match(css, /\.help-link \{[^}]*min-height: 0;/);
    assert.match(css, /\.section:not\(\[hidden\]\) ~ \.section/);
    assert.match(css, /\.download-list:empty \{ display: none; \}/);
    assert.doesNotMatch(css, /--radius-control|font-size: 0\.\d+rem/);
    assert.doesNotMatch(css, /,[ \t]+$/m);
    assert.match(css, /^\.model-types \{ display: contents; \}/m);
  });
});
