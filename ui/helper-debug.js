import { fill } from "./i18n.js";
import { controlKit } from "./form-controls.js";
import { formatAdvancedSettings, parseAdvancedSettings } from "./settings-form.js";

const PERSONA_FIELDS = ["name", "description", "tone", "limits"];

export function withHelperDebug(json, enabled, copy) {
  return formatAdvancedSettings({ ...parseAdvancedSettings(json, copy), helper_debug: enabled });
}

function blankPersona() {
  return { id: "helper-persona", name: "Setup", description: "", tone: "", limits: "" };
}

export function previewHelperDebug(state, request) {
  if (!state.settings.helper_debug) throw new Error("helper debugging is off");
  if (!state.helperDebug) state.helperDebug = { persona: blankPersona(), memories: [], next: 1 };
  const debug = state.helperDebug;
  const chat = state.chats.find((item) => item.helper);
  const text = String(request.text || "").trim();
  switch (request.action) {
    case "read":
      break;
    case "save_persona":
      if (!String(request.name || "").trim()) throw new Error("the helper name is empty");
      PERSONA_FIELDS.forEach((field) => {
        debug.persona[field] = String(request[field] || "").trim();
      });
      break;
    case "reset_persona":
      debug.persona = blankPersona();
      break;
    case "rename_chat":
      if (!String(request.name || "").trim()) throw new Error("chat name is empty");
      chat.name = request.name.trim();
      break;
    case "clear_chat":
      chat.messages = [];
      break;
    case "save_memory": {
      if (!text) throw new Error("memory text is empty");
      const found = debug.memories.find((memory) => memory.id === request.id);
      if (found) found.text = text;
      else debug.memories.push({ id: `helper-memory-${debug.next++}`, text });
      break;
    }
    case "delete_memory":
      debug.memories = debug.memories.filter((memory) => memory.id !== request.id);
      break;
    case "clear_memory":
      debug.memories = [];
      break;
    default:
      throw new Error(`unknown helper debug action: ${request.action}`);
  }
  return JSON.parse(JSON.stringify({ persona: debug.persona, chat, memories: debug.memories, pending: null }));
}

export function createHelperDebug({ document, container, backend, copy, confirm, onError, onChatChange, onOpenChat }) {
  let state = null;

  const { element, button, field, fieldset, input, textarea } = controlKit(document);

  function section(title, actions, children) {
    return fieldset(title, [...children, element("div", { className: "helper-debug-actions" }, actions)], "response-format helper-debug-section");
  }

  async function run(action, values = {}) {
    try {
      state = await backend.invoke("helper_debug", { request: { action, ...values } });
      render();
      if (action === "rename_chat" || action === "clear_chat") await onChatChange();
    } catch (err) {
      onError(String(err.message || err));
    }
  }

  async function confirmed(question, action, values) {
    if (await confirm(question)) await run(action, values);
  }

  function render() {
    if (!state) return;
    const c = copy();
    const labels = { name: c.helperDebugName, description: c.helperDebugDescription, tone: c.helperDebugTone, limits: c.helperDebugLimits };
    const inputs = {};
    const personaFields = PERSONA_FIELDS.map((key) => {
      const make = key === "description" ? textarea : input;
      inputs[key] = make(`helper-debug-${key}`, labels[key], state.persona[key] || "");
      return field(labels[key], inputs[key]);
    });
    const persona = section(c.helperDebugPersona, [
      button("helper-debug-reset-persona", "rollback", c.helperDebugResetPersona, () => confirmed(c.helperDebugResetQuestion, "reset_persona")),
      button("helper-debug-save-persona", "save", c.helperDebugSavePersona, () =>
        run("save_persona", Object.fromEntries(PERSONA_FIELDS.map((key) => [key, inputs[key].value])))),
    ], personaFields);

    const chatName = input("helper-debug-chat-name", c.helperDebugName, state.chat.name);
    const messages = (state.chat.messages || []).filter((message) => !message.hidden);
    const chatFacts = [fill(c.helperDebugMessages, { count: messages.length })];
    if (state.pending) chatFacts.push(fill(c.helperDebugPending, { tool: state.pending }));
    const chat = section(c.helperDebugChat, [
      button("helper-debug-open-chat", "open", c.helperDebugOpenChat, () => onOpenChat(state.chat.id)),
      button("helper-debug-clear-chat", "delete", c.helperDebugClearChat, () => confirmed(c.helperDebugClearChatQuestion, "clear_chat")),
      button("helper-debug-rename-chat", "save", c.helperDebugRenameChat, () => run("rename_chat", { name: chatName.value })),
    ], [
      field(c.helperDebugName, chatName),
      element("p", { id: "helper-debug-chat-facts", className: "note", textContent: chatFacts.join(" · ") }),
      element("ol", { className: "helper-debug-messages" }, messages.slice(-10).map((message) =>
        element("li", { textContent: `${message.role === "user" ? c.helperDebugYou : state.persona.name}: ${message.text}` }))),
    ]);

    const rows = state.memories.map((memory) => {
      const memoryText = input(`helper-memory-${memory.id}`, c.helperDebugMemory, memory.text);
      return element("div", { className: "helper-debug-row" }, [
        memoryText,
        button(`helper-memory-save-${memory.id}`, "save", c.helperDebugSaveMemory, () => run("save_memory", { id: memory.id, text: memoryText.value })),
        button(`helper-memory-delete-${memory.id}`, "delete", c.helperDebugDeleteMemory, () =>
          confirmed(c.helperDebugDeleteMemoryQuestion, "delete_memory", { id: memory.id })),
      ]);
    });
    const fresh = input("helper-debug-new-memory", c.helperDebugNewMemory, "", null, { placeholder: c.helperDebugNewMemory });
    const memory = section(c.helperDebugMemory, [
      button("helper-debug-clear-memory", "delete", c.helperDebugClearMemory, () => confirmed(c.helperDebugClearMemoryQuestion, "clear_memory")),
    ], [
      ...(rows.length ? rows : [element("p", { className: "note", textContent: c.helperDebugNoMemory })]),
      element("div", { className: "helper-debug-row" }, [
        fresh,
        button("helper-debug-add-memory", "plus", c.helperDebugAddMemory, () => run("save_memory", { text: fresh.value })),
      ]),
    ]);
    container.replaceChildren(persona, chat, memory);
  }

  return {
    async show(enabled) {
      container.hidden = !enabled;
      if (!enabled) {
        state = null;
        container.replaceChildren();
        return;
      }
      await run("read");
    },
    refresh: () => (state ? run("read") : Promise.resolve()),
    translate: render,
  };
}
