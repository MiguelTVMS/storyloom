import { iconSvg, setIconButton } from "./icons.js";

const AUDIO = /\.(wav|mp3|m4a|aac|ogg|oga|opus|flac)$/i;
const VIDEO = /\.(mp4|webm|mov|m4v|ogv)$/i;

export function messageMedia(message) {
  const media = [];
  if (message.image_path) {
    const path = message.image_path.split(/[?#]/)[0];
    const kind = AUDIO.test(path) ? "audio" : VIDEO.test(path) ? "video" : "image";
    media.push({ kind, path: message.image_path });
  }
  if (message.audio_path) media.push({ kind: "audio", path: message.audio_path });
  if (message.video_path) media.push({ kind: "video", path: message.video_path });
  return media;
}

export function formatMediaTime(seconds) {
  const value = Number.isFinite(seconds) && seconds > 0 ? Math.floor(seconds) : 0;
  const minutes = Math.floor(value / 60);
  return `${minutes}:${String(value % 60).padStart(2, "0")}`;
}

function mediaLabel(kind, copy) {
  if (kind === "audio") return copy.openAudio;
  if (kind === "video") return copy.openVideo;
  return copy.openImage;
}

export function createMediaViewer(doc, hooks) {
  const dialog = doc.getElementById("chat-media-viewer");
  let cleanup = null;
  let trigger = null;
  let triggerMessage = "";
  let onClose = null;

  function close(result = null) {
    if (cleanup) {
      cleanup();
      cleanup = null;
    }
    if (doc.fullscreenElement === doc.documentElement && dialog.dataset.enteredFullscreen) doc.exitFullscreen();
    delete dialog.dataset.enteredFullscreen;
    delete dialog.dataset.expanded;
    if (dialog.open) dialog.close();
    dialog.hidden = true;
    dialog.replaceChildren();
    let target = trigger;
    if (target && !target.isConnected && triggerMessage) {
      const block = [...doc.querySelectorAll("#messages .message-block")]
        .find((item) => item.dataset.messageId === triggerMessage);
      target = block ? block.querySelector(".chat-media-button") : null;
    }
    if (target && target.isConnected) target.focus({ preventScroll: true });
    trigger = null;
    const done = onClose;
    onClose = null;
    if (done) done(result);
  }

  dialog.addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog) {
      const rect = dialog.getBoundingClientRect();
      if (event.clientX < rect.left || event.clientX > rect.right
        || event.clientY < rect.top || event.clientY > rect.bottom) close();
    }
  });

  function open(item, opener) {
    if (cleanup) close();
    const copy = hooks.copy();
    trigger = opener;
    const block = opener ? opener.closest(".message-block") : null;
    triggerMessage = block ? block.dataset.messageId : "";

    const header = doc.createElement("div");
    header.className = "media-viewer-bar";
    const title = doc.createElement("h2");
    title.id = "chat-media-viewer-title";
    title.textContent = item.title || (item.kind === "file" ? copy.filePreview : mediaLabel(item.kind, copy));
    title.title = title.textContent;
    const controls = doc.createElement("div");
    controls.className = "media-viewer-controls";
    const stage = doc.createElement("div");
    stage.className = "media-viewer-stage";
    const error = doc.createElement("p");
    error.className = "note";
    error.setAttribute("role", "alert");
    error.hidden = true;
    error.textContent = copy.mediaUnavailable;

    function button(icon, label, action) {
      const node = doc.createElement("button");
      node.type = "button";
      node.className = "icon-button quiet round";
      setIconButton(node, icon, label);
      node.addEventListener("click", action);
      return node;
    }

    const closeButton = button("cancel", copy.closeMedia, () => close());
    closeButton.id = "close-chat-media";
    const headerActions = doc.createElement("div");
    headerActions.className = "media-viewer-header-actions";
    if (item.helpTopic && hooks.help) {
      headerActions.append(button("help", copy.helpOpen, () => {
        close();
        hooks.help(item.helpTopic, item.helpSection);
      }));
    }
    for (const action of item.actions || []) {
      const control = button(action.icon, action.label, () => close(action.value));
      control.id = action.id;
      headerActions.append(control);
    }
    const expand = button("fillApp", copy.fillApp, () => {
      const wide = dialog.dataset.expanded !== "true";
      dialog.dataset.expanded = String(wide);
      setIconButton(expand, wide ? "restoreApp" : "fillApp", wide ? copy.restoreApp : copy.fillApp);
      doc.defaultView.dispatchEvent(new Event("resize"));
    });
    headerActions.append(expand);
    if (doc.fullscreenEnabled) {
      const full = button("fullscreen", copy.fullscreen, async () => {
        try {
          if (doc.fullscreenElement) await doc.exitFullscreen();
          else {
            await doc.documentElement.requestFullscreen();
            dialog.dataset.enteredFullscreen = "true";
            if (dialog.dataset.expanded !== "true") expand.click();
          }
        } catch { error.hidden = false; }
      });
      const sync = () => setIconButton(full, doc.fullscreenElement ? "exitScreen" : "fullscreen",
        doc.fullscreenElement ? copy.exitScreen : copy.fullscreen);
      sync();
      doc.addEventListener("fullscreenchange", sync);
      dialog.addEventListener("close", () => doc.removeEventListener("fullscreenchange", sync), {once:true});
      headerActions.append(full);
    }
    headerActions.append(closeButton);
    header.append(title, headerActions);
    dialog.replaceChildren(header, stage, controls, error);
    dialog.hidden = false;
    dialog.showModal();

    const src = item.src || hooks.source(item.path);
    if (item.kind === "file") {
      const link = doc.createElement("a");
      link.className = "media-viewer-file";
      link.href = src;
      link.textContent = item.title || copy.filePreview;
      link.rel = "noreferrer";
      stage.append(link);
      cleanup = () => {};
    } else if (item.kind === "image") {
      const image = doc.createElement("img");
      image.className = "media-viewer-image";
      image.alt = copy.openImage;
      let zoom = 1;
      let pan;
      image.draggable = false;
      stage.addEventListener("pointerdown", event => {
        if (zoom <= 1 || event.button !== 0) return;
        stage.setPointerCapture(event.pointerId);
        pan = { id:event.pointerId, x:event.clientX + stage.scrollLeft, y:event.clientY + stage.scrollTop };
      });
      stage.addEventListener("pointermove", event => {
        if (pan?.id !== event.pointerId) return;
        stage.scrollLeft = pan.x - event.clientX;
        stage.scrollTop = pan.y - event.clientY;
      });
      stage.addEventListener("lostpointercapture", () => { pan = null; });

      function applyZoom() {
        const width = image.naturalWidth;
        const height = image.naturalHeight;
        if (width && height) {
          stage.style.overflow = zoom === 1 ? "hidden" : "";
          const fit = Math.min(stage.clientWidth / width, stage.clientHeight / height, 1);
          image.style.width = `${width * fit * zoom}px`;
          image.style.height = `${height * fit * zoom}px`;
        }
        stage.style.cursor = zoom > 1 ? "grab" : "";
        stage.style.touchAction = zoom > 1 ? "none" : "";
        level.textContent = `${Math.round(zoom * 100)}%`;
        out.disabled = zoom <= 1;
        into.disabled = zoom >= 4;
        fitButton.disabled = zoom === 1;
      }

      function change(next) {
        const x = stage.scrollWidth ? (stage.scrollLeft + stage.clientWidth / 2) / stage.scrollWidth : 0.5;
        const y = stage.scrollHeight ? (stage.scrollTop + stage.clientHeight / 2) / stage.scrollHeight : 0.5;
        zoom = Math.max(1, Math.min(4, next));
        applyZoom();
        stage.scrollLeft = x * stage.scrollWidth - stage.clientWidth / 2;
        stage.scrollTop = y * stage.scrollHeight - stage.clientHeight / 2;
      }

      const out = button("zoom-out", copy.zoomOut, () => change(zoom - 0.5));
      const into = button("zoom-in", copy.zoomIn, () => change(zoom + 0.5));
      const fitButton = button("fit", copy.fitImage, () => change(1));
      out.id = "media-zoom-out";
      into.id = "media-zoom-in";
      fitButton.id = "media-zoom-fit";
      const level = doc.createElement("span");
      level.className = "media-viewer-time";
      level.setAttribute("aria-live", "polite");
      controls.append(out, level, into, fitButton);
      image.addEventListener("load", applyZoom);
      image.addEventListener("error", () => { error.hidden = false; });
      stage.append(image);
      image.src = src;
      applyZoom();
      const win = doc.defaultView;
      win.addEventListener("resize", applyZoom);
      cleanup = () => win.removeEventListener("resize", applyZoom);
    } else {
      const media = doc.createElement(item.kind === "video" ? "video" : "audio");
      media.className = "media-viewer-player";
      media.preload = "metadata";
      media.setAttribute("aria-label", mediaLabel(item.kind, copy));
      if (item.kind === "audio") {
        const art = doc.createElement("span");
        art.className = "media-viewer-audio";
        art.innerHTML = iconSvg("audio");
        stage.append(art);
      }
      stage.append(media);

      const play = button("resume", copy.playMedia, () => {
        const playing = media.play();
        if (playing && playing.catch) playing.catch(() => { error.hidden = false; });
      });
      const pause = button("pause", copy.pauseMedia, () => media.pause());
      play.id = "media-play";
      pause.id = "media-pause";
      const seek = doc.createElement("input");
      seek.type = "range";
      seek.id = "media-seek";
      seek.min = "0";
      seek.max = "0";
      seek.step = "0.1";
      seek.value = "0";
      seek.disabled = true;
      seek.setAttribute("aria-label", copy.seekMedia);
      seek.title = copy.seekMedia;
      const time = doc.createElement("span");
      time.className = "media-viewer-time";

      function update() {
        const duration = Number.isFinite(media.duration) ? media.duration : 0;
        seek.max = String(duration);
        seek.disabled = duration <= 0;
        seek.value = String(media.currentTime || 0);
        const text = `${formatMediaTime(media.currentTime)} / ${formatMediaTime(duration)}`;
        time.textContent = text;
        seek.setAttribute("aria-valuetext", text);
        play.disabled = !media.paused && !media.ended;
        pause.disabled = media.paused || media.ended;
      }

      seek.addEventListener("input", () => {
        media.currentTime = Number(seek.value);
        update();
      });
      for (const event of ["loadedmetadata", "durationchange", "timeupdate", "play", "pause", "ended", "seeked"]) {
        media.addEventListener(event, update);
      }
      media.addEventListener("error", () => { error.hidden = false; });
      function jump(seconds) {
        const duration = Number.isFinite(media.duration) ? media.duration : 0;
        media.currentTime = Math.max(0, Math.min(duration, (media.currentTime || 0) + seconds));
        update();
      }
      const backward = button("seek-back", copy.seekBackward, () => jump(-5));
      const forward = button("seek-forward", copy.seekForward, () => jump(5));
      backward.id = "media-seek-back";
      forward.id = "media-seek-forward";
      const updateSeekButtons = () => {
        const unavailable = !(Number.isFinite(media.duration) && media.duration > 0);
        backward.disabled = unavailable || (media.currentTime || 0) <= 0;
        forward.disabled = unavailable || (media.currentTime || 0) >= media.duration;
      };
      for (const event of ["loadedmetadata", "durationchange", "timeupdate", "play", "pause", "ended", "seeked"]) {
        media.addEventListener(event, updateSeekButtons);
      }
      seek.addEventListener("input", updateSeekButtons);
      backward.addEventListener("click", updateSeekButtons);
      forward.addEventListener("click", updateSeekButtons);
      updateSeekButtons();
      controls.append(play, pause, backward, seek, forward, time);
      media.src = src;
      update();
      cleanup = () => {
        media.pause();
        media.removeAttribute("src");
        media.load();
      };
    }
    if (item.details) {
      const node = (tag, className, textContent = "") => {
        const made = doc.createElement(tag);
        made.className = className;
        made.textContent = textContent;
        return made;
      };
      let details = null;
      let done = null;
      const closeDetails = () => {
        if (details.open) details.close();
        info.focus({ preventScroll: true });
      };
      const info = button("info", copy.imageDetails, () => {
        if (!details) {
          details = node("dialog", "media-details");
          details.id = "media-details";
          details.setAttribute("aria-labelledby", "media-details-title");
          const bar = node("div", "media-details-bar");
          const heading = node("h2", "", copy.imageDetails);
          heading.id = "media-details-title";
          const tools = node("div", "media-details-tools");
          if (hooks.help) {
            tools.append(button("help", copy.helpOpen, () => {
              close();
              hooks.help("gallery", "image-details");
            }));
          }
          done = button("cancel", copy.imageDetailsClose, closeDetails);
          done.id = "close-media-details";
          tools.append(done);
          bar.append(heading, tools);
          const body = node("div", "media-details-body");
          for (const section of item.details) {
            if (section.title) body.append(node("h3", "group-title", section.title));
            if (section.note) body.append(node("p", "note", section.note));
            const list = node("dl", "facts media-details-facts");
            for (const fact of section.facts) {
              const row = doc.createElement("div");
              row.append(node("dt", "", fact.label), node("dd", "", fact.value));
              list.append(row);
            }
            body.append(list);
          }
          details.append(bar, body);
          details.addEventListener("cancel", (event) => {
            event.preventDefault();
            closeDetails();
          });
          details.addEventListener("keydown", (event) => {
            if (event.key !== "Escape") return;
            event.preventDefault();
            closeDetails();
          });
          details.addEventListener("click", (event) => {
            if (event.target !== details) return;
            const rect = details.getBoundingClientRect();
            if (event.clientX < rect.left || event.clientX > rect.right
              || event.clientY < rect.top || event.clientY > rect.bottom) closeDetails();
          });
          dialog.append(details);
          const previous = cleanup;
          cleanup = () => {
            if (details.open) details.close();
            previous();
          };
        }
        details.showModal();
        done.focus({ preventScroll: true });
      });
      info.id = "media-details-open";
      info.setAttribute("aria-haspopup", "dialog");
      controls.append(info);
    }
    closeButton.focus({ preventScroll: true });
  }

  function preview(item, opener) {
    return new Promise((resolve) => {
      open(item, opener || doc.activeElement || null);
      onClose = resolve;
    });
  }

  function thumbnail(item) {
    const copy = hooks.copy();
    const node = doc.createElement("button");
    node.type = "button";
    const label = mediaLabel(item.kind, copy);
    if (item.kind === "image") {
      node.className = "chat-media-button";
      node.title = label;
      node.setAttribute("aria-label", label);
      const image = doc.createElement("img");
      image.className = "chat-image";
      image.src = hooks.source(item.path);
      image.alt = copy.requestImage;
      node.append(image);
    } else {
      setIconButton(node, item.kind === "audio" ? "audio" : "scene", label);
      node.classList.add("chat-media-button", "chat-media-file");
    }
    node.addEventListener("click", () => open(item, node));
    return node;
  }

  return { open, close, preview, thumbnail };
}
