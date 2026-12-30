import { controlKit, form } from "./form-controls.js";

const { action, actions, box, field, heading, input, note, select, textarea } = form;

const stored = (id) => input(id, { type: "hidden" });

// A field with its buttons beside it.
const inline = (control, buttons) => box(undefined, "field-actions", [control, buttons]);

function entries({ id, title, empty, list, label, draft, save, saveLabel }) {
  return box(id, "section", [
    heading(`${id}-heading`, title, null, { tag: "h3", className: "section-title" }),
    note(empty[0], empty[1]),
    box(list, "stack"),
    inline(field(undefined, label, textarea(draft, 2)), actions([action(save, saveLabel)])),
    stored(`${draft}-id`),
  ], { "aria-labelledby": `${id}-heading` }, "section");
}

export const MEMORY_FORM = [
  stored("bank-id"),
  box("bank-name-field", "field-actions", [
    field(undefined, "bankName", input("bank-name")),
    actions([action("save-bank-name", "saveBankName", "primary icon-button"), action("cancel-bank-name", "cancel")], "bank-name-actions"),
  ], { hidden: true }),
  box(undefined, "card stack", [
    inline(field(undefined, "useOnProfile", select("bank-profile")), actions([action("switch-bank", "switchBank"), action("detach-bank", "detachBank", "icon-button quiet")])),
    note("bank-profiles"),
  ]),
  entries({
    id: "bank-facts", title: "bankFacts", empty: ["empty-bank-facts", "emptyBankFacts"], list: "bank-fact-list",
    label: "bankFact", draft: "bank-fact", save: "save-bank-fact", saveLabel: "addFact",
  }),
  entries({
    id: "bank-summaries", title: "bankSummaries", empty: ["empty-bank-summaries", "emptyBankSummaries"], list: "bank-summary-list",
    label: "bankSummary", draft: "bank-summary", save: "save-bank-summary", saveLabel: "addSummary",
  }),
];

// One saved fact or summary with its edit and delete buttons.
export function memoryItem(document, copy, { kind, id, text, onEdit, onDelete }) {
  const kit = controlKit(document);
  const buttons = [];
  if (onEdit) buttons.push(kit.button(`edit-bank-${kind}-${id}`, "edit", copy.edit, onEdit));
  buttons.push(kit.button(`delete-bank-${kind}-${id}`, "delete", copy.delete, onDelete));
  return kit.element("div", { className: "memory-item" }, [
    kit.element("p", { className: "memory-text", textContent: text }),
    kit.element("div", { className: "memory-actions" }, buttons),
  ]);
}
