import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { describe, test } from "node:test";

import { createAvatarPicker } from "../avatar.js";
import { createPreviewBackend } from "../backend.js";
import { STRINGS } from "../i18n.js";
import { renderedPage } from "./form-page.js";

const read = (path) => readFileSync(new URL(`../${path}`, import.meta.url), "utf8");
const png = [137, 80, 78, 71, 13, 10, 26, 10];

function harness(backend) {
  const nodes = new Map();
  const state = { language: "en-US", profile: { id: "ai-mara" }, saved: [], errors: [], waits: 0, focused: null, fail: null };
  const make = () => ({
    attrs: {}, dataset: {}, listeners: {}, children: [], hidden: false, textContent: "", classList: { add() {} },
    addEventListener(type, fn) { this.listeners[type] = fn; },
    setAttribute(name, value) { this.attrs[name] = value; },
    append(...items) { this.children.push(...items); },
    replaceChildren(...items) { this.children = items; },
    get firstElementChild() { return this.children[0] || null; },
    querySelector() { return this.children.find((child) => child.attrs["aria-pressed"] === "true") || null; },
    focus() { state.focused = this; },
  });
  const get = (id) => {
    if (!nodes.has(id)) nodes.set(id, make());
    return nodes.get(id);
  };
  const dialog = get("avatar-picker");
  dialog.open = false;
  dialog.showModal = () => { dialog.open = true; };
  dialog.close = () => { dialog.open = false; };
  const picker = createAvatarPicker({ getElementById: get, createElement: make }, {
    backend: {
      invoke: async (cmd, args) => {
        if (state.fail === cmd) throw new Error("fixture failure");
        return backend.invoke(cmd, args);
      },
    },
    copy: () => STRINGS[state.language],
    imageSrc: (path) => path,
    status: (text) => state.errors.push(text),
    profile: () => state.profile,
    beforeSave: async () => { state.waits += 1; },
    saved: async (profile) => {
      state.saved.push(profile);
      state.profile = profile;
      if (state.afterSaveFails) throw new Error("refresh failure");
    },
  });
  return { get, dialog, picker, state, grid: get("avatar-picker-grid") };
}

describe("choosing a profile photo from the gallery", () => {
  test("lists only images and saves the chosen one as the avatar", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    const ui = harness(backend);
    for (const record of await backend.invoke("list_gallery", { profile_id: "ai-mara" })) {
      await backend.invoke("delete_gallery_item", { id: record.id });
    }
    await ui.get("profile-avatar-gallery").listeners.click();
    assert.equal(ui.dialog.open, true);
    assert.equal(ui.get("avatar-picker-note").textContent, STRINGS["en-US"].noGalleryPhotos);
    assert.equal(ui.state.focused, ui.get("avatar-picker-close"));
    await ui.picker.open();
    ui.get("avatar-picker-close").listeners.click();
    assert.equal(ui.dialog.open, false);
    ui.picker.close();

    const first = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", name: "one.png", data: [...png, 1] });
    const second = await backend.invoke("upload_gallery_image", { profile_id: "ai-mara", name: "two.png", data: [...png, 2] });
    await backend.invoke("set_gallery_references", { profile_id: "ai-mara", ids: [first.id, second.id] });
    await ui.picker.open();
    assert.equal(ui.grid.children.length, 2);
    assert.equal(ui.state.focused, ui.grid.children[0]);
    assert.equal(ui.get("avatar-picker-note").textContent, STRINGS["en-US"].chooseGalleryPhotoNote);
    const tile = ui.grid.children.find((item) => item.dataset.itemId === second.id);
    assert.equal(tile.attrs["aria-label"], "two.png");
    assert.equal(tile.children[0].src, second.path);
    await Promise.all([tile.onclick(), tile.onclick()]);
    assert.equal(ui.state.waits, 1);
    assert.equal(ui.dialog.open, false);
    assert.equal(ui.state.saved[0].avatar_path, second.path);
    assert.deepEqual(ui.state.saved[0].base_image_ids, [first.id, "avatar"]);

    ui.state.language = "pt-BR";
    await ui.picker.open();
    assert.equal(ui.get("profile-avatar-gallery").attrs["aria-label"], "Escolher da galeria");
    assert.equal(ui.state.focused.dataset.itemId, second.id);
    ui.get("avatar-picker-help").listeners.click();
    assert.equal(ui.dialog.open, false);

    await backend.invoke("delete_gallery_item", { id: second.id });
    const mara = (await backend.invoke("list_profiles")).find((profile) => profile.id === "ai-mara");
    assert.equal(mara.avatar_path, null);
    assert.deepEqual(mara.base_image_ids, [first.id]);
  });

  test("skips other media and reports failures", async () => {
    const records = [{ id: "clip", kind: "video", path: "clip.mp4" }, { id: "photo", kind: "image", path: "photo.png" }];
    let during;
    const ui = harness({
      invoke: async (cmd) => {
        during?.();
        return cmd === "list_gallery" ? records : { id: "ai-mara", avatar_path: "photo.png" };
      },
    });
    ui.state.fail = "list_gallery";
    await ui.picker.open();
    assert.match(ui.state.errors[0], /fixture failure/);
    ui.state.fail = null;
    during = () => { ui.state.profile = null; };
    await ui.picker.open();
    assert.equal(ui.dialog.open, false);
    await ui.picker.open();
    assert.equal(ui.dialog.open, false);
    during = null;
    ui.state.profile = { id: "ai-mara" };
    await ui.picker.open();
    assert.equal(ui.grid.children.length, 1);
    ui.state.fail = "set_profile_avatar_from_gallery";
    await ui.grid.children[0].onclick();
    assert.equal(ui.dialog.open, true);
    assert.match(ui.get("avatar-picker-note").textContent, /fixture failure/);
    ui.state.fail = null;
    ui.state.afterSaveFails = true;
    await ui.grid.children[0].onclick();
    assert.match(ui.state.errors[1], /refresh failure/);
  });

  test("the preview backend only accepts the profile's own images", async () => {
    const backend = createPreviewBackend({ delayMs: 0 });
    await assert.rejects(backend.invoke("set_profile_avatar_from_gallery", { profile_id: "gone", gallery_id: "x" }));
    await assert.rejects(backend.invoke("set_profile_avatar_from_gallery", { profile_id: "ai-mara", gallery_id: "x" }));
    const other = await backend.invoke("save_profile", { draft: { kind: "user", name: "Lia" } });
    const mine = await backend.invoke("upload_gallery_image", { profile_id: other.id, name: "a.png", data: png });
    await assert.rejects(backend.invoke("set_profile_avatar_from_gallery", { profile_id: "ai-mara", gallery_id: mine.id }));
    const saved = await backend.invoke("set_profile_avatar_from_gallery", { profile_id: other.id, gallery_id: mine.id });
    assert.equal(saved.avatar_path, mine.path);
    assert.deepEqual(saved.base_image_ids, []);
  });

  test("the control sits beside upload and links to Help", () => {
    const html = renderedPage();
    assert.match(html, /id="profile-avatar-button"[^>]*><svg[\s\S]*?<\/svg><\/button><button id="profile-avatar-gallery"[^>]*aria-label="Choose from gallery"/);
    for (const id of ["avatar-picker", "avatar-picker-title", "avatar-picker-help", "avatar-picker-close", "avatar-picker-note", "avatar-picker-grid"]) {
      assert.ok(html.includes(`id="${id}"`), id);
    }
    assert.match(html, /id="avatar-picker-help"[^>]*data-help-section="profile-photo"/);
    for (const language of ["en-US", "pt-BR"]) {
      assert.match(read(`help/${language}/profiles.md`), /\{#profile-photo\}[\s\S]*set_profile_avatar_from_gallery/);
    }
    const app = read("app.js");
    assert.match(app, /createAvatarPicker\(document/);
    assert.match(app, /\$\("profile-avatar-gallery"\)\.hidden = !profile/);
    assert.match(app, /baseImageIds = \[\.\.\.\(profile\.base_image_ids \|\| \[\]\)\]/);
  });
});
