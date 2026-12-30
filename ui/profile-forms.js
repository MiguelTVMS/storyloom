import { CONVERSATION_ROWS, formBuilder } from "./chat-forms.js";
import { MAX_GALLERY_IMAGES } from "./gallery.js";
import { TRAITS } from "./profile-traits.js";

// Each entry is a field, or a list of fields that share a two-column row.
// A field is [id, label key, textarea rows].
export const PROFILE_FORMS = {
  physical: [
    TRAITS.map(({ id, label }) => [id, label]),
    ["profile-features", "features", 5],
  ],
  personality: [
    ["profile-description", "description", 3],
    [["profile-tone", "tone"], ["profile-relationship", "relationship"]],
    ["profile-story", "story", 5],
    ["profile-limits", "limits", 3],
  ],
  writing: [
    ["profile-style", "style"],
    ["profile-examples", "examples", 10],
  ],
};

const GALLERY_TYPES = "image/png,image/jpeg,image/gif,image/bmp,image/webp,audio/wav,audio/mpeg,audio/flac,audio/ogg,audio/mp4,video/mp4,video/webm";

export function mountProfileForms(document, copy, hooks = {}) {
  const form = formBuilder(document, copy);
  const { kit } = form;

  function detail([id, key, lines]) {
    if (lines) return form.field(key, form.textarea(id, lines));
    const control = form.input(id, key);
    control.spellcheck = true;
    return form.field(key, control);
  }

  const photo = kit.filePicker("profile-avatar", "profile-avatar-button", copy.uploadPhoto, { accept: "image/*", nameId: "profile-avatar-name" });
  photo.translate(copy.uploadPhoto, copy.noFile);
  const choose = kit.button("profile-avatar-gallery", "image", copy.chooseGalleryPhoto, () => {});
  choose.setAttribute("aria-haspopup", "dialog");
  choose.hidden = true;
  form.mount("profile-photo", [photo.input, kit.element("div", { className: "file-picker" }, [photo.button, choose]), photo.name]);

  const kind = form.select("profile-kind", "profileKind", [["user", "userKind"], ["ai", "aiKind"]], hooks.changeKind);
  kind.setAttribute("aria-describedby", "profile-kind-note");
  form.mount("profile-identity", [
    detail(["profile-name", "profileName"]),
    detail(["profile-handle", "handle"]),
    form.field("profileKind", kind),
    form.hint("profile-kind-note", "kindLocked", { hidden: true }),
  ]);

  for (const [tab, entries] of Object.entries(PROFILE_FORMS)) {
    form.mount(`profile-${tab}`, entries.map((entry) => (
      Array.isArray(entry[0]) ? kit.element("div", { className: "field-row" }, entry.map(detail)) : detail(entry)
    )));
  }

  const gallery = kit.filePicker("gallery-upload-input", "gallery-upload", copy.galleryAddImages, { accept: GALLERY_TYPES, multiple: true, quiet: true, disabled: true });
  form.mount("gallery-upload", [gallery.button, gallery.input]);

  const prompt = form.textarea("gallery-prompt", 3);
  prompt.setAttribute("aria-describedby", "gallery-hint");
  const counts = Array.from({ length: MAX_GALLERY_IMAGES }, (_, index) => [String(index + 1), String(index + 1)]);
  const count = form.bind(kit.select("gallery-count", copy.galleryCount, counts, "1", () => {}), "galleryCount", "data-i18n-aria");
  const video = form.action("gallery-generate-video", "generateVideo", { disabled: true });
  video.setAttribute("aria-describedby", "gallery-video-rule");
  document.getElementById("profile-panel-gallery").append(
    form.field("galleryNewPrompt", prompt),
    form.hint("gallery-hint", "galleryHint"),
    form.rows([form.row("image", "galleryCount", count, { beside: [form.help("gallery", "image-count")] })]),
    form.actions(form.action("gallery-generate-image", "generateImage", { className: "primary", disabled: true }), video),
    form.hint("gallery-video-rule", "videoRule"),
  );

  form.mount("profile-bank", [form.row("memory", "memoryBank", form.select("profile-bank", "memoryBank"))]);
  form.mount("profile-persona", [
    form.group("h4", "persona-conversation-label", "personaConversation", [
      form.conversation("persona", {}, CONVERSATION_ROWS.filter(field => field.name !== "media")),
    ]),
  ]);
  const imageRows = form.conversation("persona", {}, CONVERSATION_ROWS.filter(field => field.name === "media"));
  const style = form.input("profile-art-style", "artStyle", { placeholder: "artStyleDefault" });
  style.spellcheck = true;
  const references = kit.element("div", { id: "reference-controls" });
  imageRows.append(form.row("edit", "artStyle", style));
  imageRows.append(form.row("copy", "galleryReference", references));
  form.mount("profile-images", [
    form.group("h4", "persona-images-label", "imageOptions", [imageRows]),
  ]);
  return { photo, gallery };
}
