import { localizeError } from "./core-errors.js";
import { conversationCopy } from "./conversation-copy.js";
import { machineGroups } from "./model-groups.js";
import { fillModelMenu, modelList, modelMenu, pickedModel } from "./model-picker.js";
import { createProviderPicker, fillProviderPicker } from "./provider-picker.js";
import { conversationSource, isExternalModel, isRemoteModel, modelReadsImages, modelsForType } from "./model-view.js";
import { priceText } from "./model-price.js";
import { fill } from "./i18n.js";
import { conversationPicks, offeredChoices, optionChoices, optionLabel } from "./model-options.js";
import { controlKit, LOCAL_PROVIDER, NETWORK_PROVIDER, providerName, providerOf, registeredProviders, servingProviders } from "./provider-controls.js";

export const SOURCES = ["local", "network", "api", "cli"];

export function pickerSource(id) {
  return conversationSource(id);
}
export const SHOWN_MODELS = 40;

export function modelOwner(id) {
  return isExternalModel(id) ? String(id).split(":")[1] : "";
}

// The model pages whose Local models are chosen from a searchable list.
export const SEARCHED_TYPES = ["conversation", "image_generation", "audio", "embedding"];

// The provider the search button at the top of a model page starts in.
export function pageSearchProvider(type, provider) {
  return type !== "conversation" && SEARCHED_TYPES.includes(type) ? provider : "";
}

export function availableChoices(models, source, type = "conversation") {
  return modelsForType(models, type)
    .filter((model) => model.installed && !model.missing && pickerSource(model.spec.id) === source)
    .map((model) => ({ id: model.spec.id, model: model.spec.id, name: model.spec.name, vision: modelReadsImages(model), context: null }));
}

// The models of one type on the computers allowed on the local network.
export function networkChoices(models, type) {
  return modelsForType(models, type)
    .filter((model) => model.installed && !model.missing && isRemoteModel(model.spec.id))
    .map((model) => ({ id: model.spec.id, model: model.spec.id, name: model.spec.name, vision: modelReadsImages(model), context: null }));
}

// Gives every computer a share of a long list.
export function shareShown(groups, limit = SHOWN_MODELS) {
  const per = Math.max(1, Math.floor(limit / Math.max(1, groups.length)));
  const spare = limit - groups.reduce((sum, group) => sum + Math.min(per, group.items.length), 0);
  let extra = Math.max(0, spare);
  return groups.flatMap((group) => {
    const more = Math.min(extra, Math.max(0, group.items.length - per));
    extra -= more;
    return group.items.slice(0, per + more);
  });
}

export function searchChoices(choices, query) {
  const wanted = String(query || "").trim().toLocaleLowerCase();
  if (!wanted) return choices;
  return choices.filter((choice) => `${choice.name} ${choice.model}`.toLocaleLowerCase().includes(wanted));
}

export function methodLabel(copy, provider, method) {
  return copy.methodOverrides[`${provider}.${method}`] || copy.methods[method] || method;
}

export function methodNote(copy, provider, method) {
  let note = copy.methodNotes[method] || "";
  if (method === "environment") {
    if (!provider.environment) note = copy.methodNotes.customEnvironment;
    else note = fill(provider.environment_set ? note : copy.methodNotes.environmentMissing, { variable: provider.environment });
  }
  const extra = [];
  if (provider.id === "huggingface" && (method === "oauth" || method === "device")) extra.push(copy.hfClient);
  if ((provider.id === "huggingface" || provider.id === "custom") && method === "oauth") extra.push(copy.redirect);
  return [note, ...extra].filter(Boolean).join(" ");
}

export function fieldLabel(copy, provider, field) {
  return copy.fieldOverrides[`${provider}.${field}`] || copy.fields[field] || field;
}

// The provider and model choice on each model page. The chosen model itself stays in the shared setup form.
const TYPE_ICONS = { image_recognition: "vision", image_generation: "image-generation", audio: "audio", embedding: "memory", guard: "check" };

export function createConversationSetup({
  document, get, backend, copy, locale, onChoose, onRecognition, onRefresh, onChange, onRender = () => {}, onHelp, onNavigate,
  appOptions = false, approveProvider,
}) {
  const kit = controlKit(document);
  const { element, button, row, note, select, input, control } = kit;
  const models = modelList(kit);
  let view = null;
  let context = { type: "conversation", model: null, models: [], recognition: "", chosen: false };
  let shownKey = "";
  let followed = null;
  let provider = "";
  let query = "";
  let manual = "";
  let tools = null;
  let listed = [];
  let listedFor = "";
  let loading = false;
  let busy = false;
  let error = "";
  let token = 0;
  let list = null;
  let sourceRow = null;
  let vision = null;

  const words = () => conversationCopy(locale());
  const act = (action, values = {}) => backend.invoke("provider_action", { request: { action, ...values } });
  const type = () => context.type || "conversation";
  const conversation = () => type() === "conversation";
  // Pages whose search opens inside the chosen provider with the words already typed.
  const scoped = () => !conversation() && SEARCHED_TYPES.includes(type());
  const listing = () => (["conversation", "image_recognition"].includes(type()) ? {} : { type: type() });
  const currentId = () => (context.chosen && context.model?.spec.id) || "";
  const offered = () => servingProviders(view, type());
  const chosenProvider = () => offered().find((item) => item.id === provider) || null;
  const source = () => chosenProvider()?.kind || "";
  const preset = () => view?.providers.find((item) => item.id === provider) || null;
  const chosenTool = () => (tools || []).find((item) => item.id === provider && item.found) || null;
  const saved = () => (view?.models || []).find((item) => item.id === currentId()) || null;
  const help = (id, section) => kit.help(id, copy().helpOpen, () => onHelp(section));

  function redraw() {
    render();
    onChange();
  }

  async function guarded(task) {
    busy = true;
    error = "";
    render();
    try {
      await task();
    } catch (err) {
      error = String(err.message || err);
    } finally {
      busy = false;
      redraw();
    }
  }

  async function loadModels(force = false) {
    const kind = source();
    const key = kind === "api" && preset()?.connected ? `api:${provider}:${listing().type || ""}` : kind === "cli" && chosenTool()?.logged_in ? `cli:${provider}` : "";
    if (!key) {
      token += 1;
      listed = [];
      listedFor = "";
      loading = false;
      return;
    }
    if (key === listedFor && !force) return;
    const mine = ++token;
    listedFor = key;
    listed = [];
    loading = true;
    render();
    try {
      const found = kind === "api" ? await act("models", { provider, ...listing() }) : await act("cli_models", { tool: provider });
      if (mine === token) listed = found;
    } catch (err) {
      if (mine === token) error = String(err.message || err);
    } finally {
      if (mine === token) {
        loading = false;
        render();
      }
    }
  }

  async function detectTools() {
    try {
      tools = await act("clis");
    } catch (err) {
      tools = [];
      error = String(err.message || err);
    }
  }

  async function enter() {
    if (source() === "cli") {
      render();
      await detectTools();
    }
    await loadModels();
  }

  async function chooseProvider(next) {
    provider = next;
    query = "";
    error = "";
    redraw();
    await enter();
    redraw();
  }

  async function pick(choice) {
    await guarded(async () => {
      if (isExternalModel(choice.id)) {
        if (approveProvider && !await approveProvider(choice.id, type())) return;
        view = await act("choose", { id: choice.id, name: choice.name, vision: Boolean(choice.vision), context: choice.context || null, ...listing() });
      }
      followed = `${type()}:${choice.id}`;
      await onChoose(choice.id);
    });
  }

  // The vision switch waits for Save like the other model settings.
  function setVision(next) {
    const item = saved();
    vision = next === Boolean(item.vision) ? null : { id: item.id, vision: next };
  }

  async function save() {
    const item = saved();
    if (!vision || !item || vision.id !== item.id) return;
    view = await act("choose", { id: item.id, name: item.name, vision: vision.vision, context: item.context || null });
    vision = null;
    await onRefresh();
  }

  function renderChoices(target) {
    const c = words();
    const local = source() === LOCAL_PROVIDER;
    const network = source() === NETWORK_PROVIDER;
    const grouped = local || network;
    const hosted = type() === "image_recognition" ? listed.filter((choice) => choice.vision) : listed;
    const all = network ? networkChoices(context.models, type())
      : !local ? hosted : appOptions ? offeredChoices(context.models, locale(), copy(), type()) : availableChoices(context.models, "local", type());
    const found = searchChoices(all, query);
    // Keep the model in use visible even when the list is long.
    const shown = grouped ? shareShown(machineGroups(found, (choice) => choice.id, context.models, copy())) : found.slice(0, SHOWN_MODELS);
    const current = found.find((choice) => choice.id === currentId());
    if (current && !shown.includes(current)) shown.unshift(current);
    const choiceLine = (choice, index) => models.choice({
      id: `conversation-pick-${index}`,
      icon: choice.vision ? "vision" : TYPE_ICONS[type()] || "chats",
      title: choice.name,
      detail: [
        choice.model !== choice.name ? choice.model : "",
        priceText(choice.price, locale()),
        choice.context ? fill(c.tokens, { count: choice.context }) : "",
        choice.vision ? c.images : "",
      ].filter(Boolean).join(" · "),
      inUse: choice.id === currentId(), chosen: c.chosen, label: fill(c.choose, { model: choice.name }), onPick: () => pick(choice), busy,
    });
    const rows = grouped
      ? machineGroups(shown, (choice) => choice.id, context.models, copy()).map((group) => models.group(group.label, group.items.map((choice) => choiceLine(choice, shown.indexOf(choice)))))
      : shown.map(choiceLine);
    if (!query.trim()) rows.unshift(noneLine());
    if (loading) rows.push(note(c.loading));
    else if (!all.length) {
      if (network) rows.push(row("hardware", c.noNetwork, c.noNetworkNote, [button("conversation-open-network", "settings", c.openNetwork, () => onNavigate("providers", NETWORK_PROVIDER), true)]));
      else if (local && conversation()) rows.push(row("downloads", c.noLocal, "", appOptions ? [] : [button("conversation-find-model", "search", c.openSearch, () => onNavigate("search", provider))]));
      else if (local) rows.push(row("downloads", c.noTypeLocal, "", [button("conversation-find-model", "search", c.openSearch, openSearch)]));
      else if (!error) rows.push(note(conversation() ? c.noModels : c.noTypeModels));
    } else if (!found.length) rows.push(note(scoped() ? c.noMatchHere : c.noMatch));
    if (found.length > shown.length) rows.push(note(fill(c.more, { shown: shown.length, count: found.length })));
    target.replaceChildren(...rows);
  }

  // The choice that leaves this model type without a model.
  function noneLine() {
    const c = words();
    return models.choice({
      id: "conversation-none", icon: "cancel", title: c.none, detail: c.noneNote, inUse: Boolean(context.cleared), chosen: c.chosen,
      label: c.chooseNone, onPick: clear, busy, extra: [help("conversation-none-help", "no-model")],
    });
  }

  function clear() {
    return guarded(async () => {
      followed = `${type()}:`;
      await onChoose("");
    });
  }

  function openSearch() {
    if (scoped()) return onNavigate("search", provider, query.trim());
    return onNavigate("search", provider);
  }

  function searchButton() {
    return button("conversation-search-provider", "search", copy().searchThisProvider, openSearch);
  }

  function modelSearchRows(extra = []) {
    const c = words();
    const found = models.search({
      label: conversation() ? c.search : c.searchType,
      query,
      onQuery: (value) => {
        query = value;
        renderChoices(list);
      },
      submit: scoped() ? openSearch : null,
      tools: [...extra, searchButton()],
    });
    list = found.list;
    renderChoices(list);
    return [found.bar, list];
  }

  function signInRow(item) {
    const c = words();
    return row("persona", fill(c.signInFirst, { provider: providerName(item, locale()) }), c.signInFirstNote, [
      button("conversation-open-provider", "settings", c.openProvider, () => onNavigate("providers", item.id), true),
    ]);
  }

  function hostedRows(item) {
    const c = words();
    const cli = item.kind === "cli";
    const refresh = button("conversation-refresh", "retry", c.refresh, async () => {
      error = "";
      if (cli) {
        await detectTools();
        render();
      }
      await loadModels(true);
    });
    if (cli && !tools) return [note(c.loading), noneLine()];
    const ready = cli ? chosenTool()?.logged_in : preset()?.connected;
    if (!ready) return [signInRow(item), noneLine()];
    const rows = modelSearchRows([refresh]);
    if (!cli && !loading && (item.id === "custom" || !listed.length)) {
      const use = () => {
        const id = manual.trim();
        if (!id) return undefined;
        manual = "";
        return pick({ id: `api:${item.id}:${id}`, name: id, vision: type() === "image_recognition", context: null });
      };
      rows.push(row("text", c.manual, c.manualNote, [control(
        input("conversation-manual", c.manual, manual, (value) => { manual = value; }, { submit: use }),
        button("conversation-use-manual", "check", c.manualUse, use),
      )]));
    }
    return rows;
  }

  function ready() {
    const id = currentId();
    if (!id || !chosenProvider() || providerOf(id) !== provider) return false;
    if (source() === "api") return Boolean(preset()?.connected);
    return true;
  }

  // Whether the shared model dropdown is the chooser on this page.
  function dropdown() {
    return !SEARCHED_TYPES.includes(type()) && source() === "local";
  }

  function renderDetails() {
    const c = words();
    const children = [];
    const item = conversation() && ready() ? saved() : null;
    get("conversation-details-step").hidden = !conversation() || !ready();
    if (item) {
      const sees = kit.check("conversation-vision", c.seesImages, vision?.id === item.id ? vision.vision : Boolean(item.vision), setVision);
      sees.disabled = busy;
      children.push(row("vision", c.seesImages, c.seesImagesNote, [help("conversation-vision-help", "conversation-images"), sees], "setting check"));
      if (!item.sampling.length) children.push(note(c.samplingNone));
    }
    get("conversation-details").replaceChildren(...children);

    const serving = new Set(servingProviders(view, "image_recognition").map((entry) => entry.id));
    const options = (appOptions ? optionChoices(context.models, "image_recognition", locale()) : modelsForType(context.models, "image_recognition").filter((model) => model.installed))
      .filter((model) => serving.has(providerOf(model.spec.id)));
    const title = copy().setupRecognition;
    const chosen = options.find((model) => model.spec.id === context.recognition) || options.find((model) => model.installed) || options[0];
    const controls = [];
    if (options.length) {
      const picker = select("conversation-recognition", title, [], "", (value) => guarded(() => onRecognition(pickedModel(value))));
      picker.classList.add("model-picker");
      const label = (model) => (appOptions ? optionLabel(model, "image_recognition", locale(), copy()) : model.spec.name);
      fillModelMenu(picker, (tag) => document.createElement(tag), modelMenu(options, copy(), label), context.recognitionCleared ? "" : chosen.spec.id, { none: c.none });
      controls.push(picker);
    }
    const waiting = appOptions && chosen && !chosen.installed && !context.recognitionCleared;
    if (waiting) controls.push(button("conversation-recognition-open", "downloads", copy().openRecognition, () => onNavigate("image_recognition")));
    const hint = waiting ? copy().recognitionNotInstalled : options.length ? c.recognitionNote : c.noRecognition;
    get("setup-recognition").replaceChildren(row("vision", title, hint, [...controls, help("conversation-recognition-help", "conversation-images")]));
  }

  // The provider dropdown stays in place across redraws, so an open list and keyboard focus survive.
  function renderSource(c) {
    if (!sourceRow) {
      const hint = element("span", { id: "conversation-source-note", className: "note" });
      const picker = createProviderPicker(kit, "conversation-source", "", (value) => chooseProvider(value));
      picker.setAttribute("aria-describedby", hint.id);
      const manage = button("conversation-manage-providers", "link", "", () => onNavigate("providers", provider));
      const line = element("div", { className: "setting conversation-source" }, [control(picker, manage)]);
      const missing = element("div", { id: "conversation-no-provider" });
      get("setup-source").replaceChildren(line, hint, missing);
      sourceRow = { line, hint, picker, manage, missing, shown: null };
    }
    const { line, hint, picker, manage, missing } = sourceRow;
    const items = offered();
    const none = Boolean(view) && !items.length;
    line.hidden = none;
    hint.hidden = none;
    missing.hidden = !none;
    missing.replaceChildren(...(none ? [row("link", c.noProviderTitle, registeredProviders(view).length ? c.noProviders : c.noProvidersYet, [
      button("conversation-add-provider", "plus", copy().openProviders, () => onNavigate("providers", ""), true),
    ])] : []));
    const shown = JSON.stringify([locale(), Boolean(provider), items.map((item) => [item.id, item.name, item.label])]);
    if (sourceRow.shown !== shown) {
      sourceRow.shown = shown;
      picker.setAttribute("aria-label", copy().modelSourceChoice);
      manage.title = c.manageProviders;
      manage.setAttribute("aria-label", c.manageProviders);
      fillProviderPicker(picker, (tag) => element(tag), items, provider, locale(), provider ? null : { label: c.chooseSource, disabled: true });
    }
    hint.textContent = !items.length ? c.noProviders : c.sourceNotes[source()] || localizeError(error, locale()) || c.chooseSourceNote;
    if (picker.value !== provider) picker.value = provider;
  }

  function render() {
    const c = words();
    const focused = document.activeElement?.id;
    get("conversation-source-heading").textContent = c.steps[0];
    get("conversation-model-heading").textContent = c.steps[1];
    get("conversation-details-heading").textContent = c.steps[2];
    if (provider && !chosenProvider()) provider = conversation() ? "" : offered()[0]?.id || "";
    renderSource(c);
    const item = chosenProvider();
    get("conversation-model-step").hidden = !item;
    let rows = [];
    if (item?.kind === LOCAL_PROVIDER && SEARCHED_TYPES.includes(type())) rows = modelSearchRows();
    else if (item?.kind === NETWORK_PROVIDER) rows = modelSearchRows([button("conversation-refresh", "retry", c.refresh, () => guarded(async () => {
      await backend.invoke("network_action", { request: { action: "refresh" } });
      await onRefresh();
    }))]);
    else if (item && item.kind !== LOCAL_PROVIDER) rows = hostedRows(item);
    if (error) rows.unshift(note(localizeError(error, locale()), "conversation-error"));
    get("conversation-models").replaceChildren(...rows);
    renderDetails();
    onRender();
    if (focused?.startsWith("conversation-") && focused !== sourceRow.picker.id) document.getElementById?.(focused)?.focus();
  }

  function follow() {
    const id = currentId();
    followed = `${type()}:${id}`;
    query = "";
    error = "";
    const owner = id ? providerOf(id) : "";
    const items = offered();
    if (items.some((item) => item.id === owner)) provider = owner;
    else provider = conversation() && !context.cleared ? "" : items[0]?.id || "";
  }

  async function update(next) {
    const first = !view;
    view = next;
    listedFor = "";
    if (!provider && (first || !conversation())) follow();
    render();
    await enter();
    redraw();
  }

  async function refresh(quiet = false) {
    try {
      const next = await act("status");
      if (quiet && JSON.stringify(next) === JSON.stringify(view)) return;
      await update(next);
    } catch (err) {
      error = String(err.message || err);
      redraw();
    }
  }

  function show(next) {
    context = next;
    const id = currentId();
    const offeredKey = appOptions ? [context.models.length, conversationPicks().picks.map((pick) => pick.model_id)] : 0;
    const key = JSON.stringify([type(), locale(), id, Boolean(next.cleared), offeredKey, modelReadsImages(next.model), next.recognition, Boolean(next.recognitionCleared), next.models.filter((model) => model.installed).map((model) => `${model.spec.id}:${model.spec.name}:${modelReadsImages(model)}`)]);
    if (key === shownKey) return;
    shownKey = key;
    if (`${type()}:${id}` !== followed) {
      follow();
      if (view) enter();
    }
    render();
  }

  return {
    show,
    refresh,
    update,
    ready,
    dropdown,
    save,
    provider: () => provider,
    query: () => query.trim(),
    missing: () => Boolean(view) && !offered().length,
    view: () => view,
    sampling: () => saved()?.sampling || null,
  };
}
