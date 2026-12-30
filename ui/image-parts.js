import { fill } from "./i18n.js";
import { controlKit } from "./form-controls.js";

export const PART_AUTO = "auto:";
export const PART_TYPED = "typed:";

export function partFileName(path) {
  return String(path || "").split(/[\\/]/).pop();
}

export function partStatus(part) {
  return part.status || (part.present ? "present" : "missing");
}

export function partStatusText(status, copy) {
  if (status === "present") return copy.imagePartPresent;
  if (status === "incomplete") return copy.imagePartIncompleteFile;
  if (status === "unsupported") return copy.imagePartUnsupported;
  return copy.imagePartMissing;
}

function savedChoice(part) {
  return part.chosen && part.path ? part.path : "";
}

/** Keeps part choices made on the setup page until Save setup. */
export function createPartDrafts(backend) {
  const drafts = new Map();
  const of = (modelId) => drafts.get(modelId) || {};
  return {
    get(modelId, role) {
      return of(modelId)[role];
    },
    set(modelId, part, path) {
      const next = { ...of(modelId) };
      if (path === savedChoice(part)) delete next[part.role];
      else next[part.role] = path;
      if (Object.keys(next).length) drafts.set(modelId, next);
      else drafts.delete(modelId);
    },
    drop(modelId, role) {
      const next = { ...of(modelId) };
      delete next[role];
      if (Object.keys(next).length) drafts.set(modelId, next);
      else drafts.delete(modelId);
    },
    clear() {
      drafts.clear();
    },
    async save(modelId) {
      const parts = drafts.get(modelId);
      if (!parts) return false;
      await backend.invoke("use_image_parts", { model_id: modelId, parts: { ...parts } });
      drafts.delete(modelId);
      return true;
    },
  };
}

/** The part as it looks after a pending choice. */
export function shownPart(part, draft) {
  if (draft === undefined) return part;
  const path = draft || part.automatic || null;
  return {
    ...part,
    path,
    present: Boolean(path),
    status: path ? "present" : "missing",
    chosen: Boolean(draft),
    pending: true,
  };
}

export function partMenu(part, copy, size) {
  const auto = part.automatic
    ? fill(copy.imagePartAutomaticFile, { file: partFileName(part.automatic) })
    : copy.imagePartNoAutomaticFound;
  const items = [{ value: PART_AUTO, label: auto }];
  const choices = part.choices || [];
  const names = choices.map((choice) => choice.name || partFileName(choice.path));
  choices.forEach((choice, index) => {
    const folder = String(choice.path).split(/[\\/]/).at(-2);
    const name = names.indexOf(names[index]) === names.lastIndexOf(names[index]) || !folder
      ? names[index]
      : `${folder}/${names[index]}`;
    items.push({ value: choice.path, label: `${name} · ${size(choice.size_bytes || 0)}` });
  });
  const chosen = savedChoice(part);
  if (chosen && !choices.some((choice) => choice.path === chosen)) {
    items.push({ value: chosen, label: partFileName(chosen) });
  }
  items.push({ value: PART_TYPED, label: copy.imagePartTypePath });
  return { items, value: chosen || PART_AUTO };
}

/**
 * Builds one image model part row.
 * ctx: doc, backend, copy, label(role), size(bytes), status(text), drafts (or null to save at once),
 *      saved(), search(part), download(part, option), searchable(part)
 */
export function createPartRow(modelId, original, ctx) {
  const { doc, backend, copy } = ctx;
  const kit = controlKit(doc);
  const make = (tag, className, textContent = "") => kit.element(tag, { className, textContent });
  const iconButton = (icon, text, onClick) => kit.button("", icon, text, onClick);
  const row = kit.row("", "", "", [], "setting image-part");
  row.dataset.modelId = modelId;
  row.dataset.partRole = original.role;
  const label = ctx.label(original.role);
  const named = (action) => `${action}: ${label}`;

  const text = row.children[0];
  const name = text.children[0];
  const path = make("span", "note image-part-path");
  const pending = make("span", "note image-part-pending", copy.imagePartPending);
  text.append(path, pending);

  const show = (shownPath, status, isPending) => {
    name.textContent = `${label}: ${partStatusText(status, copy)}`;
    path.textContent = shownPath || "";
    path.hidden = !shownPath;
    pending.hidden = !isPending;
    row.dataset.partStatus = status;
  };
  const current = () => shownPart(original, ctx.drafts?.get(modelId, original.role));
  const refreshStatus = () => {
    const part = current();
    show(part.path, partStatus(part), Boolean(part.pending));
  };
  refreshStatus();
  if (original.role === "model") return row;

  const controls = make("div", "image-part-controls");
  const select = kit.select("", named(copy.imagePartChoose), [], "", (value) => {
    if (value === PART_TYPED) {
      openTyped();
      return undefined;
    }
    const wanted = value === PART_AUTO ? "" : value;
    return guard(() => choose(wanted));
  });
  select.className = "image-part-select";
  const typed = make("div", "image-part-typed");
  typed.hidden = true;
  const input = kit.input("", named(copy.imagePartPath), "", null, { placeholder: copy.imagePartPath, submit: () => useFile.click() });

  let busy = false;
  const guard = async (work) => {
    if (busy) return;
    busy = true;
    try {
      await work();
    } catch (err) {
      ctx.status(String(err?.message || err));
    } finally {
      busy = false;
    }
  };

  const choose = async (wanted) => {
    let next = String(wanted || "").trim().replace(/^"(.*)"$/, "$1").trim();
    if (next) {
      const check = await backend.invoke("check_image_part", { path: next });
      next = check.path || next;
      if (check.status !== "present") {
        typed.hidden = false;
        input.value = next;
        refresh();
        show(next, check.status, false);
        ctx.status(`${partStatusText(check.status, copy)}: ${next}`);
        return;
      }
    }
    typed.hidden = true;
    if (ctx.drafts) {
      ctx.drafts.set(modelId, original, next);
      refresh();
    } else {
      await backend.invoke("use_image_part", { model_id: modelId, role: original.role, path: next });
      ctx.saved();
    }
    ctx.status("");
  };

  const openTyped = () => {
    typed.hidden = false;
    input.value = current().path || "";
    refresh();
    input.focus();
  };

  const browse = iconButton("folder", named(copy.imagePartBrowse), () => guard(async () => {
    let picked;
    try {
      picked = await backend.invoke("pick_image_part");
    } catch (_err) {
      openTyped();
      return;
    }
    if (picked) await choose(picked);
  }));
  const reset = iconButton("rollback", named(copy.imagePartUseAutomatic), () => guard(() => choose("")));
  const useFile = iconButton("check", named(copy.imagePartUseFile), () => {
    if (input.value.trim()) return guard(() => choose(input.value));
    return undefined;
  });
  function refresh() {
    const part = current();
    const menu = partMenu(part, copy, ctx.size);
    select.replaceChildren(...menu.items.map((item) => kit.option(item.value, item.label)));
    select.value = menu.value;
    reset.hidden = !part.chosen;
    refreshStatus();
  }
  refresh();

  controls.append(select, browse, reset);
  typed.append(input, useFile);
  row.append(controls, typed);
  if (original.present) return row;

  const matches = make("div", "image-part-matches");
  const showOptions = (options) => {
    matches.replaceChildren(...options.map((option) => kit.textButton(
      "",
      fill(copy.imagePartConfirmFile, { file: option.label, size: ctx.size(option.size_bytes) }),
      () => guard(() => ctx.download(original, option)),
    )));
  };
  showOptions(original.options || []);
  if (ctx.searchable(original)) {
    controls.append(iconButton("search", named(copy.imagePartSearch), () => guard(async () => {
      ctx.status(copy.imagePartSearching);
      const options = await ctx.search(original);
      showOptions(options);
      ctx.status(options.length ? "" : copy.imagePartNone);
    })));
  }
  row.append(matches);
  return row;
}
