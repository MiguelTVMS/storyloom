// WebView2 can silently fail to open <input type="file"> dialogs, so Windows uses the native one.
export function needsNativePicker(backend, platform) {
  return !backend.preview && /win/i.test(String(platform || ""));
}

export function pickedFile(file, env) {
  const raw = env.atob(file.data || "");
  const bytes = new Uint8Array(raw.length);
  for (let index = 0; index < raw.length; index += 1) bytes[index] = raw.charCodeAt(index);
  return new env.File([bytes], file.name, { type: file.mime || "" });
}

export function bindNativePickers(inputs, { backend, env, onError }) {
  let open = false;
  const handler = async (event) => {
    const input = event.currentTarget;
    event.preventDefault();
    if (open || input.disabled) return;
    open = true;
    try {
      const files = await backend.invoke("pick_files", { accept: input.accept || "", multiple: Boolean(input.multiple) });
      if (!files?.length) return;
      const transfer = new env.DataTransfer();
      files.forEach((file) => transfer.items.add(pickedFile(file, env)));
      input.files = transfer.files;
      input.dispatchEvent(new env.Event("change", { bubbles: true }));
    } catch (err) {
      onError(err);
    } finally {
      open = false;
    }
  };
  inputs.forEach((input) => input.addEventListener("click", handler));
}
