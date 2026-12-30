import { modelUses } from "./model-view.js";

export function createThinkingSwitch({ row, input, backend }) {
  let shown = "";
  let token = 0;
  let enabled = false;

  async function show(model, force = false) {
    const id = model?.installed && modelUses(model).text ? model.spec.id : "";
    if (id === shown && !force) return;
    if (id !== shown) row.hidden = true;
    shown = id;
    const mine = ++token;
    if (!id) return;
    try {
      const state = await backend.invoke("model_thinking", { model_id: id });
      if (mine !== token) return;
      enabled = Boolean(state.enabled);
      input.checked = enabled;
      row.hidden = !state.supported;
    } catch (_err) {
      if (mine === token) row.hidden = true;
    }
  }

  async function save() {
    const model_id = shown;
    if (!model_id || input.checked === enabled) return;
    const mine = token;
    const state = await backend.invoke("set_model_thinking", { model_id, enabled: input.checked });
    if (mine === token) {
      enabled = Boolean(state.enabled);
      input.checked = enabled;
    }
  }

  return { show, save };
}
