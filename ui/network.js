import { fill } from "./i18n.js";
import { localizeError } from "./core-errors.js";
import { controlKit } from "./form-controls.js";

const PREVIEW_MACHINE = { id: "studio", name: "Studio", address: "192.168.1.20:47651" };
const PREVIEW_MODELS = [
  { id: "mock-chat", name: "Mock Chat", format: "gguf" },
  { id: "mock-image", name: "Mock Image", format: "image" },
  { id: "mock-audio", name: "Mock Audio", format: "audio" },
];

const PREVIEW_KINDS = ["text", "image", "speech", "audio", "embedding", "vision"];

function previewRoutes(view) {
  const ids = view.allowed.filter((machine) => view.enabled && machine.online).map((machine) => machine.id);
  view.routes = PREVIEW_KINDS.map((kind) => {
    const before = (view.routes || []).find((route) => route.kind === kind);
    const saved = kind === "speech" ? view.speech_machine : before?.machine || "";
    const machine = view.allowed.some((item) => item.id === saved) ? saved : "";
    return { kind, machine, available: !machine || ids.includes(machine), choices: [...ids] };
  });
}

function previewState(state) {
  state.network ||= {
    enabled: false,
    id: "this-machine",
    name: "This computer",
    address: "",
    discovered: [],
    allowed: [],
    pending: [],
    jobs: [],
    last_job: null,
    speech_machine: "",
    discovery_problems: [],
    routes: [],
    fallback: null,
  };
  return state.network;
}

function previewDiscover(view) {
  const known = [...view.allowed, ...view.pending].some((machine) => machine.id === PREVIEW_MACHINE.id);
  view.discovered = view.enabled && !known ? [{ ...PREVIEW_MACHINE, online: true, models: 0 }] : [];
}

export function previewNetwork(state, request) {
  const view = previewState(state);
  const needsSharing = ["allow", "allow_address", "confirm", "reject", "refresh", "stop"];
  if (needsSharing.includes(request.action) && !view.enabled) throw new Error("turn on model sharing first");
  const pending = view.pending.find((item) => item.id === request.id);
  switch (request.action) {
    case "read":
    case "refresh":
      break;
    case "enable":
      view.enabled = Boolean(request.enabled);
      view.address = view.enabled ? "192.168.1.10:47651" : "";
      if (!view.enabled) {
        view.pending = [];
        view.jobs = [];
      }
      view.allowed.forEach((machine) => { machine.online = view.enabled; });
      break;
    case "rename":
      if (!String(request.name || "").trim()) throw new Error("the machine name is empty");
      view.name = request.name.trim();
      break;
    case "allow":
    case "allow_address": {
      const found = request.action === "allow" ? request.id === PREVIEW_MACHINE.id : String(request.address || "").startsWith("192.168.");
      if (!found) throw new Error("that machine was not found on the local network");
      view.pending = [{ id: PREVIEW_MACHINE.id, name: PREVIEW_MACHINE.name, code: "482913", confirmed: false }];
      break;
    }
    case "confirm":
      if (!pending) throw new Error("that request is no longer waiting");
      view.pending = [];
      view.allowed = [{ ...PREVIEW_MACHINE, online: true, models: PREVIEW_MODELS.length }];
      view.jobs = [{ id: 1, machine: PREVIEW_MACHINE.name, model: "Mock Chat", kind: "text", incoming: false, state: "queued", position: 1 }];
      break;
    case "reject":
      if (!pending) throw new Error("that request is no longer waiting");
      view.pending = [];
      break;
    case "revoke":
      if (!view.allowed.some((machine) => machine.id === request.id)) throw new Error("that machine is not allowed");
      view.allowed = [];
      view.jobs = [];
      view.speech_machine = "";
      break;
    case "speech":
      view.speech_machine = request.id || "";
      break;
    case "route": {
      if (!PREVIEW_KINDS.includes(request.kind)) throw new Error("kind must be text, image, speech, audio, embedding, or vision");
      if (request.id && !view.allowed.some((machine) => machine.id === request.id)) throw new Error("that machine is not allowed");
      if (request.kind === "speech") view.speech_machine = request.id || "";
      view.routes = [...(view.routes || []).filter((route) => route.kind !== request.kind), { kind: request.kind, machine: request.id || "" }];
      break;
    }
    case "stop": {
      const job = view.jobs.find((item) => item.id === request.job);
      if (!job) throw new Error("that job is no longer running");
      view.jobs = [];
      view.last_job = { ...job, state: "done", position: 0 };
      break;
    }
    default:
      throw new Error(`unknown network action: ${request.action}`);
  }
  previewDiscover(view);
  previewRoutes(view);
  return JSON.parse(JSON.stringify(view));
}

export function previewRemoteModels(state) {
  const view = state.network;
  if (!view?.enabled) return [];
  return view.allowed.flatMap((machine) => PREVIEW_MODELS.map((model) => ({
    spec: { id: `remote:${machine.id}:${model.id}`, name: `${model.name} (${machine.name})`, format: model.format, filename: machine.name },
    installed: true,
  })));
}

export function jobText(job, copy) {
  const kind = copy.networkKinds[job.kind] || job.kind;
  const where = fill(job.incoming ? copy.networkJobFor : copy.networkJobOn, { machine: job.machine, model: job.model, kind });
  if (job.state === "queued") return `${where} · ${fill(copy.networkQueued, { position: job.position || 1 })}`;
  if (job.state === "done") return where;
  if (job.state === "stopped") return `${where} · ${copy.networkStopped}`;
  if (job.state === "failed") return `${where} · ${copy.networkFailed}`;
  return `${where} · ${copy.networkRunning}`;
}

export function problemText(problem, copy) {
  const text = problem.local_network_access ? copy.networkAccessNeeded : copy.networkProblems[problem.stage] || copy.networkProblems.start;
  return fill(text, { detail: localizeError(problem.detail, copy) });
}

export function fallbackText(fallback, copy) {
  const template = fallback.busy ? copy.networkFallbackBusy : copy.networkFallbackOffline;
  return fill(template, { machine: fallback.machine, kind: (copy.networkKinds[fallback.kind] || fallback.kind).toLocaleLowerCase() });
}

function modelKey(view) {
  return view.enabled ? view.allowed.map((machine) => `${machine.id}:${machine.name}:${machine.models}`).join("|") : "";
}

export function createNetworkPanel({ document, container, notifications, toggle, backend, copy, confirm, onError, onModelsChange, onHelp, onNotice = onError, onView = () => {} }) {
  let noticed = 0;
  let state = null;
  let shown = "";
  let busy = false;
  let nameDraft = null;
  let addressDraft = "";

  const { element, button, row, input } = controlKit(document);

  function inputRow(id, icon, title, note, value, placeholder, onInput, action) {
    const box = input(id, title, value, onInput, { placeholder, submit: () => action.click() });
    return row(icon, title, note, [element("span", { className: "setting-control network-control" }, [box, action])]);
  }

  function section(id, title, rows, empty) {
    const children = rows.length ? [element("div", { className: "rows" }, rows)] : [element("p", { className: "note", textContent: empty })];
    return element("div", { id, className: "stack" }, [element("h4", { className: "section-title", textContent: title }), ...children]);
  }

  async function accept(next) {
    const before = state ? modelKey(state) : modelKey(next);
    const fallback = next.fallback;
    if (fallback && fallback.id !== noticed) {
      if (state) onNotice(fallbackText(fallback, copy()));
      noticed = fallback.id;
    } else if (!fallback) {
      noticed = 0;
    }
    state = next;
    const key = JSON.stringify(next);
    if (key !== shown) {
      shown = key;
      render();
      onView(next);
    } else if (notifications.hasHeldCard()) {
      renderCards(copy());
    }
    if (modelKey(next) !== before) await onModelsChange();
  }

  async function run(action, values = {}) {
    busy = true;
    try {
      const next = await backend.invoke("network_action", { request: { action, ...values } });
      if (action === "rename") nameDraft = null;
      if (action === "allow_address") addressDraft = "";
      await accept(next);
    } catch (err) {
      onError(String(err.message || err));
      toggle.checked = Boolean(state?.enabled);
    } finally {
      busy = false;
    }
  }

  let refreshing = false;
  async function refresh() {
    if (busy || refreshing) return;
    refreshing = true;
    try {
      const next = await backend.invoke("network_action", { request: { action: "read" } });
      if (!busy) await accept(next);
    } catch (err) {
      onError(String(err.message || err));
    } finally {
      refreshing = false;
    }
  }

  async function revoke(machine) {
    if (await confirm(fill(copy().networkRevokeQuestion, { machine: machine.name }))) await run("revoke", { id: machine.id });
  }

  function pendingCard(item, c) {
    const actions = [button(`network-reject-${item.id}`, "cancel", c.networkReject, () => run("reject", { id: item.id }))];
    if (!item.confirmed) actions.push(button(`network-confirm-${item.id}`, "check", c.networkConfirm, () => run("confirm", { id: item.id }), true));
    const card = element("div", { id: `network-pending-${item.id}`, className: "network-card" }, [
      element("div", { className: "group-top" }, [
        element("strong", { textContent: fill(c.networkAllowTitle, { machine: item.name }) }),
        button(`network-help-${item.id}`, "help", c.helpOpen, () => onHelp()),
      ]),
      element("p", { className: "network-code", textContent: `${item.code.slice(0, 3)} ${item.code.slice(3)}` }),
      element("p", { textContent: item.confirmed ? fill(c.networkWaitingOther, { machine: item.name }) : fill(c.networkCodeNote, { machine: item.name }) }),
      element("p", { className: "note", textContent: c.networkDisclosure }),
      element("div", { className: "network-actions" }, actions),
    ]);
    card.setAttribute("role", "alertdialog");
    return card;
  }

  function jobCard(job, c) {
    return element("div", { id: `network-job-${job.id}`, className: "app-notification" }, [
      element("span", { className: "app-notification-text", textContent: jobText(job, c) }),
      button(`network-stop-${job.id}`, "stop", c.networkStop, () => run("stop", { job: job.id })),
    ]);
  }

  function renderCards(c) {
    const pending = state.pending.map((item) => ({ node: pendingCard(item, c) }));
    const running = state.jobs.filter((job) => job.kind !== "embedding" || job.state === "queued").map((job) => ({
      node: jobCard(job, c),
      text: jobText(job, c),
      mergeInto: job.kind === "image" && !job.incoming ? "image" : "",
    }));
    notifications.setCards([...pending, ...running].map((card) => ({ ...card, id: card.node.id })));
  }

  function render() {
    if (!state) return;
    const c = copy();
    const focused = document.activeElement?.id;
    toggle.checked = state.enabled;
    renderCards(c);

    const allowed = state.allowed.map((machine) => {
      const status = machine.online ? c.networkOnline : c.networkOffline;
      return row("hardware", machine.name, `${status} · ${fill(c.networkModelCount, { count: machine.models })} · ${machine.address}`, [
        button(`network-revoke-${machine.id}`, "delete", c.networkRevoke, () => revoke(machine)),
      ]);
    });
    const problems = (state.discovery_problems || []).map((problem) => {
      const node = element("div", { id: `network-problem-${problem.stage}`, className: "network-problem" }, [
        element("p", { textContent: problemText(problem, c) }),
        button(`network-problem-help-${problem.stage}`, "help", c.helpOpen, () => onHelp("local-network-problems")),
      ]);
      node.setAttribute("role", "status");
      return node;
    });
    if (!state.enabled) {
      container.replaceChildren(...problems, ...(allowed.length ? [section("network-allowed", c.networkAllowed, allowed, "")] : []));
      return;
    }

    const name = nameDraft ?? state.name;
    const saveName = button("network-save-name", "save", c.networkSaveName, () => run("rename", { name: nameDraft ?? state.name }));
    const connect = button("network-connect", "plus", c.networkConnect, () => run("allow_address", { address: addressDraft.trim() }));
    const found = state.discovered.map((machine) => row("hardware", machine.name, machine.address, [
      button(`network-allow-${machine.id}`, "plus", c.networkAllow, () => run("allow", { id: machine.id }), true),
    ]));
    const jobs = state.jobs.map((job) => row("models", job.model, jobText(job, c), [
      button(`network-list-stop-${job.id}`, "stop", c.networkStop, () => run("stop", { job: job.id })),
    ]));
    const last = state.last_job ? fill(c.networkLastJob, { job: jobText(state.last_job, c) }) : c.networkNoJobs;
    container.replaceChildren(
      element("div", { className: "rows" }, [
        inputRow("network-name", "rename", c.networkName, fill(c.networkAddress, { address: state.address }), name, "", (value) => { nameDraft = value; }, saveName),
        row("retry", c.networkRefresh, c.networkRefreshNote, [button("network-refresh", "retry", c.networkRefresh, () => run("refresh"))]),
      ]),
      ...problems,
      section("network-found", c.networkFound, found, c.networkNoneFound),
      element("div", { className: "rows" }, [
        inputRow("network-address", "search", c.networkManual, c.networkManualNote, addressDraft, "192.168.1.20", (value) => { addressDraft = value; }, connect),
      ]),
      section("network-allowed", c.networkAllowed, allowed, c.networkNoneAllowed),
      section("network-jobs", c.networkJobs, jobs, last),
    );
    if (focused === "network-name" || focused === "network-address") document.getElementById(focused)?.focus();
  }

  toggle.addEventListener("change", () => run("enable", { enabled: toggle.checked }));

  return {
    refresh,
    poll: () => (state?.enabled ? refresh() : Promise.resolve()),
    translate: render,
  };
}
