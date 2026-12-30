import { messageEditor } from "./chat-forms.js";
import { canRegenerate, formatFullTime, formatMessageTime, messageSide, visibleReplyTurn } from "./chat-view.js";
import { visibleMessages } from "./conversation.js";
import { controlKit } from "./form-controls.js";
import { fill, stringsFor } from "./i18n.js";
import { iconSvg, setIconButton } from "./icons.js";
import { appLink, fillLinkedMessage } from "./links.js";
import { messageMedia } from "./media-viewer.js";
import { replyActivity } from "./reply-status.js";

export const ASSISTANT_HELP = appLink("help", "chats", "helper-chat");

// The assistant chat drawn the same way in the floating panel and in its own window.
// `act(type, values)` hands every change to the assistant controller in the main window.
export function createAssistantView(doc, root, { detached = false, act, media = () => null }) {
  let state = null;
  let drawn = "";
  let labelled = "";
  let draftVersion = -1;
  let editing = null;
  let renaming = false;

  const kit = controlKit(doc);
  const first = stringsFor();

  function make(tag, className = "", id = "", children = []) {
    return kit.element(tag, { className, id }, children);
  }

  function button(id, icon, onClick, ...classes) {
    const node = kit.button(id, icon, "", onClick);
    classes.forEach((name) => node.classList.add(name));
    return node;
  }

  const mark = make("span", "assistant-mark");
  mark.innerHTML = iconSvg("assistant");
  const title = make("h2", "assistant-title", "assistant-title");
  const nameInput = kit.input("assistant-name", first.chatName, "", () => {}, { submit: () => saveName() });
  nameInput.className = "assistant-name";
  nameInput.hidden = true;
  const rename = button("assistant-rename", "rename", () => (renaming ? saveName() : startRename()), "quiet");
  // Not a `.help-link`: the assistant opens Help through its own link action.
  const help = button("assistant-help", "help", () => act("link", { href: ASSISTANT_HELP }), "quiet");
  const swap = detached
    ? button("assistant-dock", "dock", () => act("dock"), "quiet")
    : button("assistant-popout", "popout", () => act("popout"), "quiet");
  const close = button("assistant-close", "cancel", () => act("close"), "quiet");
  const header = make("header", "assistant-header", "assistant-header", [mark, title, nameInput, rename, help, swap, close]);

  const messages = make("div", "messages assistant-messages", "assistant-messages");
  messages.setAttribute("role", "log");

  const notice = kit.note("", "assistant-notice");
  notice.classList.add("assistant-notice");
  notice.hidden = true;

  const composer = kit.composer(first, {
    ids: {
      activity: "assistant-activity", activityLabel: "assistant-activity-label", box: "assistant-composer", input: "assistant-input",
      speech: "assistant-speech", stop: "assistant-stop", send: "assistant-send", hint: "assistant-hint",
    },
    notice,
    onInput: (text) => act("draft", { text }),
    onSend: () => submit(),
    onStop: () => act("stop"),
  });
  const { input, speech, stop, send, box } = composer;

  root.classList.add("assistant");
  root.setAttribute("role", detached ? "main" : "dialog");
  root.setAttribute("aria-labelledby", "assistant-title");
  const model = make("div", "assistant-model-name note");
  root.replaceChildren(header, model, messages, make("div", "composer", "", composer.children));

  function submit() {
    if (!state || state.busy || state.blocked || !input.value.trim()) return;
    act("send", { text: input.value });
  }

  function startRename() {
    if (!state) return;
    renaming = true;
    nameInput.value = state.name;
    title.hidden = true;
    nameInput.hidden = false;
    label(true);
    nameInput.focus();
    nameInput.select();
  }

  function endRename() {
    renaming = false;
    nameInput.hidden = true;
    title.hidden = false;
    label(true);
  }

  function saveName() {
    const name = nameInput.value.trim();
    endRename();
    if (name && name !== state.name) act("rename", { name });
  }

  nameInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      endRename();
    }
  });
  root.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || detached) return;
    event.preventDefault();
    if (editing) edit(null);
    else act("close");
  });
  messages.addEventListener("click", (event) => {
    const anchor = event.target?.closest?.("a[data-app-link]");
    if (!anchor) return;
    event.preventDefault();
    event.stopPropagation();
    act("link", { href: anchor.getAttribute("data-app-link") });
  });

  function edit(id) {
    editing = id;
    drawMessages(true);
    if (id) messages.querySelector("#assistant-edit-text")?.focus();
  }

  const action = kit.button;

  function editor(message, copy) {
    return messageEditor(doc, copy, {
      text: message.text,
      ids: { text: "assistant-edit-text", save: "assistant-save-edit", cancel: "assistant-cancel-edit" },
      onSave: (text) => {
        edit(null);
        act("edit", { id: message.id, text });
      },
      onCancel: () => edit(null),
    });
  }

  function block(message, copy) {
    const side = messageSide(message.role);
    const node = make("div", `message-block ${side}`);
    node.dataset.messageId = message.id || "";
    node.dataset.assistantChat = state.id;
    if (editing && message.id === editing) {
      node.append(editor(message, copy));
      return node;
    }
    const row = make("div", `message ${side}`);
    fillLinkedMessage(doc, row, message.text, false);
    for (const item of messageMedia(message)) {
      const shown = media(item);
      if (shown) row.append(shown);
    }
    const meta = make("div", "message-meta");
    if (message.created_at) {
      const time = make("time", "message-time");
      time.textContent = formatMessageTime(message.created_at, state.locale);
      time.dateTime = new Date(message.created_at).toISOString();
      time.title = formatFullTime(message.created_at, state.locale);
      meta.append(time);
    }
    if (message.id && !state.busy && !state.blocked) {
      const actions = make("div", "message-actions", "", [
        action(`assistant-edit-${message.id}`, "edit", copy.edit, () => edit(message.id)),
        action(`assistant-rollback-${message.id}`, "rollback", copy.rollback, () => act("rollback", { id: message.id })),
      ]);
      if (canRegenerate(message)) {
        actions.append(action(`assistant-regenerate-${message.id}`, "regenerate", copy.regenerate, () => act("regenerate", { id: message.id })));
      }
      meta.append(actions);
    }
    node.append(row, meta);
    return node;
  }

  function drawMessages(force = false) {
    const key = JSON.stringify([state.locale, state.messages, state.stream, state.busy, state.blocked, editing]);
    if (!force && key === drawn) return;
    drawn = key;
    const copy = stringsFor(state.locale);
    const shown = visibleMessages(state.messages);
    if (!shown.length && !state.stream) {
      const empty = make("p", "note assistant-empty", "assistant-empty");
      empty.textContent = copy.helperHidden;
      messages.replaceChildren(empty);
      return;
    }
    const nodes = shown.map((message) => block(message, copy));
    if (state.stream) {
      const row = make("div", "message assistant", "assistant-stream");
      fillLinkedMessage(doc, row, visibleReplyTurn(state.stream, "", "", false).text, false);
      nodes.push(row);
    }
    messages.replaceChildren(...nodes);
    if (!editing) messages.scrollTop = messages.scrollHeight;
  }

  function label(force = false) {
    if (!force && labelled === state.locale) return;
    labelled = state.locale;
    const copy = stringsFor(state.locale);
    setIconButton(rename, renaming ? "check" : "rename", renaming ? copy.save : copy.rename);
    setIconButton(help, "help", fill(copy.helpOpenTopic, { topic: copy.helperChat }));
    if (detached) setIconButton(swap, "dock", copy.assistantDock);
    else setIconButton(swap, "popout", copy.assistantPopout);
    setIconButton(close, "cancel", copy.assistantClose);
    composer.translate(copy);
    nameInput.setAttribute("aria-label", copy.chatName);
    messages.setAttribute("aria-label", copy.helperChat);
  }

  function render(next) {
    state = next;
    label();
    const assistant = stringsFor(next.locale).assistantNav;
    title.textContent = !next.name || ["Setup", "Configuração"].includes(next.name) ? assistant : next.name;
    model.hidden = !next.model;
    model.textContent = next.model || "";
    if (next.draftVersion !== draftVersion) {
      draftVersion = next.draftVersion;
      input.value = next.draft;
      composer.fit();
    }
    if (next.busy) editing = null;
    drawMessages();
    composer.showActivity(replyActivity(next.phase, stringsFor(next.locale)));
    notice.textContent = next.notice || "";
    notice.hidden = !next.notice;
    box.classList.toggle("busy", Boolean(next.busy));
    stop.hidden = !next.busy;
    send.hidden = Boolean(next.busy);
    send.disabled = Boolean(next.blocked);
  }

  return {
    render,
    header,
    input,
    speech,
    typed: composer.typed,
    focus: () => input.focus(),
    scrollToEnd: () => { messages.scrollTop = messages.scrollHeight; },
  };
}
