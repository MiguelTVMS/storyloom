import { form } from "./form-controls.js";
import { providerName } from "./provider-controls.js";

// Every provider dropdown is built and filled here.
export function providerPicker(id, attrs = {}) {
  return form.select(id, [], { class: "provider-picker", ...attrs });
}

export function createProviderPicker(kit, id, label, onPick) {
  const picker = kit.select(id, label, [], "", onPick);
  picker.classList.add("provider-picker");
  return picker;
}

// `first` is an optional leading choice: { label, disabled }.
export function fillProviderPicker(picker, make, providers, value, locale, first = null) {
  const option = (key, text) => {
    const node = make("option");
    node.value = key;
    node.textContent = text;
    return node;
  };
  const options = providers.map((item) => option(item.id, providerName(item, locale)));
  if (first) {
    const lead = option("", first.label);
    if (first.disabled) lead.disabled = true;
    options.unshift(lead);
  }
  picker.replaceChildren(...options);
  picker.value = providers.some((item) => item.id === value) ? value : "";
  return picker.value;
}
