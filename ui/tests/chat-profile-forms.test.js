import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { CONVERSATION_ROWS, messageEditor } from "../chat-forms.js";
import { controlKit } from "../form-controls.js";
import { STRINGS, translateMarkup } from "../i18n.js";
import { memoryItem } from "../memory-forms.js";
import { formPage, renderedPage } from "./form-page.js";

const en = STRINGS["en-US"];
const pt = STRINGS["pt-BR"];
const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");

describe("chat and profile forms", () => {
  test("builds every form with the shared kit and keeps its ids", () => {
    const { get, hosts } = formPage();
    const html = read("index.html");
    for (const id of ["start-user", "start-ai", "start-chat", "cancel-chat", "chat-search", "chat-name", "rename-chat", "chat-conversation", "video-rule", "history-search", "search-history", "profile-name", "profile-kind", "profile-kind-note", "gallery-prompt", "gallery-count", "profile-bank", "chat-message", "send-chat", "stop", "profile-avatar", "gallery-upload-input"]) {
      assert.ok(get(id), id);
      assert.ok(!html.includes(`id="${id}"`), id);
    }
    assert.equal(get("user-profile-label").textContent, en.userProfile);
    assert.equal(get("ai-profile-label").textContent, en.aiProfile);
    assert.equal(get("profile-age-label").textContent, en.age);
    assert.equal(get("profile-examples").rows, 10);
    assert.equal(get("profile-name").spellcheck, true);
    assert.equal(get("profile-art-style").placeholder, en.artStyleDefault);
    assert.equal(get("profile-kind").value, "user");
    assert.equal(get("profile-kind-note").hidden, true);
    assert.equal(get("gallery-count").children.length, 8);
    assert.equal(get("gallery-count").value, "1");
    assert.equal(get("chat-media").getAttribute("aria-describedby"), "video-rule");
    assert.equal(get("chat-conversation").getAttribute("aria-labelledby"), "chat-conversation-label");
    assert.equal(hosts["memory-panel"].children[0].className, "field");
    for (const prefix of ["chat", "persona"]) {
      for (const { name, options } of CONVERSATION_ROWS) {
        assert.deepEqual(get(`${prefix}-${name}`).children.map((option) => option.value), options.map(([value]) => value));
      }
    }
    assert.match(read("app.js"), /mountChatForms\(document, t\(\), \{[\s\S]*mountProfileForms\(document, t\(\), \{/);
  });

  test("follows a language change", () => {
    const { get, nodes } = formPage();
    const document = { querySelectorAll: (selector) => nodes.filter((node) => node.getAttribute(selector.slice(1, -1)) !== null) };
    translateMarkup(document, "pt-BR");
    assert.equal(get("profile-age-label").textContent, pt.age);
    assert.equal(get("profile-age").getAttribute("aria-label"), pt.age);
    assert.equal(get("chat-search").placeholder, pt.searchChats);
    assert.equal(get("chat-style").children[0].textContent, pt.inheritSetting);
    assert.equal(get("start-chat").textContent, pt.startChat);
    assert.equal(get("video-rule").textContent, pt.videoRule);
    assert.equal(get("chat-message").placeholder, pt.message);
    assert.equal(get("send-chat").getAttribute("aria-label"), pt.send);
  });

  test("hands form actions to the app", () => {
    const calls = [];
    const { get, nodes } = formPage({
      searchChats: (query) => calls.push(["chats", query]),
      renameChat: () => calls.push("rename"),
      searchHistory: () => calls.push("history"),
      changeKind: (kind) => calls.push(["kind", kind]),
    });
    get("chat-search").value = "mara";
    get("chat-search").fire("input");
    get("chat-name").fire("keydown", { key: "Enter" });
    get("rename-chat").click();
    get("history-search").fire("input");
    get("history-search").fire("change");
    get("search-history").click();
    get("profile-kind").value = "ai";
    get("profile-kind").fire("change");
    get("profile-name").fire("input");
    get("chat-style").fire("change");
    get("gallery-count").fire("change");
    assert.deepEqual(calls, [["chats", "mara"], "rename", "rename", "history", "history", "history", ["kind", "ai"]]);

    const helps = nodes.filter((node) => node.classList.contains("help-link"));
    assert.deepEqual(helps.map((node) => `${node.dataset.helpTopic}/${node.dataset.helpSection}`), ["chats/chat-settings", "gallery/image-count"]);
    helps.forEach((node) => node.click());
    const row = nodes.find((node) => node.className === "setting" && node.children[2] === get("chat-style"));
    row.children[1].click();
    assert.equal(get("chat-style").focused, true);

    const quiet = formPage();
    quiet.get("rename-chat").click();
    quiet.get("history-search").fire("change");
    quiet.get("profile-kind").fire("change");
  });

  test("edits a message with the same editor in chats and the assistant", () => {
    const { get } = formPage();
    const Node = get("chat-name").constructor;
    const calls = [];
    const editor = messageEditor({ createElement: (tag) => new Node(tag) }, en, {
      text: "Hello",
      ids: { text: "edit-message-text", save: "save-edit", cancel: "cancel-edit" },
      onSave: (text) => calls.push(text),
      onCancel: () => calls.push("cancel"),
    });
    const [area, actions] = editor.children;
    assert.equal(editor.className, "message-edit");
    assert.equal(area.id, "edit-message-text");
    assert.equal(area.getAttribute("aria-label"), en.edit);
    area.value = "Hi";
    actions.children.forEach((button) => button.click());
    assert.deepEqual(actions.children.map((button) => button.id), ["save-edit", "cancel-edit"]);
    assert.deepEqual(calls, ["Hi", "cancel"]);
    assert.match(read("app.js"), /messageEditor\(document, copy/);
    assert.match(read("assistant-view.js"), /messageEditor\(doc, copy/);
  });

  test("shares one composer between chats and the assistant", () => {
    const calls = [];
    const { get } = formPage({
      send: () => calls.push("send"),
      reply: () => calls.push("reply"),
      requestImage: () => calls.push("image"),
      stop: () => calls.push("stop"),
    });
    assert.deepEqual(get("composer-box").children.map((node) => node.id), ["request-image", "chat-message", "speech-chat", "reply-chat", "stop", "send-chat"]);
    assert.equal(get("reply-chat").hidden, true);
    assert.equal(get("stop").hidden, true);
    assert.equal(get("chat-activity").hidden, true);
    const input = get("chat-message");
    const key = (event) => input.fire("keydown", { key: "Enter", preventDefault() {}, ...event });
    key({ shiftKey: true });
    key({ isComposing: true });
    key({ key: "a" });
    key({});
    input.scrollHeight = 400;
    input.fire("input");
    assert.equal(input.style.height, "180px");
    ["send-chat", "reply-chat", "request-image", "stop", "speech-chat"].forEach((id) => get(id).click());
    assert.deepEqual(calls, ["send", "send", "reply", "image", "stop"]);

    const Node = input.constructor;
    const kit = controlKit({ createElement: (tag) => new Node(tag) });
    const ids = { activity: "a", activityLabel: "al", box: "b", input: "i", speech: "s", stop: "x", send: "go", hint: "h" };
    const composer = kit.composer(en, { ids, textSend: true, onSend() {}, onStop() {} });
    composer.showActivity({ phase: "thinking", text: "Thinking" });
    assert.equal(composer.activity.hidden, false);
    assert.equal(composer.activity.dataset.phase, "thinking");
    composer.showActivity({ phase: "", text: "" });
    assert.equal(composer.activity.hidden, true);
    composer.translate(pt);
    assert.equal(composer.send.textContent, pt.send);
    assert.equal(composer.hint.textContent, pt.composerHint);
    assert.equal(composer.stop.getAttribute("aria-label"), pt.stop);
    assert.match(read("assistant-view.js"), /kit\.composer\(/);
    assert.match(read("app.js"), /setIconButton\(\$\("stop"\), "stop", copy\.stop\)/);
  });

  test("opens both image pickers from a shared button", () => {
    const { get } = formPage();
    for (const [button, input] of [["profile-avatar-button", "profile-avatar"], ["gallery-upload", "gallery-upload-input"]]) {
      let opened = 0;
      get(input).addEventListener("click", () => { opened += 1; });
      get(button).click();
      assert.equal(opened, 1);
      assert.equal(get(input).hidden, true);
    }
    get("profile-avatar-gallery").click();
    assert.equal(get("gallery-upload").disabled, true);
    assert.equal(get("gallery-upload-input").multiple, true);
    const Node = get("profile-avatar").constructor;
    const picker = controlKit({ createElement: (tag) => new Node(tag) }).filePicker("file", "open", en.uploadPhoto, { accept: "image/*", nameId: "file-name" });
    picker.input.files = [{ name: "mara.png" }];
    picker.translate(pt.uploadPhoto, pt.noFile);
    assert.equal(picker.name.textContent, "mara.png");
    assert.equal(picker.name.title, "mara.png");
    assert.equal(picker.button.getAttribute("aria-label"), pt.uploadPhoto);
  });

  test("builds the memory form and its saved entries", () => {
    const page = renderedPage();
    const html = read("index.html");
    for (const id of ["bank-id", "bank-name-field", "bank-name", "bank-name-actions", "save-bank-name", "cancel-bank-name", "bank-profile", "switch-bank", "detach-bank", "bank-profiles", "bank-facts", "bank-facts-heading", "empty-bank-facts", "bank-fact-list", "bank-fact", "bank-fact-id", "save-bank-fact", "bank-summaries", "bank-summary-list", "bank-summary", "bank-summary-id", "save-bank-summary"]) {
      assert.ok(page.includes(`id="${id}"`), id);
      assert.ok(!html.includes(`id="${id}"`), id);
    }
    assert.match(page, /id="bank-name-field" class="field-actions" hidden/);
    const Node = formPage().get("chat-name").constructor;
    const document = { createElement: (tag) => new Node(tag) };
    const calls = [];
    const item = memoryItem(document, en, { kind: "fact", id: "f1", text: "Lantern", onEdit: () => calls.push("edit"), onDelete: () => calls.push("delete") });
    assert.equal(item.className, "memory-item");
    assert.equal(item.children[0].textContent, "Lantern");
    assert.deepEqual(item.children[1].children.map((button) => button.id), ["edit-bank-fact-f1", "delete-bank-fact-f1"]);
    item.children[1].children.forEach((button) => button.click());
    assert.deepEqual(calls, ["edit", "delete"]);
    const locked = memoryItem(document, en, { kind: "fact", id: "f2", text: "Wall", onEdit: false, onDelete() {} });
    assert.deepEqual(locked.children[1].children.map((button) => button.id), ["delete-bank-fact-f2"]);
  });

  test("drops leftover controls and styles", () => {
    const page = renderedPage();
    for (const id of ["chat-stream", "profile-setup", "profile-avatar-label"]) assert.ok(!page.includes(`id="${id}"`), id);
    const css = read("styles.css");
    for (const name of [".delete-chat-confirm", ".memory-form", ".tinted", ".button", ".profile-photo-actions", "#assistant-stop", "#nav-assistant"]) assert.ok(!css.includes(name), name);
  });
});
