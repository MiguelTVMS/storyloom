import { conversationSource } from "./model-view.js";

export function option(make, value, text) {
  const node = make("option");
  node.value = value;
  node.textContent = text;
  return node;
}

export function ownerLabel(model, id, copy) {
  const source = conversationSource(id);
  if (source === "local") return copy.networkThisMachine;
  return model?.spec?.filename || String(id).split(":")[1] || copy.networkMachine;
}

// Groups choices under the computer that has them: this computer, then each paired computer, then providers.
export function machineGroups(items, idOf, models, copy) {
  const known = new Map((models || []).map((model) => [model.spec.id, model]));
  const groups = new Map();
  for (const item of items) {
    const id = String(idOf(item) || "");
    const source = conversationSource(id);
    const [kind, owner] = id.split(":");
    const key = source === "local" ? "local" : `${kind}:${owner}`;
    const rank = source === "local" ? 0 : source === "network" ? 1 : 2;
    if (!groups.has(key)) groups.set(key, { key, rank, label: ownerLabel(known.get(id), id, copy), items: [] });
    groups.get(key).items.push(item);
  }
  return [...groups.values()].sort((a, b) => a.rank - b.rank);
}

export function modelOptions(make, groups, valueOf, textOf) {
  return groups.map((group) => {
    const node = make("optgroup");
    node.label = group.label;
    for (const item of group.items) node.append(option(make, valueOf(item), textOf(item)));
    return node;
  });
}
