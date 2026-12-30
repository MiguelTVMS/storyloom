import { fill } from "./i18n.js";

export function orderedReferences(ids) {
  const unique = [...new Set((ids || []).filter(Boolean))];
  return unique;
}

export function moveReference(ids, id, group, target = null, after = false) {
  const current = orderedReferences(ids);
  if (group === "all") return current.filter((item) => item !== id);
  if (target === id) return current.includes(id) ? current : orderedReferences([...current, id]);
  const next = current.filter((item) => item !== id);
  const index = target ? next.indexOf(target) : -1;
  if (index < 0) next.push(id);
  else next.splice(index + (after ? 1 : 0), 0, id);
  return orderedReferences(next);
}

// Pointer dragging also works in the desktop window, where native file dragging can block HTML drag events.
export function bindGalleryDragging(panel, onDrop) {
  const doc = panel.ownerDocument;
  const win = doc.defaultView;
  let drag = null;
  let suppressClick = false;

  function destination(event) {
    const element = doc.elementFromPoint(event.clientX, event.clientY);
    const group = element && element.closest("[data-gallery-group]");
    if (!group || !panel.contains(group)) return null;
    const card = element.closest(".gallery-card");
    let target = null;
    let after = false;
    if (card && group.contains(card)) {
      target = card.dataset.referenceId;
      const rect = card.getBoundingClientRect();
      after = event.clientX > rect.left + rect.width / 2;
    }
    return { group, card: target ? card : null, target, after };
  }

  function clearMarks() {
    panel.querySelectorAll(".drop-target, .drop-before, .drop-after").forEach((node) => {
      node.classList.remove("drop-target", "drop-before", "drop-after");
    });
  }

  function finish(event, cancel = false) {
    if (!drag) return;
    if (event && drag.pointerId !== event.pointerId && !cancel) return;
    const current = drag;
    drag = null;
    win.clearInterval(current.timer);
    doc.removeEventListener("pointermove", move);
    doc.removeEventListener("pointerup", up);
    doc.removeEventListener("pointercancel", cancelDrag);
    doc.removeEventListener("keydown", key);
    clearMarks();
    current.card.classList.remove("dragging");
    if (current.ghost) current.ghost.remove();
    if (!current.active) return;
    suppressClick = true;
    win.setTimeout(() => { suppressClick = false; }, 0);
    if (cancel || !event) return;
    const dest = destination(event);
    if (!dest) return;
    const group = dest.group.dataset.galleryGroup;
    if (group === "all" && current.group === "all") {
      if (dest.target) onDrop(current.id, "reorder", dest.target, dest.after, current.profileId);
      return;
    }
    onDrop(current.id, group, dest.target, dest.after, current.profileId);
  }

  function move(event) {
    if (!drag || event.pointerId !== drag.pointerId) return;
    drag.x = event.clientX;
    drag.y = event.clientY;
    if (!drag.active) {
      if (Math.hypot(event.clientX - drag.startX, event.clientY - drag.startY) < 6) return;
      drag.active = true;
      drag.card.classList.add("dragging");
      const ghost = doc.createElement("div");
      ghost.className = "gallery-drag-ghost";
      const image = drag.card.querySelector("img");
      if (image) {
        const copy = doc.createElement("img");
        copy.src = image.src;
        copy.alt = "";
        ghost.append(copy);
      }
      doc.body.append(ghost);
      drag.ghost = ghost;
      drag.timer = win.setInterval(() => {
        if (!drag) return;
        let delta = 0;
        if (drag.y < 60) delta = -18;
        else if (drag.y > win.innerHeight - 60) delta = 18;
        if (!delta) return;
        let scroller = panel.parentElement;
        while (scroller && scroller !== doc.body) {
          const style = win.getComputedStyle(scroller);
          if (/(auto|scroll)/.test(style.overflowY) && scroller.scrollHeight > scroller.clientHeight) break;
          scroller = scroller.parentElement;
        }
        if (scroller && scroller !== doc.body) scroller.scrollTop += delta;
        else win.scrollBy(0, delta);
      }, 30);
    }
    event.preventDefault();
    drag.ghost.style.left = `${event.clientX + 12}px`;
    drag.ghost.style.top = `${event.clientY + 12}px`;
    clearMarks();
    const dest = destination(event);
    if (dest) {
      dest.group.classList.add("drop-target");
      if (dest.card && (dest.group.dataset.galleryGroup === "reference" || drag.group === "all")) {
        dest.card.classList.add(dest.after ? "drop-after" : "drop-before");
      }
    }
  }

  function up(event) {
    finish(event);
  }

  function cancelDrag(event) {
    if (drag && event.pointerId === drag.pointerId) finish(null, true);
  }

  function key(event) {
    if (event.key === "Escape") finish(null, true);
  }

  panel.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || drag) return;
    const card = event.target.closest(".gallery-card");
    if (!card || card.dataset.draggable !== "true") return;
    if (event.target.closest(".gallery-card-actions")) return;
    const group = card.closest("[data-gallery-group]");
    drag = {
      id: card.dataset.referenceId,
      profileId: card.dataset.profileId,
      group: group.dataset.galleryGroup,
      card,
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      x: event.clientX,
      y: event.clientY,
      active: false,
      ghost: null,
      timer: 0,
    };
    doc.addEventListener("pointermove", move);
    doc.addEventListener("pointerup", up);
    doc.addEventListener("pointercancel", cancelDrag);
    doc.addEventListener("keydown", key);
  });
  panel.addEventListener("dragstart", (event) => {
    if (event.target.closest && event.target.closest(".gallery-card")) event.preventDefault();
  });
  panel.addEventListener("click", (event) => {
    if (suppressClick) {
      event.preventDefault();
      event.stopPropagation();
      suppressClick = false;
    }
  }, true);
}

export async function galleryUploadData(file, doc) {
  if (file.size > 30 * 1024 * 1024) throw new Error("too-large");
  const data = new Uint8Array(await file.arrayBuffer());
  const webp = data.length >= 12
    && String.fromCharCode(...data.slice(0, 4)) === "RIFF"
    && String.fromCharCode(...data.slice(8, 12)) === "WEBP";
  if (!webp) return Array.from(data);
  const win = doc.defaultView;
  const bitmap = await win.createImageBitmap(file);
  try {
    const canvas = doc.createElement("canvas");
    canvas.width = bitmap.width;
    canvas.height = bitmap.height;
    canvas.getContext("2d").drawImage(bitmap, 0, 0);
    const blob = await new Promise((resolve, reject) => {
      canvas.toBlob((value) => value ? resolve(value) : reject(new Error("WebP conversion failed")), "image/png");
    });
    return Array.from(new Uint8Array(await blob.arrayBuffer()));
  } finally {
    bitmap.close();
  }
}

export function referenceNames(report, copy) {
  return report.used.map((photo) => {
    if (photo.id === "avatar") return copy.galleryAvatar;
    const label = String(photo.label || "").split("\n")[0].trim();
    if (label) return label.length > 80 ? `${label.slice(0, 77)}...` : label;
    return String(photo.path).split(/[\\/]/).pop();
  });
}

export function referenceText(report, copy) {
  if (!report) return "";
  if (!report.used.length) {
    return report.missing_projector ? copy.referencesMissingProjector : copy.referencesNone;
  }
  const names = referenceNames(report, copy).map((name, index) => `${index + 1}. ${name}`).join("; ");
  const text = fill(copy.referencesUsedList, { names });
  if (report.used.length < report.total) {
    return fill(copy.referencesLimited, { used: report.used.length, total: report.total, references: text });
  }
  return text;
}

// Unknown IDs are newly added records, already returned newest first by the store.
export function galleryOrder(records, order) {
  const ranks = new Map(order.map((id, rank) => [id, rank]));
  return records.slice().sort((a, b) => (ranks.get(a.id) ?? -1) - (ranks.get(b.id) ?? -1));
}

export function reorderGallery(ids, id, target, after) {
  if (!ids.includes(id) || id === target) return ids;
  const next = ids.filter(value => value !== id);
  const at = next.indexOf(target);
  next.splice(at < 0 ? next.length : at + Number(after), 0, id);
  return next;
}
