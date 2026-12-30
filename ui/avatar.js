import { localizeError } from "./core-errors.js";
import { galleryLabel } from "./gallery.js";
import { setIconButton } from "./icons.js";

// The initials stay until the image has loaded, so a missing file never shows a broken picture.
export function showAvatar(image, fallback, src) {
  if ((image.getAttribute("src") || "") === src) return;
  const show = (loaded) => {
    image.hidden = !loaded;
    fallback.hidden = loaded;
  };
  image.onload = () => show(true);
  image.onerror = () => show(false);
  show(false);
  if (!src) {
    image.removeAttribute("src");
    return;
  }
  image.src = src;
  // An image the window already holds is ready at once, so redrawn rows do not flash initials.
  if (image.complete && image.naturalWidth > 0) show(true);
}

// Picks the profile photo from the images already stored in that profile's gallery.
export function createAvatarPicker(doc, hooks) {
  const $ = (id) => doc.getElementById(id);
  const opener = $("profile-avatar-gallery");
  const dialog = $("avatar-picker");
  const grid = $("avatar-picker-grid");
  const note = $("avatar-picker-note");
  let busy = false;

  function close() {
    if (dialog.open) dialog.close();
  }

  function translate() {
    const copy = hooks.copy();
    setIconButton(opener, "image", copy.chooseGalleryPhoto);
    $("avatar-picker-title").textContent = copy.chooseGalleryPhoto;
    setIconButton($("avatar-picker-close"), "cancel", copy.closeNotice);
  }

  function showNote(text) {
    note.textContent = text;
    note.hidden = !text;
  }

  async function choose(profileId, galleryId) {
    if (busy) return;
    busy = true;
    try {
      await hooks.beforeSave();
      const saved = await hooks.backend.invoke("set_profile_avatar_from_gallery", {
        profile_id: profileId,
        gallery_id: galleryId,
      });
      close();
      await hooks.saved(saved);
    } catch (err) {
      if (dialog.open) showNote(localizeError(String(err), hooks.copy()));
      else hooks.status(String(err));
    } finally {
      busy = false;
    }
  }

  function item(profile, record, current) {
    const button = doc.createElement("button");
    button.type = "button";
    button.className = "gallery-item avatar-picker-item";
    button.dataset.itemId = record.id;
    button.title = galleryLabel(record, hooks.copy());
    button.setAttribute("aria-label", button.title);
    button.setAttribute("aria-pressed", String(current));
    const image = doc.createElement("img");
    image.src = hooks.imageSrc(record.path);
    image.alt = "";
    button.append(image);
    button.onclick = () => choose(profile.id, record.id);
    return button;
  }

  async function open() {
    const profile = hooks.profile();
    if (!profile || dialog.open) return;
    try {
      const records = await hooks.backend.invoke("list_gallery", { profile_id: profile.id });
      if (hooks.profile()?.id !== profile.id || dialog.open) return;
      const images = records.filter((record) => record.kind === "image");
      const current = images.find((record) => record.path === profile.avatar_path);
      translate();
      grid.replaceChildren(...images.map((record) => item(profile, record, record === current)));
      showNote(images.length ? hooks.copy().chooseGalleryPhotoNote : hooks.copy().noGalleryPhotos);
      dialog.showModal();
      (grid.querySelector('[aria-pressed="true"]') || grid.firstElementChild || $("avatar-picker-close")).focus();
    } catch (err) {
      hooks.status(String(err));
    }
  }

  opener.addEventListener("click", open);
  $("avatar-picker-close").addEventListener("click", close);
  $("avatar-picker-help").addEventListener("click", close);
  return { open, close, choose, translate };
}
