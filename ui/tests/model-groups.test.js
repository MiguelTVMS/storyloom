import assert from "node:assert/strict";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import { stringsFor } from "../i18n.js";
import { machineGroups, ownerLabel } from "../model-groups.js";
import { createSpeechChoice, fillModelMenu, modelMenu } from "../model-picker.js";

class Node {
  constructor(tag) { Object.assign(this, { tag, children: [], listeners: {}, textContent: "", value: "" }); }
  append(child) { this.children.push(child); }
  replaceChildren(...children) { this.children = children; }
  addEventListener(name, listener) { this.listeners[name] = listener; }
}
const make = (tag) => new Node(tag);
const model = (id, filename = "") => ({ spec: { id, name: id, filename }, installed: true });

describe("models grouped by computer", () => {
  test("lists this computer, then each paired computer, then providers", () => {
    const en = stringsFor("en-US", "en-US");
    const models = [model("api:venice:a", "Venice"), model("remote:studio:b", "Studio"), model("talker"), model("remote:den:c", "Den"), model("remote:studio:d", "Studio")];
    const groups = machineGroups(models, (item) => item.spec.id, models, en);
    assert.deepEqual(groups.map((group) => group.label), ["This computer", "Studio", "Den", "Venice"]);
    assert.equal(groups[1].items.length, 2);
    assert.equal(ownerLabel(null, "remote:den:c", en), "den");
    assert.equal(ownerLabel(null, "remote::c", en), en.networkMachine);
    assert.equal(machineGroups([""], (id) => id, null, en)[0].label, en.networkThisMachine);
    const select = make("select");
    select.value = "remote:den:c";
    fillModelMenu(select, make, modelMenu(models, en, (item) => item.spec.name), select.value);
    assert.equal(select.value, "remote:den:c");
    assert.equal(select.children[1].tag, "optgroup");
    assert.equal(select.children[1].label, "Studio");
    fillModelMenu(select, make, modelMenu([], en, (item) => item.spec.name), "");
    fillModelMenu(select, make, modelMenu(models, stringsFor("pt-BR", "pt-BR"), (item) => item.spec.name), "talker");
    assert.deepEqual(select.children.slice(0, 2).map((child) => child.label), ["Este computador", "Studio"]);
  });

  test("chooses which computer transcribes speech", async () => {
    const backend = createPreviewBackend();
    const act = (request) => backend.invoke("network_action", { request });
    await act({ action: "enable", enabled: true });
    await act({ action: "allow", id: "studio" });
    const view = await act({ action: "confirm", id: "studio" });
    let plan = { engine: "os" };
    let fail = "";
    const errors = [];
    const en = stringsFor("en-US", "en-US");
    const select = make("select");
    const note = make("span");
    const choice = createSpeechChoice({
      select, note, make, copy: () => en, onError: (err) => errors.push(err),
      backend: { invoke: (cmd, args) => {
        if (fail === cmd) return Promise.reject(cmd === "speech_plan" ? "down" : new Error("refused"));
        return cmd === "speech_plan" ? Promise.resolve(plan) : backend.invoke(cmd, args);
      } },
    });
    choice.render();
    assert.equal(select.children[0].children[0].textContent, en.speechOwnEngine);
    await choice.show(view);
    await choice.show(view);
    assert.deepEqual(select.children.map((group) => group.label), ["This computer", "Studio"]);
    assert.equal(select.children[0].children[0].textContent, en.speechSystemEngine);
    assert.equal(select.children[1].children[0].textContent, `Studio · ${en.speechOwnEngine}`);
    assert.equal(note.textContent, en.speechModelNote);
    plan = { engine: "remote", os_available: false, model_name: "Nano" };
    select.value = "remote:studio:speech";
    await select.listeners.change();
    assert.equal(select.value, "remote:studio:speech");
    assert.equal(select.children[0].children[0].textContent, "Nano");
    const away = await act({ action: "enable", enabled: false });
    await choice.show(away);
    assert.equal(select.children[1].label, "Studio (unavailable)");
    assert.match(note.textContent, /Studio is unavailable/);
    await choice.show({ speech_machine: "gone", routes: [{ kind: "speech", machine: "gone", available: false }], allowed: [{ id: "den", name: "Den" }] });
    assert.equal(select.children.length, 1);
    assert.match(note.textContent, /gone is unavailable/);
    await choice.show(view);
    fail = "network_action";
    select.value = "remote:studio:speech";
    await select.listeners.change();
    assert.equal(select.value, "");
    assert.deepEqual(errors, ["refused"]);
    fail = "speech_plan";
    await choice.show({ ...view, speech_machine: "other" });
    select.value = "";
    await select.listeners.change();
    assert.equal(select.value, "");
    assert.equal(select.children[0].children[0].textContent, en.speechOwnEngine);
    plan = { engine: "remote", os_available: true };
    fail = "";
    await choice.show(view);
    assert.equal(select.children[0].children[0].textContent, en.speechSystemEngine);
  });
});
