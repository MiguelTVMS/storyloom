import { fillProviderPicker } from "./provider-picker.js";
import { conversationCopy } from "./conversation-copy.js";
import { fieldLabel, methodLabel, methodNote } from "./conversation-setup.js";
import { localizeError } from "./core-errors.js";
import { fill } from "./i18n.js";
import { setIconButton } from "./icons.js";
import { modelTypeLabel } from "./model-view.js";
import { controlKit, LOCAL_PROVIDER, NETWORK_PROVIDER, providerIcon, providerName, registeredProviders } from "./provider-controls.js";

// The Providers screen. Each provider signs in once here, and every model page reuses that sign-in.
export function createProviders({
  document, get, backend, copy, locale, confirm, onChange = () => {}, onRunners = () => {}, onNetwork = () => {}, onHelp, onSearch,
  later = (task, delay) => setTimeout(task, delay),
}) {
  const kit = controlKit(document);
  const { element, button, row, note, select, input, check } = kit;
  let view = null;
  let current = "";
  let watchingRunners = false;
  let adding = "";
  let method = "";
  let draft = {};
  let address = "";
  let tools = null;
  let waitingTool = "";
  let busy = false;
  let error = "";
  let notice = "";
  let polling = false;
  let toolWatch = 0;
  let drawn = "";

  const words = () => conversationCopy(locale());
  const act = (action, values = {}) => backend.invoke("provider_action", { request: { action, ...values } });
  const list = () => registeredProviders(view);
  const chosen = () => list().find((item) => item.id === current) || null;
  const preset = () => view?.providers.find((item) => item.id === current) || null;
  const tool = () => (tools || []).find((item) => item.id === current) || null;
  const help = (id, topic, section) => kit.help(id, copy().helpOpen, () => onHelp(topic, section));

  async function guarded(task) {
    busy = true;
    error = "";
    notice = "";
    render();
    try {
      await task();
    } catch (err) {
      error = String(err.message || err);
    } finally {
      busy = false;
      render();
      onChange(view);
    }
  }

  function resetForm() {
    const item = preset();
    method = item?.method && item.methods.some((entry) => entry.id === item.method) ? item.method : item?.methods[0].id || "";
    draft = { ...(item?.fields || {}) };
    address = item?.base_url || "";
  }

  async function detectTools() {
    try {
      tools = await act("clis");
    } catch (err) {
      tools = [];
      error = String(err.message || err);
    }
  }

  function watchLogin() {
    if (polling || !view?.login?.waiting) return;
    polling = true;
    later(async () => {
      polling = false;
      try {
        const waiting = view.login?.provider;
        view = await act("status");
        if (view.login?.waiting) {
          watchLogin();
          return;
        }
        if (waiting === current) resetForm();
        render();
        onChange(view);
      } catch (err) {
        error = String(err.message || err);
        render();
      }
    }, 1000);
  }

  function watchTool(id, left = 60, mine = ++toolWatch) {
    later(async () => {
      if (mine !== toolWatch) return;
      await detectTools();
      if (mine !== toolWatch) return;
      const done = tools.find((item) => item.id === id)?.logged_in;
      if (!done && left > 1) {
        watchTool(id, left - 1, mine);
        return;
      }
      waitingTool = "";
      render();
      onChange(view);
    }, 3000);
  }

  async function connect() {
    if (busy) return;
    const item = preset();
    const spec = item.methods.find((entry) => entry.id === method);
    const fields = Object.fromEntries(spec.fields.map((field) => [field.id, String(draft[field.id] || "").trim()]));
    // Secrets leave the page whether or not the sign-in works.
    for (const field of spec.fields) if (field.secret) draft[field.id] = "";
    await guarded(async () => {
      view = await act("connect", { provider: item.id, method, base_url: item.id === "custom" ? address.trim() : "", fields });
    });
    watchLogin();
  }

  async function disconnect() {
    const item = preset();
    const c = words();
    if (!await confirm(fill(c.signOutQuestion, { provider: item.name }), "signOut")) return;
    await guarded(async () => {
      view = await act("disconnect", { provider: item.id });
      if (view.revoked === false) notice = c.unrevoked;
      resetForm();
    });
  }

  async function remove() {
    const item = chosen();
    const question = item.kind === NETWORK_PROVIDER ? copy().removeNetworkQuestion : copy().removeProviderQuestion;
    if (!await confirm(fill(question, { provider: providerName(item, locale()) }), "remove")) return;
    await guarded(async () => {
      view = await act("remove", { provider: item.id });
      if (view.revoked === false) notice = words().unrevoked;
      current = "";
    });
  }

  async function add() {
    if (!adding || busy) return;
    const id = adding;
    await guarded(async () => {
      view = await act("register", { provider: id });
      adding = "";
      current = id;
      resetForm();
      if (chosen().kind === "cli") await detectTools();
    });
    watchRunners();
  }

  function watchRunners() {
    if (watchingRunners || !view?.local_runners?.installing) return;
    watchingRunners = true;
    later(async () => {
      watchingRunners = false;
      try {
        view = await act("status");
      } catch (err) {
        error = String(err.message || err);
        render();
        return;
      }
      render();
      if (view.local_runners?.installing) watchRunners();
      else onRunners();
    }, 2000);
  }

  // One provider stays selected, so its settings are always in view.
  function settle() {
    if (chosen()) return;
    current = list()[0]?.id || "";
    resetForm();
  }

  const configure = (changes) => guarded(async () => {
    view = await act("configure", { provider: current, ...changes });
  });

  async function pick(id) {
    if (!list().some((item) => item.id === id)) return false;
    current = id;
    error = "";
    notice = "";
    resetForm();
    render();
    if (chosen().kind === "cli") {
      await detectTools();
      render();
    }
    return true;
  }

  function state(item) {
    const text = copy();
    if (!item.enabled) return text.providerOff;
    if (item.kind === "local") return text.providerReady;
    if (item.kind === NETWORK_PROVIDER) return text.providerNetwork;
    if (item.kind === "cli") {
      const found = (tools || []).find((entry) => entry.id === item.id);
      if (!found) return text.providerCli;
      return found.logged_in ? words().toolSignedIn : words().toolSignedOut;
    }
    return item.connected ? text.providerConnected : text.providerSignedOut;
  }

  function renderAdding() {
    const plus = get("provider-add-button");
    setIconButton(plus, "plus", copy().addProvider);
    plus.disabled = busy || !adding;
    const hint = get("provider-add-note");
    hint.textContent = adding === LOCAL_PROVIDER ? copy().addLocalNote : adding === NETWORK_PROVIDER ? copy().addNetworkNote : "";
    hint.hidden = !hint.textContent;
  }

  function renderList() {
    get("provider-list").replaceChildren(...list().map((item) => {
      const active = item.id === current;
      const node = element("button", {
        id: `provider-item-${item.id}`,
        type: "button",
        className: `provider-item${active ? " active" : ""}${item.enabled ? "" : " off"}`,
      }, [element("strong", { textContent: providerName(item, locale()) }), element("span", { className: "note", textContent: state(item) })]);
      node.dataset.provider = item.id;
      node.setAttribute("aria-pressed", String(active));
      node.addEventListener("click", () => pick(item.id));
      const holder = element("div", {}, [node]);
      holder.setAttribute("role", "listitem");
      return holder;
    }));
    get("provider-empty").hidden = !view || list().length > 0;
    const available = view?.available || [];
    if (!available.some((item) => item.id === adding)) adding = "";
    const picker = get("provider-add");
    fillProviderPicker(picker, (tag) => element(tag), available, adding, locale(), { label: words().chooseSource, disabled: true });
    picker.disabled = !available.length;
    renderAdding();
    const status = get("provider-status");
    status.textContent = error ? localizeError(error, locale()) : notice;
    status.hidden = !status.textContent;
    status.classList.toggle("error", Boolean(error));
  }

  function renderSettings(item) {
    const text = copy();
    get("provider-name").textContent = providerName(item, locale());
    const search = get("provider-search");
    setIconButton(search, "search", text.searchThisProvider);
    search.disabled = !item.enabled || !item.types.length;
    const drop = get("provider-remove");
    setIconButton(drop, "delete", text.removeProvider);
    drop.hidden = item.id === LOCAL_PROVIDER;
    drop.disabled = busy;

    const enabled = check("provider-enabled", text.providerEnabled, item.enabled, (on) => configure({ enabled: on }));
    enabled.disabled = busy;
    const label = input("provider-label", text.providerLabel, item.label || "", () => {}, { placeholder: providerName({ ...item, label: "", name: original(item) }, locale()) });
    label.addEventListener("change", () => configure({ label: label.value }));
    const types = element("div", { id: "provider-types", className: "provider-types" }, item.supported.map((type) => {
      const on = item.types.includes(type);
      const chip = kit.chip(`provider-type-${type}`, modelTypeLabel(type, text), on, () => configure({
        off_types: item.supported.filter((other) => (other === type ? on : !item.types.includes(other))),
      }));
      chip.disabled = busy;
      return chip;
    }));
    types.setAttribute("role", "group");
    types.setAttribute("aria-label", text.providerTypes);
    const rows = [
      row(providerIcon(item.kind), text.providerEnabled, text.providerEnabledNote, [help("provider-enabled-help", "models", "provider-settings"), enabled], "setting check"),
      row("rename", text.providerLabel, text.providerLabelNote, [label]),
      row("models", text.providerTypes, text.providerTypesNote, [types, help("provider-types-help", "models", "provider-settings")], "setting sampling"),
    ];
    if (item.id === "venice") {
      const prompt = check("provider-venice-prompt", text.venicePrompt, Boolean(item.venice_prompt), (on) => configure({ venice_prompt: on }));
      prompt.disabled = busy;
      rows.push(row("text", text.venicePrompt, text.venicePromptNote, [prompt], "setting check"));
    }
    get("provider-settings").replaceChildren(...rows);
  }

  function original(item) {
    if (item.kind === "api") return view.providers.find((entry) => entry.id === item.id)?.name || item.id;
    return (tools || []).find((entry) => entry.id === item.id)?.name || item.name;
  }

  function authRows() {
    const c = words();
    const item = preset();
    const login = view.login?.provider === item.id ? view.login : null;
    const rows = [row("link", c.provider, item.base_url || "", [
      help("conversation-provider-help", "model-setups", "api-providers"),
    ])];
    if (login?.waiting) {
      rows.push(row("open", c.waiting, login.code ? fill(c.code, { code: login.code }) : "", [
        button("conversation-cancel-login", "cancel", c.cancel, () => guarded(async () => { view = await act("cancel_login"); })),
      ]));
      return rows;
    }
    if (item.connected) {
      const out = button("conversation-sign-out", "cancel", c.signOut, disconnect);
      out.disabled = busy;
      rows.push(row("check", fill(c.signedIn, { method: methodLabel(c, item.id, item.method) }), item.account, [out]));
      return rows;
    }
    const spec = item.methods.find((entry) => entry.id === method) || item.methods[0];
    if (item.id === "custom") {
      rows.push(row("link", c.address, c.addressNote, [input("conversation-address", c.address, address, (value) => { address = value; }, { placeholder: "https://example.com/v1", submit: connect, type: "url" })]));
    }
    const signIn = button("conversation-sign-in", "accept", c.signIn, connect, true);
    signIn.disabled = busy;
    rows.push(row("persona", c.method, methodNote(c, item, spec.id), [
      select("conversation-method", c.method, item.methods.map((entry) => [entry.id, methodLabel(c, item.id, entry.id)]), spec.id, (value) => {
        method = value;
        error = "";
        render();
      }),
      help("conversation-method-help", "model-setups", "sign-in-methods"),
    ]));
    for (const field of spec.fields) {
      const label = fieldLabel(c, item.id, field.id);
      rows.push(row(field.secret ? "tools" : "text", label, "", [
        input(`conversation-field-${field.id}`, label, draft[field.id] || "", (value) => { draft[field.id] = value; }, { secret: field.secret, submit: connect }),
      ]));
    }
    rows.push(element("div", { className: "conversation-sign-in" }, [note(c.stored), signIn]));
    if (login?.error) rows.push(note(localizeError(login.error, locale()), "conversation-login-error"));
    return rows;
  }

  function toolRows() {
    const c = words();
    if (!tools) return [note(c.loading)];
    const refresh = button("provider-tool-refresh", "retry", c.refresh, async () => {
      error = "";
      await detectTools();
      render();
    });
    const item = tool();
    const guide = help("conversation-tool-help", "model-setups", "cli-tools");
    if (!item?.found) return [row("tools", copy().providerToolMissing, "", [refresh, guide])];
    const shown = `${item.logged_in ? c.toolSignedIn : c.toolSignedOut} · ${item.acp ? c.acp : c.direct}`;
    const rows = [row("tools", c.tool, shown, [refresh, guide])];
    if (item.logged_in) return rows;
    const label = fill(c.toolLogin, { tool: item.name });
    const title = waitingTool === item.id ? fill(c.toolWaiting, { tool: item.name }) : label;
    rows.push(row("persona", title, item.login_command, [
      button("conversation-tool-login", "accept", label, () => guarded(async () => {
        await act("cli_login", { tool: item.id });
        waitingTool = item.id;
        watchTool(item.id);
      }), true),
    ]));
    return rows;
  }

  function renderRunners() {
    const runners = view?.local_runners || {};
    const errors = runners.errors || [];
    const line = get("local-runners");
    line.textContent = runners.installing ? copy().localRunnersInstalling : errors.length ? fill(copy().localRunnersFailed, { problem: errors.join("; ") }) : "";
    line.hidden = !line.textContent;
  }

  function render() {
    settle();
    const focused = document.activeElement?.id;
    const item = chosen();
    renderList();
    get("provider-detail").hidden = !item;
    get("local-provider").hidden = item?.kind !== "local";
    const network = get("network-provider");
    const shown = item?.kind === NETWORK_PROVIDER;
    if (shown && network.hidden) onNetwork();
    network.hidden = !shown;
    if (item) {
      renderSettings(item);
      const auth = item.kind === "api" && preset() ? authRows() : item.kind === "cli" ? toolRows() : [];
      get("provider-auth").replaceChildren(...auth);
      get("provider-auth-group").hidden = !auth.length;
      renderRunners();
    }
    drawn = locale();
    if (focused && (focused.startsWith("provider-") || focused.startsWith("conversation-"))) document.getElementById?.(focused)?.focus();
  }

  async function refresh(quiet = false) {
    try {
      const next = await act("status");
      if (quiet && JSON.stringify(next) === JSON.stringify(view)) return;
      view = next;
      resetForm();
      watchLogin();
      watchRunners();
      if (list().some((item) => item.kind === "cli")) await detectTools();
    } catch (err) {
      error = String(err.message || err);
    }
    render();
    onChange(view);
  }

  get("provider-add").addEventListener("change", () => {
    adding = get("provider-add").value;
    renderAdding();
  });
  get("provider-add-button").addEventListener("click", add);
  get("provider-remove").addEventListener("click", remove);
  get("provider-search").addEventListener("click", () => {
    const item = chosen();
    return onSearch(item.id, item.types);
  });

  return {
    refresh,
    pick,
    current: () => current,
    view: () => view,
    translate() {
      if (drawn !== locale()) render();
    },
  };
}
