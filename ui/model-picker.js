import { fill } from "./i18n.js";
import { machineGroups, modelOptions, option } from "./model-groups.js";
import { guardOptionChoices, optionLabel, optionTypeModel } from "./model-options.js";
import { guardChoices, typeModel } from "./model-settings.js";
import { conversationSource, formatLabel, isExternalModel, localModels } from "./model-view.js";

// The value of the None choice in every model menu.
export const NO_MODEL = "none";

// A model menu is a list of groups: { label, items: [{ value, label }] }.
export function modelMenu(choices, copy, textOf) {
  return machineGroups(choices, (model) => model.spec.id, choices, copy)
    .map((group) => ({ label: group.label, items: group.items.map((model) => ({ value: model.spec.id, label: textOf(model) })) }));
}

export function guardMenu(models, settings, copy, optionsLocale = "", picking = "") {
  const choices = optionsLocale ? guardOptionChoices(models, settings, optionsLocale) : guardChoices(models, settings);
  const named = choices.named.filter((model) => !isExternalModel(model.spec.id) || model.spec.id === settings.guard_model_id || model.spec.id === picking);
  const others = localModels(choices.others);
  const active = optionsLocale ? optionTypeModel(models, settings, "guard", optionsLocale) : typeModel(models, settings, "guard");
  const chosen = settings.guard_model_id || "";
  const entry = (model) => ({
    value: model.spec.id,
    label: optionsLocale ? optionLabel(model, "guard", optionsLocale, copy) : `${model.spec.name} (${formatLabel(model.spec.format, copy)})`,
  });
  const guards = named.map(entry);
  if (!active) guards.unshift({ value: chosen, label: chosen ? fill(copy.notInstalledModel, { model: chosen }) : copy.guardNone });
  const menu = [{ label: copy.networkThisMachine, items: guards }];
  if (others.length) menu.push({ label: `${copy.networkThisMachine} · ${copy.guardOthers}`, items: others.map(entry) });
  return { menu, value: active ? active.spec.id : chosen };
}

export function menuValues(menu) {
  return menu.flatMap((group) => group.items.map((item) => item.value));
}

// Fills any model dropdown. `none` adds the None choice; `local` keeps only this computer's models.
export function fillModelMenu(select, make, menu, value, { none = "", local = false, placeholder = "" } = {}) {
  const groups = local
    ? menu.map((group) => ({ label: group.label, items: group.items.filter((item) => item.value && conversationSource(item.value) === "local") })).filter((group) => group.items.length)
    : menu;
  const items = modelOptions(make, groups, (item) => item.value, (item) => item.label);
  if (none) items.unshift(option(make, NO_MODEL, none));
  if (local && conversationSource(value) !== "local") {
    const waiting = option(make, "", placeholder);
    waiting.disabled = true;
    select.replaceChildren(waiting, ...items);
    select.value = "";
    return;
  }
  select.replaceChildren(...items);
  select.value = value || (none ? NO_MODEL : "");
}

export function pickedModel(value) {
  return value === NO_MODEL ? "" : value;
}

// The searchable list form of the model picker.
export function modelList(kit) {
  const { element, button, row } = kit;

  function choice({ id, icon, title, detail, inUse, chosen, label, onPick, busy, extra = [] }) {
    const action = inUse ? element("span", { className: "conversation-in-use", textContent: chosen }) : button(id, "check", label, onPick);
    action.disabled = busy;
    const line = row(icon, title, detail, [...extra, action], `setting conversation-choice${inUse ? " in-use" : ""}`);
    line.setAttribute("role", "listitem");
    return line;
  }

  function group(label, lines) {
    const heading = element("h5", { className: "section-title conversation-machine", textContent: label });
    const node = element("div", { className: "conversation-group" }, [heading, ...lines]);
    node.setAttribute("role", "group");
    node.setAttribute("aria-label", label);
    return node;
  }

  function search({ label, query, onQuery, submit, tools }) {
    const list = element("div", { id: "conversation-choices", className: "conversation-choices" });
    list.setAttribute("role", "list");
    list.setAttribute("aria-label", label);
    const field = kit.input("conversation-search", label, query, onQuery, { placeholder: label, type: "search", submit });
    return { list, bar: element("div", { className: "conversation-search" }, [field, ...tools]) };
  }

  return { choice, group, search };
}

// The speech-to-text engine of each computer. Choosing one decides which computer transcribes.
export function createSpeechChoice({ select, note, make, backend, copy, onError }) {
  let view = null;
  let plan = null;
  let shown = "";

  function render() {
    const c = copy();
    const route = (view?.routes || []).find((item) => item.kind === "speech");
    const machine = route?.machine || "";
    const allowed = view?.allowed || [];
    const key = JSON.stringify([c.networkThisMachine, machine, route?.available, route?.choices, allowed.map((item) => [item.id, item.name]), plan?.engine, plan?.model_name]);
    if (key === shown) return;
    shown = key;
    const engine = plan?.engine === "remote" ? (plan.os_available ? "os" : "local") : plan?.engine;
    const here = engine === "local" && plan.model_name ? plan.model_name : engine === "os" ? c.speechSystemEngine : c.speechOwnEngine;
    const nameOf = (id) => allowed.find((item) => item.id === id)?.name || id;
    const groups = [{ label: c.networkThisMachine, items: [{ value: "", label: here }] }];
    const reachable = route?.choices || [];
    for (const item of allowed) {
      const away = item.id === machine && !reachable.includes(item.id);
      if (!away && !reachable.includes(item.id)) continue;
      groups.push({
        label: away ? c.networkUnavailableChoice.replace("{machine}", item.name) : item.name,
        items: [{ value: `remote:${item.id}:speech`, label: `${item.name} · ${c.speechOwnEngine}` }],
      });
    }
    fillModelMenu(select, make, groups, machine ? `remote:${machine}:speech` : "");
    const unavailable = Boolean(machine) && !route.available;
    note.textContent = unavailable ? c.networkRouteUnavailable.replace("{machine}", nameOf(machine)) : c.speechModelNote;
  }

  async function show(next) {
    const first = view === null || next?.speech_machine !== view.speech_machine || !plan;
    view = next;
    render();
    if (!first) return;
    try {
      plan = await backend.invoke("speech_plan");
    } catch (_err) {
      plan = null;
    }
    render();
  }

  select.addEventListener("change", async () => {
    const id = select.value ? select.value.split(":")[1] : "";
    try {
      await show(await backend.invoke("network_action", { request: { action: "route", kind: "speech", id } }));
    } catch (err) {
      shown = "";
      render();
      onError(String(err?.message || err));
    }
  });

  return { show, render };
}

// The model a page's form holds, without a hidden dropdown behind it.
export function createModelChoice() {
  let menu = [];
  let value = "";
  const has = (id) => menuValues(menu).includes(id);
  return {
    menu: () => menu,
    value: () => value,
    // Like a dropdown, only a listed model can be held.
    set(id) {
      value = has(id) ? id : "";
    },
    fill(next, id) {
      menu = next;
      value = has(id) ? id : menuValues(menu)[0] || "";
    },
  };
}
