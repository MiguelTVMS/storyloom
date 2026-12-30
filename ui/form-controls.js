import { markupText } from "./i18n.js";
import { iconSvg, setIconButton } from "./icons.js";

// The tallest a composer text box grows, matching `.composer-box textarea`.
const COMPOSER_HEIGHT = 180;

// Shared builders for the app's forms. See docs/forms.md.
export function controlKit(document) {
  function element(tag, properties = {}, children = []) {
    const node = document.createElement(tag);
    const { id, ...rest } = properties;
    if (id) node.id = id;
    Object.assign(node, rest);
    children.forEach((child) => node.append(child));
    return node;
  }

  function button(id, icon, label, action, primary = false) {
    const node = element("button", { id, type: "button", className: primary ? "primary" : "" });
    setIconButton(node, icon, label);
    node.addEventListener("click", () => action());
    return node;
  }

  function help(id, label, open) {
    const node = button(id, "help", label, open);
    node.classList.add("quiet");
    node.classList.add("help-link");
    return node;
  }

  function textButton(id, label, action, className = "") {
    const node = element("button", { id, type: "button", className, textContent: label });
    node.addEventListener("click", () => action());
    return node;
  }

  function chip(id, label, pressed, action) {
    const node = textButton(id, label, action, "chip");
    node.setAttribute("aria-pressed", String(pressed));
    return node;
  }

  function row(icon, title, note, controls = [], className = "setting", tag = "div") {
    const text = element("span", { className: "setting-text" }, [element("span", { className: "setting-name", textContent: title })]);
    if (note) text.append(element("span", { className: "note", textContent: note }));
    const mark = icon ? [element("span", { className: "setting-icon", innerHTML: iconSvg(icon) })] : [];
    return element(tag, { className }, [...mark, text, ...controls]);
  }

  function field(label, control, className = "field") {
    return element("label", { className }, [element("span", { textContent: label }), control]);
  }

  function fieldset(title, children, className = "response-format") {
    return element("fieldset", { className }, [element("legend", { textContent: title }), ...children]);
  }

  function note(text, id = "") {
    const node = element("p", { id, className: "note", textContent: text });
    node.setAttribute("role", "status");
    return node;
  }

  function option(value, text) {
    return element("option", { value, textContent: text });
  }

  function onEnter(node, submit) {
    node.addEventListener("keydown", (event) => {
      if (event.key !== "Enter") return undefined;
      event.preventDefault?.();
      return submit();
    });
  }

  function select(id, label, options, value, onPick, { submit = null } = {}) {
    const node = element("select", { id }, options.map(([key, text]) => option(key, text)));
    node.value = value;
    node.setAttribute("aria-label", label);
    node.addEventListener("change", () => onPick(node.value));
    if (submit) onEnter(node, submit);
    return node;
  }

  function input(id, label, value, onInput, { secret = false, placeholder = "", submit = null, type = "text", min, max, step } = {}) {
    const node = element("input", { id, type: secret ? "password" : type, value, placeholder, spellcheck: false, autocomplete: secret ? "new-password" : "off" });
    if (min !== undefined) node.min = String(min);
    if (max !== undefined) node.max = String(max);
    if (step !== undefined) node.step = String(step);
    node.setAttribute("aria-label", label);
    if (onInput) node.addEventListener("input", () => onInput(node.value));
    if (submit) onEnter(node, submit);
    return node;
  }

  function textarea(id, label, value, onInput, rows = 3) {
    const node = element("textarea", { id, rows, value });
    node.setAttribute("aria-label", label);
    if (onInput) node.addEventListener("input", () => onInput(node.value));
    return node;
  }

  function check(id, label, checked, onChange) {
    const node = element("input", { id, type: "checkbox", checked });
    node.setAttribute("aria-label", label);
    node.addEventListener("change", () => onChange(node.checked));
    return node;
  }

  function control(...children) {
    return element("span", { className: "setting-control conversation-control" }, children);
  }

  function round(id, icon, label, action, ...names) {
    const node = button(id, icon, label, action);
    ["quiet", "round", ...names].forEach((name) => node.classList.add(name));
    return node;
  }

  // The message bar of chats and the assistant: status, a growing text box, speech, stop, and send.
  function composer(copy, { ids, before = [], after = [], notice = null, textSend = false, onInput = () => {}, onSend, onStop }) {
    const activityLabel = element("span", { id: ids.activityLabel });
    const dots = element("span", { className: "chat-activity-icon" }, [element("i"), element("i"), element("i")]);
    dots.setAttribute("aria-hidden", "true");
    const activity = element("p", { id: ids.activity, className: "chat-activity", hidden: true }, [dots, activityLabel]);

    function fit() {
      input.style.height = "auto";
      input.style.height = `${Math.min(input.scrollHeight || 0, COMPOSER_HEIGHT)}px`;
    }

    function typed() {
      fit();
      onInput(input.value);
    }

    const input = textarea(ids.input, copy.message, "", typed, 1);
    input.placeholder = copy.message;
    input.setAttribute("aria-describedby", ids.hint);
    input.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" || event.shiftKey || event.isComposing) return undefined;
      event.preventDefault();
      return onSend();
    });

    const speech = round(ids.speech, "mic", copy.speechStart, () => {}, "speech-button");
    const stop = round(ids.stop, "stop", copy.stop, onStop, "composer-stop");
    stop.hidden = true;
    const send = textSend ? textButton(ids.send, copy.send, onSend, "primary composer-send") : button(ids.send, "send", copy.send, onSend, true);
    if (!textSend) send.classList.add("round");
    const box = element("div", { id: ids.box, className: "composer-box" }, [...before, input, speech, ...after, stop, send]);
    const hint = element("p", { id: ids.hint, className: "note", textContent: copy.composerHint });
    const children = [activity, ...(notice ? [notice] : []), box, element("div", { className: "composer-notes" }, [hint])];

    function showActivity(shown) {
      activity.hidden = !shown.text;
      activity.dataset.phase = shown.phase;
      activityLabel.textContent = shown.text;
    }

    function translate(next) {
      input.placeholder = next.message;
      input.setAttribute("aria-label", next.message);
      hint.textContent = next.composerHint;
      setIconButton(stop, "stop", next.stop);
      if (textSend) send.textContent = next.send;
      else setIconButton(send, "send", next.send);
    }

    return { children, activity, input, speech, stop, send, box, hint, fit, typed, showActivity, translate };
  }

  // An icon button that opens a hidden file input, with an optional line for the chosen file.
  function filePicker(id, buttonId, label, { accept, multiple = false, quiet = false, disabled = false, nameId = "" }) {
    const input = element("input", { id, type: "file", accept, multiple, hidden: true });
    const trigger = button(buttonId, "upload", label, () => input.click());
    if (quiet) trigger.classList.add("quiet");
    trigger.disabled = disabled;
    const name = nameId ? element("span", { id: nameId, className: "note" }) : null;
    if (name) trigger.setAttribute("aria-describedby", nameId);

    function translate(nextLabel, empty) {
      setIconButton(trigger, "upload", nextLabel);
      if (!name) return;
      const file = input.files?.[0];
      name.textContent = file ? file.name : empty;
      name.title = file ? file.name : "";
    }

    return { input, button: trigger, name, translate };
  }

  function build(spec) {
    const node = document.createElement(spec.tag);
    for (const [name, value] of Object.entries(spec.attrs)) node.setAttribute(name, value);
    for (const child of spec.children) node.append(typeof child === "string" ? child : build(child));
    return node;
  }

  return { element, button, help, textButton, chip, row, field, fieldset, note, option, select, input, textarea, check, control, round, composer, filePicker, build };
}

// Declarative forms. Each builder returns a description that `kit.build` turns
// into page elements. Text keys stay bound through data-i18n attributes.

const english = (key) => markupText(key, "en-US") ?? "";

function clean(attrs) {
  const out = {};
  for (const [name, value] of Object.entries(attrs)) {
    if (value === undefined || value === null || value === false) continue;
    out[name] = value === true ? "" : String(value);
  }
  return out;
}

function node(tag, attrs = {}, ...children) {
  return { tag, attrs: clean(attrs), children: children.flat(Infinity).filter((child) => child !== undefined && child !== null && child !== false && child !== "") };
}

function text(tag, id, key, attrs = {}) {
  return node(tag, { id, ...attrs, "data-i18n": key }, key ? english(key) : "");
}

function classes(...names) {
  return names.filter(Boolean).join(" ");
}

function help(topic, section, attrs = {}) {
  const label = english("helpOpen");
  return node("button", { ...attrs, class: "icon-button quiet help-link", type: "button", "data-help-topic": topic, "data-help-section": section, title: label, "aria-label": label });
}

function action(id, key, className = "icon-button", attrs = {}) {
  const label = key ? english(key) : undefined;
  return node("button", { id, class: className || undefined, type: "button", title: label, "aria-label": label, ...attrs });
}

function textButton(id, key, className, attrs = {}) {
  return text("button", id, key, { class: className, type: "button", ...attrs });
}

function chip(key, attrs = {}) {
  return node("button", { class: "chip", type: "button", ...attrs, "data-i18n": key }, english(key));
}

function input(id, attrs = {}) {
  return node("input", { id, ...attrs });
}

function range(min, max, step) {
  return { min, max, step };
}

function number(id, limits = {}, attrs = {}) {
  return input(id, { type: "number", ...limits, ...attrs });
}

function check(id, attrs = {}) {
  return input(id, { type: "checkbox", ...attrs });
}

function option(value, key, attrs = {}) {
  return node("option", { ...attrs, value, "data-i18n": key }, english(key));
}

function literal(value, label, attrs = {}) {
  return node("option", { ...attrs, value }, label);
}

function select(id, options = [], attrs = {}) {
  return node("select", { id, ...attrs }, options);
}

function textarea(id, rows, attrs = {}) {
  return node("textarea", { id, rows, ...attrs });
}

function note(id, key, attrs = {}) {
  return text("p", id, key, { class: "note", ...attrs });
}

function status(id, attrs = {}) {
  return note(id, undefined, { role: "status", hidden: true, ...attrs });
}

function alert(id) {
  return node("p", { id, class: "advanced-error", role: "alert", hidden: true });
}

function box(id, className, children = [], attrs = {}, tag = "div") {
  return node(tag, { id, class: className, ...attrs }, children);
}

function rows(id, children = [], { wide = false, hidden = false } = {}) {
  return box(id, classes("rows", wide && "wide-controls"), children, { hidden });
}

function actions(children, id, className) {
  return box(id, classes("actions", className), children);
}

function heading(id, key, helpLink, { tag = "h4", className = "group-title" } = {}) {
  const title = text(tag, id, key, { class: className });
  return helpLink ? box(undefined, "group-top", [title, helpLink]) : title;
}

function group(id, title, children, { help: helpLink, headingId = `${id}-heading`, headingTag = "h4", tag = "section", className = "group", hidden = false } = {}) {
  return box(id, className, [heading(headingId, title, helpLink, { tag: headingTag }), children], { "aria-labelledby": tag === "section" ? headingId : undefined, hidden }, tag);
}

function card(id, title, children, options = {}) {
  return group(id, title, children, { className: "setup-card", ...options });
}

function hint(id, noteId, key, helpLink, hidden = false) {
  return box(id, "setup-help-row", [note(noteId, key), helpLink], { hidden });
}

function labelled(control, labelId) {
  if (!labelId || !["input", "select", "textarea"].includes(control.tag) || control.attrs["aria-labelledby"]) return control;
  return { ...control, attrs: { ...control.attrs, "aria-labelledby": labelId } };
}

// A setting row. `label` and `note` are catalog keys; leave them out when code fills the text.
function setting(options) {
  const {
    id, icon, label, note: noteKey, noteId, noteHidden = false, help: helpLink, kind = "", hidden = false,
    tag = "label", labelFor, name = true,
  } = options;
  const controls = [options.control ?? []].flat();
  const first = controls.find((control) => ["input", "select", "textarea"].includes(control.tag));
  const labelId = options.labelId === undefined ? (first ? `${first.attrs.id}-label` : undefined) : options.labelId;
  const linked = tag === "div" && !labelFor ? controls.map((control) => labelled(control, labelId)) : controls;
  const words = box(undefined, "setting-text", [
    name && text("span", labelId, label, { class: "setting-name" }),
    (noteKey || noteId) && text("span", noteId, noteKey, { class: "note", hidden: noteHidden }),
  ], { for: labelFor }, labelFor ? "label" : "span");
  const toggle = kind === "check";
  return box(id, classes("setting", kind), [
    icon && node("span", { class: "setting-icon", "data-icon": icon }),
    words,
    toggle ? [helpLink, linked] : [linked, helpLink],
  ], { hidden }, tag);
}

// A number field with a slider beside it. Leave `limits` out for a number alone.
function slider(id, label, icon, limits, helpLink, { id: rowId, inputLimits = limits, note = true, extra = [] } = {}) {
  const described = { "aria-describedby": note ? `${id}-default` : undefined };
  const track = limits ? [
    text("span", `${id}-slider-name`, "sliderName", { hidden: true }),
    input(`${id}-slider`, { type: "range", ...limits, "aria-labelledby": `${id}-label ${id}-slider-name`, ...described }),
  ] : [];
  return setting({
    id: rowId, icon, label, labelId: `${id}-label`, noteId: note ? `${id}-default` : undefined, kind: "sampling", tag: "div", help: helpLink,
    control: [...track, number(id, inputLimits, described), ...extra],
  });
}

function field(id, label, control, helpLink) {
  const labelId = `${control.attrs.id}-label`;
  const title = text("span", labelId, label);
  return box(id, "field", [helpLink ? box(undefined, "setup-help-row", [title, helpLink], {}, "span") : title, labelled(control, labelId)]);
}

function snippet(id, labelId, buttons) {
  return box(undefined, "mcp-snippet", [node("pre", { id, tabindex: "0", "aria-labelledby": labelId }), buttons]);
}

function linkNote(id, className, marker, linkHidden = false) {
  return node("p", { id, class: className, hidden: true }, node("span", { [marker]: true }), " ", node("a", { href: "", target: "_blank", rel: "noopener", hidden: linkHidden }));
}

function searchField(control) {
  return box(undefined, "search-field", [node("span", { "data-icon": "search" }), control]);
}

function placeholder(key) {
  return { placeholder: english(key), "data-i18n-placeholder": key };
}

function aria(key) {
  return { "aria-label": english(key), "data-i18n-aria": key };
}

export const form = {
  node, text, help, action, textButton, chip, input, range, number, check, option, literal, select, textarea,
  note, status, alert, box, rows, actions, heading, group, card, hint, setting, slider, field, snippet, linkNote, searchField, aria, placeholder,
};

const VOID = new Set(["input"]);
const escape = (value) => value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

// Writes a description as HTML, so checks that read the page see the same forms.
export function formMarkup(spec) {
  if (typeof spec === "string") return escape(spec);
  const attrs = Object.entries(spec.attrs).map(([name, value]) => (value === "" && (name === "hidden" || name === "checked" || name.startsWith("data-")) ? ` ${name}` : ` ${name}="${escape(value)}"`)).join("");
  if (VOID.has(spec.tag)) return `<${spec.tag}${attrs} />`;
  return `<${spec.tag}${attrs}>${spec.children.map(formMarkup).join("")}</${spec.tag}>`;
}

// Fills every element marked data-form with the form of that name.
export function mountForms(document, forms) {
  const kit = controlKit(document);
  document.querySelectorAll("[data-form]").forEach((holder) => {
    const specs = forms[holder.getAttribute("data-form")];
    if (specs) holder.replaceChildren(...specs.map(kit.build));
  });
}

export function expandForms(markup, forms) {
  return markup.replace(/(<(\w+)[^>]*\sdata-form="([^"]+)"[^>]*>)<\/\2>/g, (all, open, tag, name) => (forms[name] ? `${open}${forms[name].map(formMarkup).join("\n")}</${tag}>` : all));
}
