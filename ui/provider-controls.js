import { conversationCopy } from "./conversation-copy.js";
import { isExternalModel, isRemoteModel } from "./model-view.js";

export { controlKit } from "./form-controls.js";

export const LOCAL_PROVIDER = "local";
export const NETWORK_PROVIDER = "network";

export function registeredProviders(view) {
  return view?.registered || [];
}

// The enabled providers that can serve one model type.
export function servingProviders(view, type) {
  return registeredProviders(view).filter((item) => item.enabled && item.types.includes(type));
}

export function providerOf(id) {
  if (isRemoteModel(id)) return NETWORK_PROVIDER;
  return isExternalModel(id) ? String(id).split(":")[1] : LOCAL_PROVIDER;
}

export function providerName(item, locale) {
  if (item.label) return item.label;
  const c = conversationCopy(locale);
  if (item.id === LOCAL_PROVIDER) return c.localProvider;
  if (item.id === NETWORK_PROVIDER) return c.networkProvider;
  if (item.id === "custom") return c.custom;
  return item.name;
}

export function providerIcon(kind) {
  if (kind === "local" || kind === "network") return "hardware";
  return kind === "cli" ? "tools" : "link";
}
