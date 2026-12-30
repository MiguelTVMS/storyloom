import { setIconButton } from "./icons.js";

export function noticeText(value) {
  return String(value || "").trim();
}

export function isProgressNotice(value) {
  return /(?:\.\.\.|…)$/.test(noticeText(value));
}

export function noticeClosesOnClear(kind) {
  return kind === "notice" || kind === "progress";
}

export function createAppModal(doc, hooks = {}) {
  let kind = "";
  let pending = null;
  const icon = hooks.setIconButton || setIconButton;

  function node(id) {
    return doc.getElementById(id);
  }

  function dialog() {
    return node("app-modal");
  }

  function closeDialog() {
    const box = dialog();
    if (!box) return;
    if (box.open && typeof box.close === "function") box.close();
    else box.removeAttribute("open");
    box.hidden = true;
    box.dataset.kind = "";
  }

  function settle(result) {
    const resolve = pending;
    pending = null;
    kind = "";
    closeDialog();
    if (resolve) resolve(result);
  }

  function show(nextKind, modal) {
    const box = dialog();
    kind = nextKind;
    box.hidden = false;
    box.dataset.kind = nextKind;
    if (modal && typeof box.showModal === "function") box.showModal();
    else if (typeof box.show === "function") box.show();
    else {
      box.hidden = false;
      box.setAttribute("open", "");
    }
  }

  function clearActions() {
    node("app-modal-actions").replaceChildren();
  }

  function addAction(action, labelled = false) {
    const button = doc.createElement("button");
    button.type = "button";
    button.id = action.id;
    button.className = action.primary ? "icon-button primary" : "icon-button quiet";
    icon(button, action.icon, action.label);
    if (labelled) {
      // A choice in a confirmation shows its words beside the icon.
      const words = doc.createElement("span");
      words.className = "app-modal-label";
      words.textContent = action.label;
      button.className = action.primary ? "app-modal-choice primary" : "app-modal-choice";
      button.append(words);
    }
    button.addEventListener("click", () => settle(action.value));
    node("app-modal-actions").append(button);
    return button;
  }

  function setHelp(topic, section) {
    const help = node("app-modal-help");
    if (!help) return;
    help.hidden = !section;
    if (section) {
      help.dataset.helpTopic = topic || "";
      help.dataset.helpSection = section;
    }
  }

  function notice(value, copy) {
    const text = noticeText(value);
    if (!text) {
      if (noticeClosesOnClear(kind)) settle(null);
      return;
    }
    if (kind === "confirm") return;
    node("app-modal-text").textContent = text;
    clearActions();
    setHelp("", "");
    if (!isProgressNotice(text)) {
      addAction({
        id: "app-modal-close",
        icon: "cancel",
        label: copy.closeNotice || copy.cancel,
        value: null,
      });
    }
    show(isProgressNotice(text) ? "progress" : "notice", false);
  }

  function confirm(request) {
    if (pending) settle(null);
    return new Promise((resolve) => {
      pending = resolve;
      node("app-modal-text").textContent = request.text;
      clearActions();
      setHelp(request.helpTopic, request.helpSection);
      const buttons = request.actions.map((action) => addAction(action, true));
      show("confirm", true);
      buttons[buttons.length - 1]?.focus?.();
    });
  }

  const box = dialog();
  if (box) {
    box.addEventListener("cancel", (event) => {
      event.preventDefault();
      if (kind === "progress") return;
      settle(null);
    });
  }
  const help = node("app-modal-help");
  if (help && hooks.onHelp) {
    help.addEventListener("click", () => {
      hooks.onHelp(help.dataset.helpTopic, help.dataset.helpSection);
    });
  }

  return {
    notice,
    confirm,
    close: () => settle(null),
    kind: () => kind,
  };
}
