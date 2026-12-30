import { fill } from "./i18n.js";
import { isExternalModel, modelTypeLabel } from "./model-view.js";

const purposes = ["conversation", "image_recognition", "image_generation", "audio", "embedding", "guard"];

// Ask at configuration time only. Background work must never manufacture a
// consent dialog in response to a model request. The core gates every dispatch.
export function providerConsent({ backend, ask, copy }) {
  const send = (request) => backend.invoke("provider_consent", { request });
  const title = (grant) => grant.name + " · " + modelTypeLabel(grant.purpose, copy());
  const details = (grant) => copy().providerData[grant.purpose];
  async function approve(id, purpose) {
    if (!isExternalModel(id)) return true;
    const [grant] = await send({ action: "review", id, purpose });
    if (!grant) return true;
    const c = copy();
    const question = fill(c.providerQuestion, { destination: title(grant), data: details(grant) });
    const answer = await ask(question, [
      { id: "allow-provider", label: c.providerAllow, icon: "shield", value: true },
      { id: "cancel-provider", label: c.cancel, icon: "cancel", value: false, primary: true },
    ], "settings", "provider-permissions");
    if (answer !== true) return false;
    await send({ action: "allow", id, grant });
    return true;
  }
  async function changes(before, after) {
    for (const purpose of [...purposes, "assistant"]) {
      const key = purpose + "_model_id";
      if (before[key] !== after[key] && !await approve(after[key], purpose === "assistant" ? "conversation" : purpose)) return false;
    }
    return true;
  }
  async function render(target, report) {
    const doc = target.ownerDocument;
    const grants = await send({ action: "list" });
    target.replaceChildren();
    if (!grants.length) target.textContent = copy().providerEmpty;
    for (const grant of grants) {
      const row = doc.createElement("div");
      row.className = "group-top";
      const text = doc.createElement("div");
      const name = doc.createElement("strong");
      name.textContent = title(grant);
      const note = doc.createElement("div");
      note.className = "note";
      note.textContent = details(grant);
      text.append(name, note);
      const button = doc.createElement("button");
      button.type = "button";
      button.textContent = copy().providerRevoke;
      button.setAttribute("aria-label", button.textContent + " · " + title(grant));
      button.onclick = async () => {
        try {
          await send({ action: "revoke", grant });
          await render(target, report);
        } catch (error) { report(String(error)); }
      };
      row.append(text, button);
      target.append(row);
    }
  }
  return { approve, changes, render };
}
