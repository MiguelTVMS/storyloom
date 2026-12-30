import { form } from "./form-controls.js";
import { providerPicker } from "./provider-picker.js";

const { action, actions, box, card, check, group, help, input, literal, node, note, number, option, rows, select, setting, status } = form;

const runtime = (name, label) => setting({
  label, tag: "div",
  control: [select(`runtime-${name}`), action(`runtime-${name}-action`, undefined, "icon-button", { hidden: true })],
});
const local = (id, label, control, options = {}) => setting({ label, labelId: `${id}-label`, control, ...options });

export const PROVIDER_FORM = [
  card(undefined, "registeredProviders", [
    note("provider-empty", "noProvidersYet", { hidden: true }),
    box("provider-list", "provider-list", [], { role: "list", "aria-labelledby": "provider-list-heading" }),
    rows(undefined, setting({
      icon: "plus", label: "addProvider", labelId: "provider-add-label", noteId: "provider-add-note", noteHidden: true, tag: "div",
      control: [
        providerPicker("provider-add", { "aria-describedby": "provider-add-note" }),
        action("provider-add-button", "addProvider", "icon-button primary"),
      ],
    }), { wide: true }),
    status("provider-status"),
  ], { headingId: "provider-list-heading", headingTag: "h3", help: help("models", "providers") }),
  box("provider-detail", "provider-detail", [
    box(undefined, "group-top", [
      node("h3", { id: "provider-name", class: "section-title" }),
      actions([
        action("provider-search", "searchThisProvider"),
        action("provider-remove", "removeProvider", "icon-button quiet danger"),
      ]),
    ]),
    group("provider-settings-group", "providerSettingsHeading", rows("provider-settings", [], { wide: true }), {
      headingId: "provider-settings-heading", help: help("models", "provider-settings"),
    }),
    group("provider-auth-group", "providerAuthHeading", rows("provider-auth", [], { wide: true }), { headingId: "provider-auth-heading", hidden: true }),
    box("local-provider", "local-provider", [
      group("local-runtime", "runtimeHeading", [
        note("runtime-note", "runtimeNote"),
        status("local-runners"),
        rows(undefined, [
          setting({
            icon: "models", label: "device",
            control: select("device", [option("auto", "deviceAuto"), literal("cpu", "CPU"), literal("gpu", "GPU")]),
          }),
          runtime("gguf", "runtimeGguf"),
          runtime("mlx", "runtimeMlx"),
          runtime("vision", "runtimeVision"),
          runtime("image", "runtimeImage"),
          runtime("audio", "runtimeAudio"),
        ]),
      ], { headingId: "runtime-heading", help: help("settings", "runtime") }),
      group("local-defaults", "localDefaultsHeading", rows(undefined, [
        local("default-memory", "memoryLimit", number("default-memory")),
        local("default-speculative", "speculativeDecoding", check("default-speculative"), { kind: "check" }),
        local("default-draft", "draftModel", input("default-draft")),
        local("autofit", "autofitMinContext", number("autofit-min-context"), { note: "autofitNote", noteId: "autofit-note" }),
        local("omlx-cache", "omlxCache", number("omlx-prompt-cache"), { note: "omlxCacheNote", noteId: "omlx-cache-note" }),
        local("guardrails", "guardrails", select("guardrails", [
          option("off", "guardrailOff"),
          option("relaxed", "guardrailRelaxed"),
          option("balanced", "guardrailBalanced"),
          option("strict", "guardrailStrict"),
          option("custom", "guardrailCustom"),
        ])),
        local("guardrail-memory", "guardrailMemory", number("guardrail-memory")),
      ]), { help: help("settings", "local-defaults") }),
    ], { hidden: true }),
    group("network-provider", "networkTitle", [
      rows(undefined, setting({
        icon: "hardware", label: "networkSharing", labelId: "network-sharing-label", note: "networkSharingNote", noteId: "network-sharing-note",
        kind: "check", control: check("network-switch"),
      })),
      box("network-panel", "stack network-panel"),
    ], { headingId: "network-heading", help: help("settings", "local-network"), hidden: true }),
  ], { "aria-labelledby": "provider-name", hidden: true }, "section"),
];
