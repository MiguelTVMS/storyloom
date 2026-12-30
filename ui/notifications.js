import { setIconButton } from "./icons.js";

export const TEMPORARY_MS = 4000;

export function isRunningNotice(value) {
  return /(?:\.\.\.|…)$/.test(String(value || "").trim());
}

export function createNotifications(doc, hooks = {}) {
  const delay = Number.isFinite(hooks.delayMs) ? hooks.delayMs : TEMPORARY_MS;
  const schedule = hooks.setTimeout || setTimeout;
  const cancel = hooks.clearTimeout || clearTimeout;
  const icon = hooks.setIconButton || setIconButton;
  const closeLabel = hooks.closeLabel || (() => "Close");
  const items = [];
  let nextId = 1;

  function host() {
    return doc.getElementById("app-notifications");
  }

  function childNodes(row) {
    return Array.from(row.children || []);
  }

  function childByClass(row, name) {
    return childNodes(row).find((node) => node.className === name) || null;
  }

  function childById(row, id) {
    return childNodes(row).find((node) => node.id === id) || null;
  }

  function syncChildren(box, rows) {
    if (typeof box.insertBefore !== "function") {
      box.children = rows;
      return;
    }
    const wanted = new Set(rows);
    for (const child of [...box.children]) {
      if (!wanted.has(child)) child.remove();
    }
    rows.forEach((row, index) => {
      if (box.children[index] !== row) box.insertBefore(row, box.children[index] || null);
    });
  }

  function setBusy(row, busy) {
    const dots = childByClass(row, "chat-activity-icon");
    if (busy && !dots) {
      const span = doc.createElement("span");
      span.className = "chat-activity-icon";
      span.setAttribute("aria-hidden", "true");
      span.append(doc.createElement("i"), doc.createElement("i"), doc.createElement("i"));
      const label = childByClass(row, "app-notification-text");
      if (typeof row.insertBefore === "function") row.insertBefore(span, label);
      else row.children.unshift(span);
    } else if (!busy && dots) {
      if (typeof dots.remove === "function") dots.remove();
      else row.children = row.children.filter((node) => node !== dots);
    }
  }

  function ensureStop(row, item) {
    let button = childById(row, item.stopId || `stop-${item.id}`);
    if (!item.stoppable) {
      if (button) {
        if (typeof button.remove === "function") button.remove();
        else row.children = row.children.filter((node) => node !== button);
      }
      return;
    }
    if (!button) {
      button = doc.createElement("button");
      button.type = "button";
      button.id = item.stopId || `stop-${item.id}`;
      button.className = "icon-button quiet round";
      button.addEventListener("click", () => {
        if (typeof item.onStop === "function") item.onStop();
      });
      row.append(button);
    }
    icon(button, "stop", item.stopLabel || "");
    button.disabled = Boolean(item.stopDisabled);
  }

  function ensureLink(row, item) {
    if (!item.link || childById(row, `link-${item.id}`)) return;
    const anchor = doc.createElement("a");
    anchor.id = `link-${item.id}`;
    anchor.className = "app-link app-notification-link";
    anchor.setAttribute("href", item.link.href);
    anchor.textContent = item.link.label;
    anchor.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      removeItem(item);
      render();
      item.link.open(item.link.href);
    });
    row.append(anchor);
  }

  function ensureClose(row, item) {
    let button = childById(row, `close-${item.id}`);
    if (!button) {
      button = doc.createElement("button");
      button.type = "button";
      button.id = `close-${item.id}`;
      button.className = "icon-button quiet round";
      button.addEventListener("click", () => {
        removeItem(item);
        render();
      });
      row.append(button);
    }
    icon(button, "cancel", closeLabel());
  }

  function buildRow(item) {
    const row = doc.createElement("div");
    row.className = "app-notification is-new";
    row.dataset.kind = item.kind;
    row.dataset.id = item.id;
    row.setAttribute("role", "status");
    const label = doc.createElement("span");
    label.className = "app-notification-text";
    row.append(label);
    if (item.kind === "temporary") {
      row.dataset.tone = item.tone;
      row.addEventListener?.("pointerenter", () => hold(item.id, "hover"));
      row.addEventListener?.("pointerleave", () => release(item.id, "hover"));
      row.addEventListener?.("focusin", () => hold(item.id, "focus"));
      row.addEventListener?.("focusout", () => release(item.id, "focus"));
    }
    item.row = row;
    return row;
  }

  function updateRow(item, details = []) {
    if (item.kind === "card") return item.row;
    const row = item.row || buildRow(item);
    if (item.kind === "running") setBusy(row, Boolean(item.busy));
    const label = childByClass(row, "app-notification-text");
    if (label) label.textContent = [item.text, ...details].join(" · ");
    if (item.kind === "running") ensureStop(row, item);
    if (item.kind === "temporary") {
      ensureLink(row, item);
      ensureClose(row, item);
    }
    return row;
  }

  function render() {
    const box = host();
    if (!box) return;
    const details = new Map();
    const shown = [];
    for (const item of items) {
      const owner = item.mergeInto ? findRunning(item.mergeInto) : null;
      if (owner) {
        item.held = true;
        details.set(owner, [...(details.get(owner) || []), item.text]);
      } else if (!item.held) {
        shown.push(item);
      }
    }
    const rows = shown.map((item) => updateRow(item, details.get(item)));
    syncChildren(box, rows);
    box.hidden = rows.length === 0;
  }

  function findRunning(id) {
    return items.find((item) => item.kind === "running" && item.id === id) || null;
  }

  function removeItem(item) {
    const index = items.indexOf(item);
    if (index >= 0) items.splice(index, 1);
    if (item.timer) {
      cancel(item.timer);
      item.timer = null;
    }
    item.row = null;
  }

  function expire(item) {
    item.started = Date.now();
    item.timer = schedule(() => {
      item.timer = null;
      removeItem(item);
      render();
    }, item.remaining);
  }

  function showTemporary(text, link = null, options = {}) {
    const value = String(text || "").trim();
    if (!value) return;
    const tone = options.kind || "success";
    const item = {
      kind: "temporary", id: `temporary-${nextId++}`, text: value, link, tone,
      remaining: tone === "warning" ? 12000 : tone === "info" ? 7000 : delay,
      sticky: Boolean(options.sticky || tone === "error"), holds: new Set(), timer: null, row: null,
    };
    items.push(item);
    render();
    if (!item.sticky) expire(item);
  }

  const temporaryItem = (id) => items.find((item) => item.kind === "temporary" && item.id === id);

  function hold(id, reason = "menu") {
    const item = temporaryItem(id);
    if (!item) return;
    item.holds.add(reason);
    if (!item.timer) return;
    item.remaining = Math.max(0, item.remaining - (Date.now() - item.started));
    cancel(item.timer);
    item.timer = null;
  }

  function release(id, reason = "menu") {
    const item = temporaryItem(id);
    if (!item) return;
    item.holds.delete(reason);
    if (!item.holds.size && !item.timer && !item.sticky) expire(item);
  }

  function setRunning(id, spec) {
    if (!id) return;
    const current = findRunning(id);
    if (!spec || !String(spec.text || "").trim()) {
      if (current) removeItem(current);
      render();
      return;
    }
    if (current) {
      Object.assign(current, spec, { kind: "running", id, text: String(spec.text).trim() });
    } else {
      items.push({ ...spec, kind: "running", id, text: String(spec.text).trim(), row: null });
    }
    render();
  }

  function clearRunning(id) {
    const current = findRunning(id);
    if (current) removeItem(current);
    render();
  }

  function finish(id, doneText) {
    clearRunning(id);
    if (doneText) showTemporary(doneText);
  }

  // Cards built elsewhere share this stack. A card with mergeInto joins that running notice.
  // When the notice ends, the card waits for its next update so a finished job does not flash.
  function setCards(cards) {
    const next = new Map(cards.map((card) => [card.id, card]));
    const entry = (card) => ({ kind: "card", id: card.id, row: card.node, text: card.text || "", mergeInto: card.mergeInto || "", held: false });
    for (const item of [...items]) {
      if (item.kind !== "card") continue;
      const card = next.get(item.id);
      if (card) Object.assign(item, entry(card));
      else removeItem(item);
      next.delete(item.id);
    }
    for (const card of next.values()) items.push(entry(card));
    render();
  }

  function stack() {
    return items.map((item) => item.text);
  }

  return {
    temporary: showTemporary,
    hold,
    release,
    setRunning,
    clearRunning,
    finish,
    setCards,
    hasHeldCard: () => items.some((item) => item.held && !findRunning(item.mergeInto)),
    render,
    stack,
    runningText: (id) => {
      const current = findRunning(id);
      return current ? current.text : "";
    },
    temporaryText: () => {
      const last = [...items].reverse().find((item) => item.kind === "temporary");
      return last ? last.text : "";
    },
  };
}
