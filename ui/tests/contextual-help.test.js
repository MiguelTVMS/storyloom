import assert from "node:assert/strict";
import { renderedPage } from "./form-page.js";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { HELP_LANGUAGES, helpHeadings } from "../help.js";
import { setupFieldsFor } from "../link-catalog.js";
import { MODEL_TOOLS, MODEL_TYPES } from "../model-view.js";
import { controlShown, helpColumn, renderSettingsHelp } from "../settings-help.js";
import { MODEL_HELP_CONTROLS, MODEL_HELP_PAGES, SETUP_CONTROLS, createSetupHelp, modelHelpPage, setupHelp } from "../setup-help.js";

const ui = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

function page() {
  const nodes = {};
  const find = (id) => {
    nodes[id] ??= {
      id,
      hidden: false,
      className: "",
      scrollTop: 0,
      attributes: {},
      events: {},
      rect: { top: 0, bottom: 10 },
      setAttribute(name, value) { this.attributes[name] = value; },
      addEventListener(type, handler) { this.events[type] = handler; },
      getBoundingClientRect() { return this.rect; },
      contains(other) {
        for (let at = other; at; at = at.parentElement) if (at === this) return true;
        return false;
      },
    };
    return nodes[id];
  };
  const place = (id, parent, props = {}) => Object.assign(find(id), { parentElement: parent }, props);
  return { find, place };
}

const active = (find, prefix) => /class="settings-help-entry active" data-help-control="([^"]+)"/.exec(find(`${prefix}-list`).innerHTML)?.[1];

describe("contextual help", () => {
  test("covers every Models page and setup control in both languages", () => {
    const html = renderedPage();
    const code = ui("conversation-setup.js") + ui("model-picker.js") + ui("providers.js") + ui("network.js");
    for (const type of MODEL_TYPES) {
      assert.equal(modelHelpPage("model", "setup", type), type);
      for (const [, id] of setupFieldsFor(type)) {
        if (id !== "setup-source") assert.ok(SETUP_CONTROLS.some(([control]) => control === id), id);
      }
    }
    assert.equal(modelHelpPage("model", "file", "audio"), "file");
    for (const tool of MODEL_TOOLS) assert.equal(modelHelpPage(tool, "setup", "audio"), tool);
    for (const [id] of MODEL_HELP_CONTROLS) assert.ok(html.includes(`id="${id}"`) || code.includes(`"${id}"`), id);
    const { find } = page();
    for (const language of HELP_LANGUAGES) {
      const ids = (topic) => helpHeadings(ui(`help/${language}/${topic}.md`)).map((heading) => heading.id);
      for (const name of Object.keys(MODEL_HELP_PAGES)) {
        const help = setupHelp(language, find, name);
        assert.ok(help.title && help.intro, name);
        assert.ok(ids(help.topic).includes(help.section), name);
        assert.ok(help.entries.length > 0, name);
        for (const entry of help.entries) {
          assert.ok(entry.label && entry.text, entry.id);
          assert.ok(ids(entry.topic).includes(entry.section), `${entry.id} ${entry.section}`);
        }
      }
    }
  });

  test("every question mark opens a Help section that exists", () => {
    const html = renderedPage();
    for (const language of HELP_LANGUAGES) {
      for (const [, topic, section] of html.matchAll(/data-help-topic="([^"]+)" data-help-section="([^"]+)"/g)) {
        assert.ok(ui(`help/${language}/${topic}.md`).includes(`{#${section}}`), `${language} ${topic}/${section}`);
      }
    }
  });

  test("follows the control in view", () => {
    const { find, place } = page();
    const stage = find("model-panel");
    const view = place("view", stage, { className: "panel-view", rect: { top: 0, bottom: 100 } });
    const row = place("row", view, { className: "setting sampling" });
    const label = place("label", row);
    place("setup-temperature", row, { rect: { top: 10, bottom: 20 } });
    const slider = place("setup-temperature-slider", row);
    place("setup-top-p", view, { rect: { top: 200, bottom: 210 } });
    const empty = place("empty", view, { className: "setting" });
    for (const [id] of SETUP_CONTROLS) if (!["setup-temperature", "setup-top-p"].includes(id)) find(id).hidden = true;
    for (const id of ["pause-download", "stop-download", "resume-download", "cancel-download"]) find(id).hidden = true;

    const column = helpColumn(find, "setup-help");
    assert.equal(helpColumn(find, "setup-help"), column);
    let changed;
    class Observer {
      constructor(callback) { changed = callback; }
      observe() {}
    }
    column.bind(["model-panel"], Observer);
    column.refresh();
    stage.events.focusin({ target: slider });
    stage.events.scroll({ target: view });

    const help = createSetupHelp(find);
    help.render("en-US", "conversation");
    assert.equal(active(find, "setup-help"), "setup-temperature");
    assert.match(find("setup-help-list").innerHTML, /This slider controls the model creativity\./);
    assert.equal(find("setup-help-link").attributes["data-help-section"], "temperature");

    stage.events.pointerover({ target: find("setup-top-p") });
    assert.equal(active(find, "setup-help"), "setup-top-p");
    stage.events.pointerover({ target: empty });
    stage.events.pointerover({ target: stage });
    assert.equal(active(find, "setup-help"), "setup-top-p");
    stage.events.focusin({ target: slider });
    assert.equal(active(find, "setup-help"), "setup-temperature");
    stage.events.click({ target: find("setup-top-p") });
    stage.events.pointerover({ target: label });
    assert.equal(active(find, "setup-help"), "setup-temperature");

    stage.events.scroll({ target: find("setup-top-p") });
    stage.events.scroll({ target: view });
    assert.equal(active(find, "setup-help"), "setup-temperature");
    find("setup-temperature").rect = { top: -50, bottom: -40 };
    find("setup-top-p").rect = { top: 20, bottom: 30 };
    stage.events.scroll({ target: view });
    assert.equal(active(find, "setup-help"), "setup-top-p");
    assert.equal(find("setup-help-link").attributes["data-help-section"], "top-p");

    find("setup-top-p").hidden = true;
    changed();
    assert.equal(active(find, "setup-help"), "setup-temperature");
    find("setup-temperature").hidden = true;
    changed();
    assert.equal(active(find, "setup-help"), undefined);
    assert.equal(find("setup-help-link").attributes["data-help-section"], "how-to-use");

    find("pause-download").hidden = false;
    changed();
    assert.equal(active(find, "setup-help"), "download-model");
    assert.equal(find("setup-help-link").attributes["data-help-topic"], "downloads");
    assert.equal(find("setup-help-link").attributes["aria-label"], "Open help: Model files");

    help.render("en-US", "hardware");
    help.render("pt-BR");
    assert.equal(active(find, "setup-help"), "hardware");
    assert.equal(find("model-page-help").attributes["data-help-section"], "hardware");
  });

  test("maps repeated settings controls to their help", () => {
    const { find, place } = page();
    const stage = find("settings-stage");
    const style = place("response-style-1", stage);
    const target = place("response-1-long", stage);
    class Observer { observe() {} }
    helpColumn(find, "settings-help").bind(["settings-stage"], Observer);
    find("settings-help").lang = "en-US";
    renderSettingsHelp(find, "responses");
    stage.events.focusin({ target: style });
    assert.equal(active(find, "settings-help"), "response-style-0");
    stage.events.focusin({ target });
    assert.equal(active(find, "settings-help"), "response-0-short");
    assert.equal(controlShown(null, "settings-stage"), false);
  });
});
