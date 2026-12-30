import { ATTRIBUTES, orderedAttributes, reusableAttributes, TRAITS, TRAIT_CHOICES } from "./profile-traits.js";
import { iconSvg, setIconButton } from "./icons.js";
import { showProfileTab } from "./profile-tabs.js";

const get = id => document.getElementById(id);
const make = (tag, cls, text = "") => {
  const node = document.createElement(tag);
  node.className = cls;
  node.textContent = text;
  return node;
};

function action(label, icon, click) {
  const button = make("button", "editor-action");
  button.type = "button";
  if (icon) button.innerHTML = iconSvg(icon);
  button.append(label);
  button.onclick = click;
  return button;
}

function dialog(title, children, copy) {
  const box = make("dialog", "editor-dialog");
  const heading = make("header", "editor-line");
  const close = action("", "", () => box.close());
  setIconButton(close, "cancel", copy.closeMedia);
  heading.append(make("h2", "", title), close);
  box.append(heading, ...children);
  box.setAttribute("aria-label", title);
  box.onclose = () => box.remove();
  document.body.append(box);
  box.showModal();
  return box;
}

export function mountCharacterEditor({ copy, locale, profiles, search, preview, memory }) {
  const traits = ATTRIBUTES;
  const fields = get("profile-panel-physical");
  const heading = make("header", "editor-line");
  const chips = make("div", "editor-pills");
  fields.prepend(heading, chips);
  for (const {id} of traits) get(id).parentElement.hidden = true;
  const identity = get("profile-identity").querySelector(".identity-fields");
  const input = get("profile-handle");
  const handle = input.parentElement;
  input.maxLength = 33;
  input.placeholder = "@mara";
  identity.append(handle, get("profile-relationship").parentElement, get("profile-description").parentElement);
  get("profile-panel-personality").prepend(get("profile-identity"));
  const media = get("persona-media").parentElement;
  get("profile-panel-writing").prepend(get("profile-tone").parentElement);
  get("character-search").oninput = search;
  get("preview-profile").onclick = () => dialog(copy().previewPrompt, [make("p", "prompt-preview", preview())], copy());
  get("profile-tabs").addEventListener("click", event => {
    if (event.target.closest("#profile-tab-memory")) memory();
  });
  let order = [];
  const fieldFor = key => traits.find(t => t.key === key);
  const labelFor = item => typeof item === "string" ? copy()[fieldFor(item).label] : item.name;
  const valueFor = item => typeof item === "string" ? get(fieldFor(item).id).value : item.value;
  const hint = make("p", "note attribute-hint");
  heading.after(hint);
  function changed(index) {
    renderTraits();
    chips.dispatchEvent(new Event("input", { bubbles:true }));
    chips.children[index]?.querySelector("button")?.focus();
  }
  function move(from, to) {
    if (from === to || to < 0 || from < 0 || to >= order.length) return;
    order.splice(to, 0, order.splice(from, 1)[0]);
    changed(to);
  }
  function edit(index = -1) {
    const item = order[index];
    const select = make("select", "");
    if (!item || typeof item !== "string") select.add(new Option(copy().customAttribute, ""));
    const reusable = new Map();
    if (!item) {
      const group = make("optgroup", "");
      group.label = copy().savedAttributes;
      for (const choice of reusableAttributes(profiles(), order, copy())) {
        const id = "custom-" + reusable.size;
        reusable.set(id, choice);
        group.append(new Option(choice.name, id));
      }
      if (reusable.size) select.append(group);
    }
    for (const t of traits) {
      if (item === t.key || (!item && !order.includes(t.key))) select.add(new Option(copy()[t.label], t.key));
    }
    select.hidden = !!item;
    select.setAttribute("aria-label", copy().addAttribute);
    const name = make("input", "");
    name.placeholder = copy().attributeName;
    name.setAttribute("aria-label", name.placeholder);
    name.value = item?.name || "";
    name.oninput = () => name.setCustomValidity("");
    const input = make("input", "");
    const list = make("datalist", "");
    list.id = "trait-values";
    input.setAttribute("list", list.id);
    input.required = true;
    select.onchange = () => {
      const field = fieldFor(select.value);
      const saved = reusable.get(select.value);
      name.hidden = !!field || !!saved;
      name.required = !name.hidden;
      name.setCustomValidity("");
      input.value = item ? valueFor(item) : "";
      input.placeholder = field ? copy()[field.label] : copy().attributeValue;
      input.setAttribute("aria-label", input.placeholder);
      const suggestions = saved ? [...saved.values] : (TRAIT_CHOICES[locale()] || TRAIT_CHOICES["en-US"])[field?.key] || [];
      list.replaceChildren(...suggestions.map(value => new Option(value, value)));
    };
    select.onchange();
    const form = make("form", "stack");
    const save = make("button", "primary", item ? copy().save : copy().addAttribute);
    form.append(select, name, input, list, save);
    const box = dialog(item ? labelFor(item) : copy().addAttribute, [form], copy());
    form.onsubmit = event => {
      event.preventDefault();
      const value = input.value.trim();
      if (!value) return input.focus();
      const key = fieldFor(select.value)?.key;
      const title = reusable.get(select.value)?.name || name.value.trim();
      if (key) get(fieldFor(key).id).value = value;
      else {
        if (!title) return name.focus();
        const matches = text => text.toLowerCase() === title.toLowerCase();
        if (TRAITS.some(t => matches(copy()[t.label]) || matches(t.key)) ||
            order.some((entry, i) => i !== index && matches(labelFor(entry)))) {
          name.setCustomValidity(copy().attributeTaken);
          name.reportValidity();
          return;
        }
      }
      const target = item ? index : order.length;
      order[target] = key || { name:title, value };
      box.close();
      changed(target);
    };
    (name.hidden || item ? input : name).focus();
  }
  function renderTraits() {
    const add = action(copy().addAttribute, "plus", () => edit());
    heading.replaceChildren(make("h3", "section-title", copy().visualIdentity), add);
    hint.textContent = copy().attributeOrderHint;
    hint.hidden = order.length < 2;
    chips.replaceChildren();
    order.forEach((item, index) => {
      const name = labelFor(item);
      const chip = make("div", "trait");
      const change = action(name, "");
      change.append(make("strong", "", valueFor(item)));
      change.setAttribute("aria-keyshortcuts", "Alt+ArrowLeft Alt+ArrowRight");
      change.onkeydown = event => {
        if (!event.altKey || !["ArrowLeft","ArrowRight"].includes(event.key)) return;
        event.preventDefault();
        move(index, index + (event.key === "ArrowLeft" ? -1 : 1));
      };
      // Capture the pointer so the native webview cannot take over as a file drag.
      let start, target, moved;
      change.onpointerdown = event => {
        if (event.button !== 0 || !event.isPrimary) return;
        start = event;
        moved = false;
        change.setPointerCapture(event.pointerId);
      };
      change.onpointermove = event => {
        if (start?.pointerId !== event.pointerId) return;
        if (!moved && Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY) < 5) return;
        moved = true;
        chip.classList.add("dragging");
        if (target) delete target.dataset.drop;
        target = document.elementFromPoint(event.clientX, event.clientY)?.closest(".trait");
        if (target === chip || target?.parentElement !== chips) target = null;
        if (target) target.dataset.drop = chip.compareDocumentPosition(target) & Node.DOCUMENT_POSITION_FOLLOWING ? "after" : "before";
      };
      change.onlostpointercapture = change.onpointerup = event => {
        if (start?.pointerId !== event.pointerId) return;
        start = null;
        chip.classList.remove("dragging");
        if (!target) return;
        delete target.dataset.drop;
        const to = Array.from(chips.children).indexOf(target);
        target = null;
        if (event.type === "pointerup") move(index, to);
      };
      change.onclick = event => {
        if (!moved || !event.detail) edit(index);
      };
      const remove = action("", "", () => {
        if (typeof item === "string") get(fieldFor(item).id).value = "";
        order.splice(index, 1);
        changed(Math.min(index, order.length - 1));
        if (!order.length) heading.querySelector("button").focus();
      });
      setIconButton(remove, "cancel", copy().delete + " " + name);
      chip.append(change, remove);
      chips.append(chip);
    });
  }
  showProfileTab(get, "personality");
  function render() {
    const user = get("profile-kind").value === "user";
    handle.hidden = user;
    media.hidden = user;
    get("profile-kind").parentElement.hidden = !!get("profile-id").value;
    get("profile-tab-writing").hidden = user;
    get("profile-tab-memory").hidden = user;
    for (const id of ["profile-story","profile-limits"]) get(id).parentElement.hidden = user;
    if (get("profile-tabs").querySelector('[aria-selected="true"][hidden]')) showProfileTab(get, "personality");
    get("character-search").placeholder = copy().searchCharacters;
    for (const [field,key] of Object.entries({
      name:"profileName", description:"descriptionHint", relationship:"relationship",
      outfit:"outfitHint", distinguishing:"marksHint", features:"featuresHint",
      story:"storyHint", limits:"limitsHint", tone:"tone", style:"voiceHint", examples:"examplesHint",
    })) get("profile-" + field).placeholder = copy()[key];
    renderTraits();
  }
  return {
    render,
    load(profile) { order = orderedAttributes(profile); },
    attributes() { return order.slice(); },
  };
}

export function mountMemory(copy, labelDrafts) {
  const panel = get("profile-panel-memory");
  const tabs = make("div", "editor-pills");
  const filters = make("div", "editor-pills");
  const empty = make("p", "note");
  const entries = [get("bank-facts"), get("bank-summaries")];
  const sources = {addedByYou:"persona", editedByYou:"memoryEdited", generatedByAI:"sparkles", editedByAI:"memoryAiEdited"};
  const excluded = new Set();
  let active = 0;
  const toolbar = make("div", "editor-line memory-toolbar");
  const drafts = ["bank-fact", "bank-summary"].map(id => get(id));
  const forms = drafts.map(draft => draft.closest(".field-actions"));
  const add = action("", "plus", () => {
    drafts[active].value = "";
    get(drafts[active].id + "-id").value = "";
    openDraft(active);
  });
  const cancel = action("", "cancel", () => {
    drafts[active].value = "";
    get(drafts[active].id + "-id").value = "";
    paint();
    add.focus();
  });
  toolbar.append(tabs, add);
  panel.append(empty, toolbar, filters, ...entries);
  function openDraft(index) {
    active = index;
    paint(true);
    drafts[index].focus();
  }
  function paint(open = false) {
    toolbar.hidden = !empty.hidden;
    const editing = open || Boolean(drafts[active].value || get(drafts[active].id + "-id").value);
    const label = active ? copy().addSummary : copy().addFact;
    add.innerHTML = iconSvg("plus");
    add.append(label);
    add.hidden = editing;
    labelDrafts(copy());
    cancel.innerHTML = iconSvg("cancel");
    cancel.append(copy().cancel);
    forms[active].append(cancel);
    forms[active].hidden = !editing;
    entries.forEach((entry,index) => {
      entry.hidden = active !== index || !empty.hidden;
      for (const item of entry.querySelectorAll(".memory-item")) {
        item.hidden = item.dataset.sources.split(" ").some(key => excluded.has(key));
      }
    });
    for (const button of filters.children) button.setAttribute("aria-pressed", String(!excluded.has(button.dataset.source)));
    [...tabs.children].forEach((button,index) => button.setAttribute("aria-pressed", String(index === active)));
  }
  function refresh(ready) {
    empty.textContent = copy().saveBeforeMemory;
    empty.hidden = ready;
    filters.hidden = tabs.hidden = !ready;
    filters.replaceChildren(...Object.entries(sources).map(([key,icon]) => {
      const button = action(copy()[key], icon, () => {
        if (excluded.has(key)) excluded.delete(key);
        else excluded.add(key);
        paint();
      });
      button.dataset.source = key;
      return button;
    }));
    tabs.replaceChildren(...entries.map((entry,index) => {
      const label = index ? copy().bankSummaries : copy().bankFacts;
      return action(label + " · " + entry.querySelectorAll(".memory-item").length, "", () => {active = index; paint();});
    }));
    paint();
  }
  function mark(row, entry) {
    const ai = entry.origin === "model" || (!entry.origin && entry.chat_id);
    const keys = [ai ? "generatedByAI" : "addedByYou"];
    if (entry.user_edited && ai || entry.edited_by === "user") keys.push("editedByYou");
    if (entry.edited_by === "model") keys.push("editedByAI");
    row.dataset.sources = keys.join(" ");
    const icons = make("span", "memory-marks");
    for (const key of keys) {
      const mark = make("span", "");
      mark.dataset.source = key;
      mark.title = copy()[key];
      mark.setAttribute("role","img");
      mark.setAttribute("aria-label", mark.title);
      mark.innerHTML = iconSvg(sources[key]);
      icons.append(mark);
    }
    row.prepend(icons);
  }
  refresh(false);
  return {refresh, mark, openDraft};
}
