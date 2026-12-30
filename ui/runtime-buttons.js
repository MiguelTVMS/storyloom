import { fill } from "./i18n.js";
import { setIconButton } from "./icons.js";
import { runnerChoiceLabel } from "./model-view.js";

export const RUNTIME_SELECTS = ["runtime-gguf", "runtime-mlx", "runtime-vision", "runtime-image", "runtime-audio"];

// What the button beside a runtime dropdown does for the chosen runner.
export function runtimeAction(runner) {
  if (!runner || runner.supported === false) return "";
  if (!runner.installed) return "download";
  return runner.update_available ? "update" : "";
}

// Download and Update buttons beside the Local runtime dropdowns.
export function createRuntimeButtons({ get, backend, copy, onStatus, onDone }) {
  let runners = [];
  const busy = new Set();
  const find = (id) => runners.find((runner) => runner.spec?.id === get(id).value) || null;

  function render(next = runners) {
    runners = next || [];
    for (const id of RUNTIME_SELECTS) {
      const runner = find(id);
      const action = runtimeAction(runner);
      const button = get(`${id}-action`);
      button.hidden = !action;
      if (!action) continue;
      const words = copy();
      const name = runnerChoiceLabel(runner);
      const label = action === "update" ? fill(words.updateRunner, { runner: name }) : fill(words.downloadRunner, { runner: name });
      setIconButton(button, action === "update" ? "retry" : "downloads", label);
      button.dataset.action = action;
      button.disabled = busy.has(runner.spec.id);
    }
  }

  async function install(id) {
    const runner = find(id);
    if (!runtimeAction(runner) || busy.has(runner.spec.id)) return;
    const key = runner.spec.id;
    busy.add(key);
    render();
    onStatus(fill(copy().installingRunner, { runner: key }));
    try {
      await backend.invoke("install_runner", { id: key });
      busy.delete(key);
      await onDone();
      onStatus("");
    } catch (err) {
      onStatus(String(err));
    } finally {
      busy.delete(key);
      render();
    }
  }

  for (const id of RUNTIME_SELECTS) {
    get(id).addEventListener("change", () => render());
    get(`${id}-action`).addEventListener("click", () => install(id));
  }
  return { render, install };
}
