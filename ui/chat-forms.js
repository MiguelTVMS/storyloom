import { controlKit } from "./form-controls.js";
import { iconSvg } from "./icons.js";

const idle = () => {};

// Conversation overrides shared by chat settings and the profile Conversation tab.
export const CONVERSATION_ROWS = [
  { name: "style", icon: "text", label: "conversationStyle", options: [["", "inheritSetting"], ["short", "styleShort"], ["long", "styleLong"]] },
  { name: "scenes", icon: "scene", label: "sceneDescriptions", options: [["", "inheritSetting"], ["on", "sceneOn"], ["off", "sceneOff"]] },
  {
    name: "media",
    icon: "image",
    label: "mediaFrequency",
    options: [["", "inheritSetting"], ["off", "mediaOff"], ["sometimes", "mediaSometimes"], ["most", "mediaMost"], ["always", "mediaAlways"]],
  },
];

// Kit controls whose text stays bound to the catalog, so a language change rewrites it in place.
export function formBuilder(document, copy) {
  const kit = controlKit(document);

  function bind(node, key, attribute = "data-i18n") {
    node.setAttribute(attribute, key);
    return node;
  }

  function text(tag, key, properties = {}) {
    return bind(kit.element(tag, { textContent: copy[key], ...properties }), key);
  }

  function hint(id, key, properties = {}) {
    return text("p", key, { id, className: "note", ...properties });
  }

  function action(id, key, properties = {}) {
    return text("button", key, { id, type: "button", ...properties });
  }

  function actions(...buttons) {
    return kit.element("div", { className: "actions" }, buttons);
  }

  function help(topic, section) {
    // app.js opens Help for every `.help-link` on the page.
    const node = kit.help("", copy.helpOpen, idle);
    node.dataset.helpTopic = topic;
    node.dataset.helpSection = section;
    return node;
  }

  function input(id, key, { onInput = idle, placeholder = "", submit = null, type = "text" } = {}) {
    const node = kit.input(id, copy[key], "", onInput, { placeholder: placeholder ? copy[placeholder] : "", submit, type });
    if (placeholder) bind(node, placeholder, "data-i18n-placeholder");
    return bind(node, key, "data-i18n-aria");
  }

  function textarea(id, rows) {
    return kit.element("textarea", { id, rows });
  }

  function select(id, key, options = [], onPick = idle) {
    const node = kit.select(id, copy[key], options.map(([value, label]) => [value, copy[label]]), options.length ? options[0][0] : "", onPick);
    options.forEach(([, label], index) => bind(node.children[index], label));
    return bind(node, key, "data-i18n-aria");
  }

  function field(key, control, labelId = `${control.id}-label`) {
    const node = kit.field(copy[key], control);
    const label = bind(node.children[0], key);
    label.id = labelId;
    return node;
  }

  function row(icon, key, control, { note = null, beside = [] } = {}) {
    const controls = beside.length ? [kit.control(control, ...beside)] : [control];
    const node = kit.row(icon, copy[key], note ? copy[note.key] : "", controls);
    const body = node.children[1];
    bind(body.children[0], key).id = `${control.id}-label`;
    if (note) {
      bind(body.children[1], note.key).id = note.id;
      control.setAttribute("aria-describedby", note.id);
    }
    body.addEventListener("click", () => control.focus());
    return node;
  }

  function rows(children, properties = {}) {
    return kit.element("div", { className: "rows", ...properties }, children);
  }

  function conversation(prefix, notes = {}, fields = CONVERSATION_ROWS) {
    return rows(fields.map(({ name, icon, label, options }) => row(icon, label, select(`${prefix}-${name}`, label, options), { note: notes[name] })));
  }

  function group(tag, id, key, children, extra = []) {
    const title = text(tag, key, { id, className: "group-title" });
    const top = extra.length ? kit.element("div", { className: "group-top" }, [title, ...extra]) : title;
    const node = kit.element("div", { className: "group" }, [top, ...children]);
    node.setAttribute("role", "group");
    node.setAttribute("aria-labelledby", id);
    return node;
  }

  function mount(name, children) {
    const host = document.querySelector(`[data-form="${name}"]`);
    children.forEach((child) => host.append(child));
    return host;
  }

  return { kit, bind, text, hint, action, actions, help, input, textarea, select, field, row, rows, conversation, group, mount };
}

export function mountChatForms(document, copy, hooks = {}) {
  const form = formBuilder(document, copy);
  const { kit } = form;
  const on = (name) => hooks[name] || idle;

  form.mount("new-chat", [
    form.field("userProfile", form.select("start-user", "userProfile"), "user-profile-label"),
    form.field("aiProfile", form.select("start-ai", "aiProfile"), "ai-profile-label"),
    kit.element("fieldset", {id:"additional-characters", hidden:true}),
    form.actions(form.action("start-chat", "startChat", { className: "primary" }), form.action("cancel-chat", "cancel")),
  ]);

  const mark = kit.element("span", { innerHTML: iconSvg("search") });
  mark.dataset.icon = "search";
  form.mount("chat-search", [mark, form.input("chat-search", "searchChats", { type: "search", placeholder: "searchChats", onInput: on("searchChats") })]);

  const rename = kit.button("rename-chat", "rename", copy.rename, on("renameChat"));
  const name = form.input("chat-name", "chatName", { submit: () => rename.click() });
  const conversation = form.group("h3", "chat-conversation-label", "chatConversation", [
    form.conversation("chat", { media: { id: "video-rule", key: "videoRule" } }),
    form.actions(form.action("save-chat-conversation", "saveConversation", { className: "primary" })),
  ], [form.help("chats", "chat-settings")]);
  conversation.id = "chat-conversation";
  form.mount("chat-settings", [form.rows([form.row("rename", "chatName", name, { beside: [rename] })]), conversation]);

  const history = form.input("history-search", "searchHistory", { type: "search", onInput: on("searchHistory") });
  history.addEventListener("change", () => on("searchHistory")());
  const search = kit.button("search-history", "search", copy.searchHistoryAction, on("searchHistory"));
  const historyField = form.field("searchHistory", kit.element("div", { className: "row" }, [history, search]), "history-search-label");
  document.getElementById("memory-panel").prepend(historyField);

  const reply = kit.round("reply-chat", "reply", copy.reply, on("reply"));
  reply.hidden = true;
  const composer = kit.composer(copy, {
    ids: {
      activity: "chat-activity", activityLabel: "chat-activity-label", box: "composer-box", input: "chat-message",
      speech: "speech-chat", stop: "stop", send: "send-chat", hint: "composer-hint",
    },
    before: [kit.round("request-image", "image", copy.requestImage, on("requestImage"))],
    after: [reply],
    textSend: false,
    onSend: on("send"),
    onStop: on("stop"),
  });
  form.bind(composer.input, "message", "data-i18n-placeholder");
  form.bind(composer.input, "message", "data-i18n-aria");
  form.bind(composer.send, "send", "data-i18n-aria");
  form.bind(composer.hint, "composerHint");
  form.mount("composer", composer.children);
  return composer;
}

// The inline editor for one message, shared by chats and the assistant.
export function messageEditor(document, copy, { text, ids, onSave, onCancel }) {
  const kit = controlKit(document);
  const area = kit.element("textarea", { id: ids.text, rows: 3, value: text });
  area.setAttribute("aria-label", copy.edit);
  const save = kit.button(ids.save, "check", copy.save, () => onSave(area.value));
  const cancel = kit.button(ids.cancel, "cancel", copy.cancel, onCancel);
  return kit.element("div", { className: "message-edit" }, [area, kit.element("div", { className: "row" }, [save, cancel])]);
}
