import { readFileSync } from "node:fs";

import { mountChatForms } from "../chat-forms.js";
import { expandForms } from "../form-controls.js";
import { STRINGS } from "../i18n.js";
import { PAGE_FORMS } from "../page-forms.js";
import { mountProfileForms } from "../profile-forms.js";

const source = readFileSync(new URL("../index.html", import.meta.url), "utf8");

class Node {
  constructor(tag) {
    Object.assign(this, { tag, id: "", children: [], attributes: {}, dataset: {}, style: {}, listeners: {}, textContent: "", innerHTML: "" });
    this.classes = new Set();
    this.classList = {
      add: (name) => this.classes.add(name),
      contains: (name) => this.classes.has(name),
    };
  }
  get className() { return [...this.classes].join(" "); }
  set className(value) { this.classes.clear(); String(value).split(/\s+/).filter(Boolean).forEach((name) => this.classes.add(name)); }
  append(...children) { this.children.push(...children); }
  prepend(...children) { this.children.unshift(...children); }
  setAttribute(name, value) { this.attributes[name] = String(value); }
  getAttribute(name) { return this.attributes[name] ?? null; }
  addEventListener(name, listener) { (this.listeners[name] ||= []).push(listener); }
  fire(name, event = {}) { return (this.listeners[name] || []).map((listener) => listener(event)); }
  click() { return this.fire("click"); }
  focus() { this.focused = true; }
}

export function formPage(hooks = {}) {
  const hosts = {};
  for (const [, name] of source.matchAll(/data-form="([\w-]+)"/g)) hosts[`[data-form="${name}"]`] = new Node("div");
  for (const id of ["memory-panel", "profile-panel-gallery"]) hosts[id] = new Node("div");
  const document = {
    createElement: (tag) => new Node(tag),
    querySelector: (selector) => hosts[selector],
    getElementById: (id) => hosts[id],
  };
  mountChatForms(document, STRINGS["en-US"], hooks);
  mountProfileForms(document, STRINGS["en-US"], hooks);
  const nodes = [];
  const walk = (node) => node.children.forEach((child) => { nodes.push(child); walk(child); });
  Object.values(hosts).forEach(walk);
  return { hosts, nodes, get: (id) => nodes.find((node) => node.id === id) };
}

const escape = (value) => String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;");

function markup(node) {
  const attributes = [];
  const add = (name, value) => { if (value !== undefined && value !== "") attributes.push(`${name}="${escape(value)}"`); };
  add("id", node.id);
  add("class", node.className);
  add("type", node.type);
  add("rows", node.rows);
  add("placeholder", node.placeholder);
  add("accept", node.accept);
  if (node.tag === "option") attributes.push(`value="${escape(node.value)}"`);
  for (const [name, value] of Object.entries(node.attributes)) attributes.push(`${name}="${escape(value)}"`);
  for (const [name, value] of Object.entries(node.dataset)) add(`data-${name.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`, value);
  for (const name of ["hidden", "disabled", "multiple"]) if (node[name]) attributes.push(name);
  const open = [node.tag, ...attributes].join(" ");
  if (node.tag === "input") return `<${open} />`;
  return `<${open}>${node.innerHTML}${escape(node.textContent)}${node.children.map(markup).join("")}</${node.tag}>`;
}

// index.html with the kit-built forms in place.
export function renderedPage() {
  const { hosts } = formPage();
  const inside = (key) => hosts[key].children.map(markup).join("");
  return expandForms(source, PAGE_FORMS)
    .replace(/(<div [^>]*data-form="([\w-]+)"[^>]*>)([\s\S]*?)<\/div>/g, (tag, open, name, body) => `${open}${body}${inside(`[data-form="${name}"]`)}</div>`)
    .replace(/(<section id="memory-panel"[^>]*>)/, (tag) => tag + inside("memory-panel"))
    .replace(/(<div id="gallery-grid"[^>]*><\/div>\s*<\/section>)/, (tag) => tag + inside("profile-panel-gallery"));
}
