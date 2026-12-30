import { namespaceFor, perLocale } from "./locale-catalog.js";

export const CONVERSATION_COPY = perLocale("conversation");

export function conversationCopy(locale) {
  return namespaceFor(locale, "conversation");
}
