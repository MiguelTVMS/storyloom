import { fill } from "./i18n.js";

export function imageProgressText(progress, copy) {
  const status = imageStatusText(progress, copy);
  if (!progress || !(progress.image_count > 1)) return status;
  return fill(copy.imageBatchProgress, { index: progress.image_index || 1, count: progress.image_count, status });
}

function imageStatusText(progress, copy) {
  if (!progress || !progress.phase || progress.phase === "preparing") return copy.imagePreparing;
  if (progress.phase === "waiting") return copy.waitingForModel;
  if (progress.phase === "waiting-memory") return copy.waitingForMemory;
  if (Number.isInteger(progress.step) && Number.isInteger(progress.total) && progress.total > 0) {
    return fill(copy.imageGeneratingStep, { step: progress.step, total: progress.total });
  }
  return copy.imageGeneratingNow;
}

export function createImageActivity(doc, backend, hooks) {
  let direct = null;
  let automatic = null;
  let reply = null;
  let timer = null;
  let checking = false;
  let galleryIndex = 1;

  function current() {
    return direct || automatic;
  }

  function notes() {
    return hooks.notifications;
  }

  function render() {
    const copy = hooks.copy();
    const job = current();
    const notices = notes();
    const inline = job?.source === "chat" && job.chatId === hooks.currentChat() && hooks.inline;
    if (!inline) hooks.inline?.(null);
    if (!job) {
      notices.clearRunning("image");
      return;
    }

    let text = job.stopping ? copy.imageStopping : imageProgressText(job.progress, copy);
    if (inline) {
      notices.clearRunning("image");
      hooks.inline({ text, stop, disabled: job.stopping || Boolean(job.finished) });
      return;
    }
    if (job.source === "chat" && job.chatId && job.chatId !== hooks.currentChat()) {
      const name = hooks.chatName(job.chatId);
      if (name) text = fill(copy.imageForChat, { chat: name, status: text });
    }
    notices.setRunning("image", {
      text,
      busy: true,
      stoppable: true,
      stopId: "stop-image",
      stopLabel: copy.stopImage,
      stopDisabled: job.stopping || Boolean(job.finished),
      onStop: stop,
    });
  }

  function completeImage(count) {
    const notices = notes();
    const copy = hooks.copy();
    notices.finish("image", fill(copy.imagesGenerated, { count: count > 1 ? count : 1 }));
  }

  async function followGallery(status) {
    const index = status.active && status.source === "gallery" ? status.image_index || 1 : 1;
    if (index === galleryIndex) return;
    const finished = index > galleryIndex;
    galleryIndex = index;
    if (finished && hooks.galleryAdded) await hooks.galleryAdded();
  }

  async function poll() {
    if (checking) return;
    checking = true;
    const before = direct;
    const watched = reply;
    try {
      const status = await backend.invoke("image_generation_status");
      if (before !== direct) return;
      if (!direct || (!direct.finished && direct.source === "gallery")) await followGallery(status);
      if (before !== direct) return;
      if (direct) {
        if (status.active && (!status.source || status.source === direct.source) && !direct.finished) {
          direct.progress = status;
          if (direct.stopping) await sendStop(direct);
        }
      } else if (watched && watched === reply && !watched.completed) {
        if (status.active && status.source === "chat") {
          if (!automatic) {
            automatic = { source: "chat", chatId: status.chat_id, progress: status, stopping: false };
          } else {
            automatic.progress = status;
          }
        } else if (automatic) {
          automatic = null;
          render();
          completeImage();
          return;
        }
      }
      render();
    } catch (_err) {
      // Keep showing the last known status if a progress check fails.
    } finally {
      checking = false;
    }
  }

  function syncTimer() {
    const needed = !backend.preview && Boolean(direct || reply);
    if (needed && !timer) timer = setInterval(poll, 400);
    if (!needed && timer) {
      clearInterval(timer);
      timer = null;
    }
  }

  function sendStop(job) {
    job.stopRequest ||= backend.invoke("stop_image_generation").finally(() => {
      job.stopRequest = null;
    });
    return job.stopRequest;
  }

  async function stop() {
    const job = current();
    if (!job || job.stopping || job.finished) return;
    job.stopping = true;
    render();
    try {
      await sendStop(job);
    } catch (err) {
      job.stopping = false;
      render();
      hooks.error(String(err));
    }
  }

  async function run(command, args, after) {
    const source = command === "request_chat_image"
      ? "chat"
      : command === "generate_gallery_image" ? "gallery" : "models";
    const job = {
      source,
      chatId: source === "chat" ? args.id : null,
      progress: { phase: "preparing", image_index: 1, image_count: args.count || 1 },
      stopping: false,
    };
    direct = job;
    galleryIndex = 1;
    render();
    syncTimer();
    let succeeded = false;
    try {
      const result = await backend.invoke(command, args);
      job.finished = true;
      render();
      if (after) await after(result);
      succeeded = true;
      return result;
    } finally {
      job.finished = true;
      await job.stopRequest?.catch(() => {});
      if (direct === job) {
        direct = null;
        syncTimer();
        render();
      }
      if (succeeded) completeImage(args.count);
    }
  }

  function watchReply(active) {
    reply = active ? {} : null;
    automatic = null;
    syncTimer();
    render();
  }

  function hasIndependentImage() {
    return Boolean(direct);
  }

  function chatRendered() {
    if (direct && direct.source === "chat" && direct.finished) {
      direct = null;
    }
    if (automatic && automatic.rendered) automatic = null;
    syncTimer();
    render();
  }

  function replyCompleted() {
    if (automatic) automatic.rendered = true;
    if (reply) reply.completed = true;
  }

  return { run, watchReply, render, poll, hasIndependentImage, chatRendered, replyCompleted };
}
