import { PROTECTIONS } from "./protections.js";
import { fill } from "./i18n.js";
import { localizeError } from "./core-errors.js";
import { appLink } from "./links.js";
import { namespaceFor, perLocale } from "./locale-catalog.js";

export const SAFETY_HELP_LINK = appLink("help", "disclaimers", "image-safety");

export { PROTECTIONS };

export const SAFETY_DEFAULTS = {
  safety_notice_ack: false,
  ...Object.fromEntries(PROTECTIONS.map(({ key }) => [key, true])),
};

export const SAFETY_COPY = perLocale("safety-notice");

export function safetyCopy(language) {
  return namespaceFor(language, "safety-notice");
}

/** The message to show for a refused image request, or an empty string for any other error. */
export function refusalText(value, language) {
  const match = /Image generation refused \([^)]*\): ([\s\S]+)$/.exec(String(value || ""));
  if (!match) return "";
  return fill(safetyCopy(language).refused, { reason: match[1].trim() });
}

export function showRefusal(notices, text, language, open) {
  notices.temporary(text, { href: SAFETY_HELP_LINK, label: safetyCopy(language).help, open }, { sticky: true });
}

export function createSafetyNotice(doc, backend, hooks) {
  const node = (id) => doc.getElementById(id);
  const box = node("safety-notice");
  const button = node("safety-acknowledge");
  const error = node("safety-error");
  let open = false;
  let saving = false;

  function present() {
    if (box.open) return;
    if (typeof box.showModal === "function") box.showModal();
    else box.setAttribute("open", "");
  }

  function dismiss() {
    open = false;
    if (box.open && typeof box.close === "function") box.close();
    else box.removeAttribute("open");
  }

  function translate() {
    if (!open) return;
    const copy = safetyCopy(hooks.language());
    node("safety-title").textContent = copy.title;
    node("safety-intro").textContent = copy.intro;
    node("safety-points").replaceChildren(...copy.points.map((point) => {
      const item = doc.createElement("li");
      item.textContent = point;
      return item;
    }));
    node("safety-law").textContent = copy.law;
    node("safety-software").textContent = copy.software;
    node("safety-forks").textContent = copy.forks;
    node("safety-safeguards").textContent = copy.safeguards;
    button.textContent = copy.acknowledge;
  }

  async function acknowledge() {
    if (saving) return;
    saving = true;
    button.disabled = true;
    error.hidden = true;
    try {
      const current = await backend.invoke("get_settings");
      const saved = await backend.invoke("save_settings", { settings: { ...current, safety_notice_ack: true } });
      dismiss();
      hooks.saved(saved);
    } catch (err) {
      error.textContent = localizeError(String(err?.message || err), hooks.language());
      error.hidden = false;
    } finally {
      saving = false;
      button.disabled = false;
    }
  }

  button.addEventListener("click", acknowledge);
  box.addEventListener("cancel", (event) => event.preventDefault());
  box.addEventListener("close", () => {
    if (open) present();
  });

  /** Shows the notice until the user acknowledges it. */
  function sync(settings) {
    if (settings?.safety_notice_ack === true) {
      if (open) dismiss();
      return false;
    }
    open = true;
    translate();
    present();
    return true;
  }

  return { sync, translate, acknowledge, isOpen: () => open };
}
