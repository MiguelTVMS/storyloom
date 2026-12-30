import { fill } from "./i18n.js";
import { iconSvg } from "./icons.js";

const EXCLUDED = "#app-modal, #link-dialog, #media-details";
const NON_TEXT_INPUTS = ["checkbox", "radio", "range", "file", "button", "submit", "color", "hidden"];
const FOCUSABLE = "button:not(:disabled), a[href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]";

const SHORT_IDS = {
  "delete-gallery-item": "delete",
  "close-chat-media": "closeNotice",
  "media-zoom-fit": "contextFit",
  "media-seek-back": "contextBack",
  "media-seek-forward": "contextForward",
  "stop-image": "stop",
};

const SHORT_PREFIXES = [
  ["helper-memory-save-", "save"],
  ["helper-memory-delete-", "delete"],
  ["helper-debug-add-memory", "contextAdd"],
  ["helper-debug-reset-persona", "contextReset"],
  ["helper-debug-save-persona", "save"],
  ["helper-debug-open-chat", "openModel"],
  ["helper-debug-clear-", "contextClear"],
  ["helper-debug-rename-chat", "rename"],
  ["network-list-stop-", "stop"],
  ["network-stop-", "stop"],
];

const GALLERY_LABELS = {
  add: "contextUseReference",
  remove: "contextRemoveReference",
};

export function isContextKey(event) {
  return event.key === "ContextMenu" || (event.key === "F10" && Boolean(event.shiftKey));
}

export function menuPosition(x, y, width, height, viewWidth, viewHeight) {
  const margin = 8;
  return {
    left: Math.max(margin, Math.min(x, viewWidth - width - margin)),
    top: Math.max(margin, Math.min(y, viewHeight - height - margin)),
  };
}

export function nextIndex(items, from, key) {
  const enabled = items.map((item, index) => (item.disabled ? -1 : index)).filter((index) => index >= 0);
  if (!enabled.length) return -1;
  if (key === "Home") return enabled[0];
  if (key === "End") return enabled[enabled.length - 1];
  const at = enabled.indexOf(from);
  const step = key === "ArrowUp" || key === "ArrowLeft" ? -1 : 1;
  return enabled[(at + step + enabled.length) % enabled.length];
}

function editable(node) {
  if (node.isContentEditable) return true;
  const field = node.closest("input, textarea");
  if (!field) return false;
  return field.tagName === "TEXTAREA" || !NON_TEXT_INPUTS.includes(String(field.type || "text").toLowerCase());
}

function shown(control, host) {
  for (let node = control; node && node !== host; node = node.parentElement) {
    if (node.hidden) return false;
  }
  return !host.hidden;
}

function text(node) {
  return String(node?.textContent || "").replace(/\s+/g, " ").trim();
}

function controlLabel(control, copy) {
  const id = control.id || "";
  if (control.matches(".help-link")) return copy.helpOpen;
  if (SHORT_IDS[id]) return copy[SHORT_IDS[id]];
  const gallery = GALLERY_LABELS[control.dataset.galleryAction];
  if (gallery) return copy[gallery];
  const prefixed = SHORT_PREFIXES.find(([prefix]) => id.startsWith(prefix));
  if (prefixed) return copy[prefixed[1]];
  return (control.getAttribute("aria-label") || control.title || text(control)).trim();
}

function controlIcon(control) {
  return control.querySelector("svg.icon")?.outerHTML || "";
}

export function controlAction(control, host, copy, extra = {}) {
  if (!control || !shown(control, host)) return null;
  const label = extra.label || controlLabel(control, copy);
  if (!label) return null;
  return {
    key: extra.key || control.id || label,
    label,
    icon: extra.icon ? iconSvg(extra.icon) : controlIcon(control),
    disabled: Boolean(control.disabled),
    run: extra.run || (() => control.click()),
  };
}

function actionsIn(host, selector, copy) {
  return [...host.querySelectorAll(selector)].map((control, index) => controlAction(control, host, copy, { key: `${selector}#${control.id || index}` }));
}

function named(host, selector, fallback = "") {
  return text(host.querySelector(selector)) || fallback;
}

export function contextTargets(doc, hooks) {
  const $ = (id) => doc.getElementById(id);
  const hasClass = (node, name) => node.classList.contains(name);

  function remoteAction(id, key, icon, select, copy, extra = {}) {
    const control = $(id);
    return {
      key: id,
      label: copy[key],
      icon: iconSvg(icon),
      disabled: Boolean(extra.disabled),
      run: async () => {
        await select();
        if (extra.run) extra.run(control);
        else if (!control.hidden && !control.disabled) control.click();
      },
    };
  }

  const revealChatSettings = () => {
    if ($("chat-settings").hidden) $("toggle-chat-settings").click();
  };

  function settingActions(row, copy) {
    const actions = [];
    const help = [];
    [...row.querySelectorAll("button, input, select, label[for]")].forEach((control, index) => {
      if (!shown(control, row)) return;
      if (control.tagName === "BUTTON") {
        (control.matches(".help-link") ? help : actions).push(controlAction(control, row, copy, { key: control.id || `button-${index}` }));
      } else if (control.tagName === "LABEL") {
        const input = $(control.getAttribute("for"));
        if (input?.type === "file") actions.push(controlAction(control, row, copy, { key: `file-${index}`, icon: "upload" }));
      } else if (control.tagName === "SELECT") {
        [...control.options].forEach((option, at) => {
          actions.push({
            key: `option-${index}-${option.value ?? at}`,
            label: text(option),
            icon: control.selectedIndex === at ? iconSvg("check") : "",
            checked: control.selectedIndex === at,
            disabled: Boolean(control.disabled || option.disabled),
            run: () => {
              if (control.selectedIndex === at) return;
              control.selectedIndex = at;
              for (const type of ["input", "change"]) control.dispatchEvent(new doc.defaultView.Event(type, { bubbles: true }));
            },
          });
        });
      } else if (control.type === "checkbox") {
        actions.push({
          key: control.id || `check-${index}`,
          label: control.checked ? copy.contextTurnOff : copy.contextTurnOn,
          icon: iconSvg(control.checked ? "cancel" : "check"),
          disabled: Boolean(control.disabled),
          run: () => control.click(),
        });
      }
    });
    return actions.length ? [...actions, ...help] : [];
  }

  const targets = [
    {
      selector: ".chat-item",
      identity: (row) => row.dataset.chatId,
      name: (row) => named(row, ".chat-item-name"),
      actions: (row, copy) => {
        const id = row.dataset.chatId;
        const select = async () => {
          if (hooks.currentChat() !== id) await hooks.openChat(id);
        };
        const actions = [
          { key: "open", label: copy.openModel, icon: iconSvg("open"), run: () => hooks.openChat(id) },
          remoteAction("rename-chat", "rename", "rename", select, copy, {
            run: () => {
              revealChatSettings();
              $("chat-name").focus();
              $("chat-name").select();
            },
          }),
          remoteAction("toggle-chat-settings", "chatSettings", "settings", select, copy, { run: revealChatSettings }),
        ];
        actions.push(remoteAction("delete-chat", "delete", "delete", select, copy));
        return actions;
      },
    },
    {
      selector: ".chat-media-button",
      parent: ".message-block",
      identityOfParent: (block) => block.dataset.messageId,
      name: (node) => node.getAttribute("aria-label"),
      actions: (node, copy) => {
        const block = node.closest(".message-block");
        const accept = block?.querySelector('[id^="accept-"]');
        const image = node.querySelector("img") ? accept : null;
        return [
          controlAction(node, node, copy, { key: "open", label: copy.openModel, icon: "open" }),
          image ? controlAction(image, block, copy) : null,
        ];
      },
    },
    {
      selector: ".message-block",
      identity: (block) => block.dataset.messageId,
      name: (_block, copy) => copy.contextMessage,
      actions: (block, copy) => [
        ...actionsIn(block, ".chat-media-button", copy),
        ...actionsIn(block, ".message-actions button, .message-edit .row button", copy),
      ],
    },
    {
      selector: "#profile-list .list-item",
      identity: (row) => row.dataset.itemId,
      name: (row) => named(row, ".list-item-name"),
      actions: (row, copy) => {
        const id = row.dataset.itemId;
        const select = () => {
          if ($("profile-id").value !== id) hooks.openProfile(id);
        };
        return [
          { key: "open", label: copy.openModel, icon: iconSvg("open"), run: select },
          remoteAction("copy-profile", "copy", "copy", select, copy),
          remoteAction("delete-profile", "delete", "delete", select, copy),
        ];
      },
    },
    {
      selector: "#profile-photo",
      name: (_node, copy) => copy.managePhoto,
      actions: (node, copy) => [
        controlAction(node, node, copy, { icon: "image" }),
        {
          key: "upload",
          label: copy.uploadPhoto,
          icon: iconSvg("upload"),
          run: () => {
            if ($("profile-photo-manage").hidden) node.click();
            $("profile-avatar").click();
          },
        },
        ...($("profile-avatar-gallery") && !$("profile-avatar-gallery").hidden ? [{
          key: "gallery",
          label: copy.chooseGalleryPhoto,
          icon: iconSvg("image"),
          run: () => $("profile-avatar-gallery").click(),
        }] : []),
      ],
    },
    {
      selector: "#profile-avatar-preview, #character-avatar-image, #conversation-avatar-image",
      name: (_node, copy) => copy.imagePreview,
      actions: (node, copy) => [controlAction(node, node, copy, { key: "open", label: copy.openModel, icon: "open" })],
    },
    {
      selector: ".gallery-card",
      identity: (card) => `${card.closest("[data-gallery-group]")?.id}:${card.dataset.referenceId}`,
      name: (card) => card.querySelector(".gallery-item").getAttribute("aria-label"),
      actions: (card, copy) => {
        const id = card.dataset.referenceId;
        const item = card.querySelector(".gallery-item");
        const actions = [
          controlAction(item, card, copy, { key: "open", label: copy.openModel, icon: "open" }),
          ...actionsIn(card, ".gallery-card-actions button", copy),
        ];
        if (id !== "avatar") {
          const profileId = card.dataset.profileId;
          if (profileId && card.dataset.kind === "image") {
            actions.push({ key: "avatar", label: copy.useAsProfilePhoto, icon: iconSvg("persona"), run: () => hooks.useAsProfilePhoto(profileId, id) });
          }
          actions.push({ key: "delete", label: copy.delete, icon: iconSvg("delete"), run: () => hooks.deleteGallery(id) });
        }
        return actions;
      },
    },
    {
      selector: "#chat-media-viewer",
      identity: () => "viewer",
      name: () => named($("chat-media-viewer"), "h2"),
      actions: (dialog, copy) => [
        ...actionsIn(dialog, ".media-viewer-controls button", copy),
        ...[...dialog.querySelectorAll(".media-viewer-header-actions button")]
          .map((control, index) => controlAction(control, dialog, copy, {
            key: control.id || `header-${index}`,
            label: control.id ? undefined : copy.helpOpen,
          })),
      ],
    },
    {
      selector: "#models .rail-link",
      identity: (row) => row.dataset.modelType,
      name: (row) => text(row),
      actions: (row, copy) => {
        const actions = [controlAction(row, row, copy, { key: "open", label: copy.openModel, icon: "open" })];
        if (hasClass(row, "active") && !$("open-search")?.hidden) actions.push(...actionsIn($("download-controls"), "button", copy));
        return actions;
      },
    },
    {
      selector: ".image-part",
      name: (row) => named(row, ".setting-name"),
      actions: (row, copy) => [...row.querySelectorAll("button")].map((control, index) => {
        const filename = control.closest(".image-part-matches") ? text(control).split(" · ")[0] : "";
        return controlAction(control, row, copy, { key: `part-${index}`, label: filename || undefined });
      }),
    },
    {
      selector: ".download-row",
      identity: (row) => row.dataset.modelId || row.dataset.downloadId,
      name: (row) => named(row, "strong"),
      actions: (row, copy) => {
        const link = row.querySelector(".model-file-detail a");
        return [
          ...actionsIn(row, ".download-controls button", copy),
          link ? controlAction(link, row, copy, { key: "page", label: copy.modelPage, icon: "search" }) : null,
        ];
      },
    },
    {
      selector: ".provider-item",
      identity: (item) => item.dataset.provider,
      name: (item) => named(item, "strong"),
      actions: (item, copy) => [controlAction(item, item, copy, { key: "open", label: copy.openModel, icon: "open" })],
    },
    {
      selector: ".search-hit",
      identity: (hit) => hit.dataset.result || hit.dataset.repo,
      name: (hit) => named(hit, "strong"),
      actions: (hit, copy) => [controlAction(hit, hit, copy, { key: "open", label: copy.openModel, icon: "open" })],
    },
    {
      selector: "#bank-list .list-item",
      identity: (row) => row.id,
      name: (row) => named(row, ".list-item-name"),
      actions: (row, copy) => {
        const id = row.id.slice("bank-".length);
        const select = async () => {
          if ($("bank-id").value !== id) await hooks.openBank(id);
        };
        return [
          { key: "open", label: copy.openModel, icon: iconSvg("open"), run: () => hooks.openBank(id) },
          remoteAction("rename-bank", "rename", "rename", select, copy),
          remoteAction("copy-bank", "copy", "copy", select, copy),
          remoteAction("delete-bank", "delete", "delete", select, copy),
        ];
      },
    },
    {
      selector: ".memory-item",
      identity: (row) => row.querySelector(".memory-actions button")?.id,
      name: (row) => named(row, ".memory-text"),
      actions: (row, copy) => actionsIn(row, ".memory-actions button", copy),
    },
    {
      selector: ".app-notification",
      identity: (row) => row.id || row.dataset.id,
      name: (row) => named(row, ".app-notification-text"),
      actions: (row, copy) => actionsIn(row, "button", copy),
      hold: (row) => {
        const id = row.dataset.id;
        if (!id) return null;
        hooks.holdNotice(id);
        return () => hooks.releaseNotice(id);
      },
    },
    {
      selector: ".helper-debug-row",
      name: (row, copy) => row.querySelector("input")?.getAttribute("aria-label") || copy.helperDebug,
      actions: (row, copy) => actionsIn(row, "button", copy),
    },
    {
      selector: ".helper-debug-section",
      name: (section) => named(section, "legend"),
      actions: (section, copy) => actionsIn(section, ".helper-debug-actions button", copy),
    },
    {
      selector: "#settings-group-advanced .group-top",
      name: (_row, copy) => copy.formatJson,
      actions: (row, copy) => {
        const format = row.querySelector("#format-settings");
        if (!format) return [];
        return [
          controlAction(format, row, copy),
          controlAction(row.querySelector("#advanced-doc-link"), row, copy, { label: copy.contextOpenGuide, icon: "open" }),
        ];
      },
    },
    {
      selector: "#search-detail-body",
      name: () => text($("search-detail-name")),
      actions: (row, copy) => [controlAction($("search-download"), row, copy, { label: copy.download })],
    },
    {
      selector: "#network-provider .setting",
      identity: (row) => row.querySelector("input, select, button")?.id,
      name: (row) => named(row, ".setting-name"),
      actions: settingActions,
    },
    {
      selector: ".network-card",
      identity: (card) => card.id,
      name: (card) => named(card, "strong"),
      actions: (card, copy) => [
        ...actionsIn(card, ".network-actions button", copy),
        ...actionsIn(card, ".group-top button", copy),
      ],
    },
    {
      selector: ".network-problem",
      identity: (row) => row.id,
      name: (row) => named(row, "p"),
      actions: (row, copy) => actionsIn(row, "button", copy),
    },
    {
      selector: ".setting",
      name: (row) => named(row, ".setting-name") || named(row, ".setting-text .note") || row.querySelector(".provider-picker")?.getAttribute("aria-label") || "",
      actions: settingActions,
    },
  ];
  if (!hooks.linkFor) return targets;
  const linked = {
    selector: ".nav-item, #settings-categories .rail-link, #model-tools .rail-link, #profile-tabs .tab, .help-topic, .help-section, #help-article h1, #help-article h2, #help-article h3, .field",
    name: (node) => named(node, "span") || text(node),
    actions: () => [],
  };
  return [...targets, linked].map((target) => ({
    ...target,
    actions: (host, copy) => {
      const actions = target.actions(host, copy);
      const link = hooks.linkFor(host);
      if (link) actions.push({ key: "copy-link", label: copy.linkCopy, icon: iconSvg("link"), run: () => hooks.copyLink(link) });
      return actions;
    },
  }));
}

const textTarget = {
  name: field => field.getAttribute("aria-label") || field.placeholder,
  actions(field, copy) {
    const selected = field.selectionStart !== field.selectionEnd && field.type !== "password";
    return [
      { key: "cut", label: copy.cutText, disabled: !selected || field.readOnly, run: () => field.ownerDocument.execCommand("cut") },
      { key: "copy", label: copy.copyText, disabled: !selected, run: () => field.ownerDocument.execCommand("copy") },
      { key: "paste", label: copy.pasteText, disabled: field.readOnly || !navigator.clipboard?.readText, run: async () => {
        const value = await navigator.clipboard.readText();
        if (field.ownerDocument.activeElement !== field || !value) return;
        field.ownerDocument.execCommand("insertText", false, value);
      }},
      { key: "select", label: copy.selectText, disabled: !field.value, run: () => field.select() },
    ];
  },
};

export function findContextTarget(doc, targets, node, copy) {
  if (typeof node?.selectionStart === "number" && !node.disabled) {
    return { target: textTarget, host: node, actions: textTarget.actions(node, copy) };
  }
  const start = node?.closest ? node : node?.parentElement;
  if (!start || start.closest(EXCLUDED) || editable(start)) return null;
  for (let host = start; host && host !== doc; host = host.parentElement) {
    for (const target of targets) {
      if (!host.matches(target.selector)) continue;
      const actions = target.actions(host, copy).filter(Boolean);
      if (actions.some((action) => !action.disabled)) return { target, host, actions };
    }
  }
  return null;
}

export function liveHost(doc, target, host) {
  if (host.isConnected) return host;
  if (target.parent) {
    const parent = host.closest(target.parent);
    if (!parent) return null;
    const identity = target.identityOfParent(parent);
    const index = [...parent.querySelectorAll(target.selector)].indexOf(host);
    const next = [...doc.querySelectorAll(target.parent)].find((node) => target.identityOfParent(node) === identity);
    return next?.querySelectorAll(target.selector)[index] || null;
  }
  if (!target.identity) return null;
  const identity = target.identity(host);
  return [...doc.querySelectorAll(target.selector)].find((node) => target.identity(node) === identity) || null;
}

export function bindContextMenus(doc, hooks) {
  const win = doc.defaultView;
  const targets = contextTargets(doc, hooks);
  const report = (err) => hooks.onError(String(err?.message || err));
  let open = null;
  let fromKeyboard = false;

  const menu = doc.createElement("div");
  menu.className = "context-menu";
  menu.id = "context-menu";
  menu.setAttribute("role", "menu");

  function focusHost(state) {
    const host = liveHost(doc, state.target, state.host);
    if (!host) return;
    const origin = host.contains(state.origin) ? state.origin.closest(FOCUSABLE) : null;
    const next = (origin && host.contains(origin)) ? origin : host.matches(FOCUSABLE) ? host : host.querySelector(FOCUSABLE);
    next?.focus({ preventScroll: true });
  }

  function close(restore = true) {
    if (!open) return;
    const state = open;
    open = null;
    menu.remove();
    menu.replaceChildren();
    state.release?.();
    if (restore) focusHost(state);
    return state;
  }

  async function choose(index) {
    const state = open;
    const picked = state.actions[index];
    if (picked.disabled) return;
    close();
    const host = liveHost(doc, state.target, state.host);
    if (!host) return;
    const actions = state.target.actions(host, hooks.copy()).filter(Boolean);
    const action = actions.find((item) => item.key === picked.key);
    if (!action || action.disabled) return;
    try {
      await action.run();
    } catch (err) {
      report(err);
    }
    if (!doc.activeElement || doc.activeElement === doc.body) focusHost(state);
  }

  function show(found, node, x, y) {
    close(false);
    const copy = hooks.copy();
    const name = String(found.target.name(found.host, copy) || "").slice(0, 80);
    menu.setAttribute("aria-label", name ? fill(copy.contextActionsFor, { name }) : copy.contextActions);
    const items = found.actions.map((action, index) => {
      const item = doc.createElement("button");
      item.type = "button";
      item.className = "context-menu-item";
      item.tabIndex = -1;
      item.setAttribute("role", action.checked === undefined ? "menuitem" : "menuitemradio");
      if (action.checked !== undefined) item.setAttribute("aria-checked", String(action.checked));
      if (action.disabled) item.setAttribute("aria-disabled", "true");
      const icon = doc.createElement("span");
      icon.className = "context-menu-icon";
      icon.setAttribute("aria-hidden", "true");
      icon.innerHTML = action.icon || "";
      const label = doc.createElement("span");
      label.className = "context-menu-label";
      label.textContent = action.label;
      item.title = action.label;
      item.append(icon, label);
      item.addEventListener("click", () => choose(index));
      item.addEventListener("pointermove", () => {
        if (!action.disabled) item.focus({ preventScroll: true });
      });
      return item;
    });
    menu.replaceChildren(...items);
    (found.host.closest("dialog") || doc.body).append(menu);
    menu.style.left = "0px";
    menu.style.top = "0px";
    const size = menu.getBoundingClientRect();
    const place = menuPosition(x, y, size.width, size.height, win.innerWidth, win.innerHeight);
    menu.style.left = `${place.left}px`;
    menu.style.top = `${place.top}px`;
    const anchor = found.host.getBoundingClientRect();
    open = { ...found, items, anchor, origin: node, release: found.target.hold?.(found.host) };
    items[nextIndex(found.actions, -1, "Home")].focus({ preventScroll: true });
  }

  doc.addEventListener("contextmenu", (event) => {
    if (menu.contains(event.target) || (fromKeyboard && open)) {
      event.preventDefault();
      return;
    }
    const found = findContextTarget(doc, targets, event.target, hooks.copy());
    if (!found) {
      close(false);
      return;
    }
    event.preventDefault();
    const box = found.host.getBoundingClientRect();
    const pointed = event.clientX || event.clientY;
    show(found, event.target, pointed ? event.clientX : box.left, pointed ? event.clientY : box.top);
  });

  doc.addEventListener("keyup", (event) => {
    if (event.key === "ContextMenu" || event.key === "F10") {
      win.setTimeout(() => { fromKeyboard = false; }, 0);
    }
  });

  doc.addEventListener("keydown", (event) => {
    if (open) {
      const at = open.items.indexOf(doc.activeElement);
      if (["ArrowDown", "ArrowUp", "ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
        event.preventDefault();
        event.stopPropagation();
        const next = open.items[nextIndex(open.actions, at, event.key)];
        next.focus({ preventScroll: true });
        next.scrollIntoView?.({ block: "nearest" });
      } else if (event.key === "Escape" || event.key === "Tab") {
        event.preventDefault();
        event.stopPropagation();
        close();
      } else if (isContextKey(event)) {
        event.preventDefault();
      }
      return;
    }
    if (!isContextKey(event)) return;
    const found = findContextTarget(doc, targets, event.target, hooks.copy());
    if (!found) return;
    event.preventDefault();
    event.stopPropagation();
    fromKeyboard = true;
    const box = event.target.getBoundingClientRect();
    show(found, event.target, box.left, Math.min(box.bottom, box.top + 48));
  }, true);

  doc.addEventListener("pointerdown", (event) => {
    fromKeyboard = false;
    if (open && !menu.contains(event.target)) close(false);
  }, true);

  doc.addEventListener("scroll", (event) => {
    if (!open || menu.contains(event.target)) return;
    if (event.target !== doc && !event.target.contains?.(open.host)) return;
    const now = open.host.getBoundingClientRect();
    if (Math.abs(now.top - open.anchor.top) > 4 || Math.abs(now.left - open.anchor.left) > 4) close();
  }, true);

  win.addEventListener("resize", () => close());
  win.addEventListener("blur", () => close(false));

  return { close };
}
