// F11 enters and leaves full screen. macOS also has its own green window button.
export function bindFullscreenKey(doc, backend, onError) {
  if (backend.preview) return;
  doc.addEventListener("keydown", (event) => {
    if (event.key !== "F11" || event.repeat) return;
    event.preventDefault();
    Promise.resolve(backend.invoke("toggle_fullscreen")).catch(onError);
  });
}
