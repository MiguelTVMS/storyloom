import { appLink } from "./links.js";
import { fill } from "./i18n.js";

export const DOWNLOADS_LINK = appLink("models", "downloads");

/** Announces a download that starts, with a link to the Model files screen that shows its progress. */
export function showDownloadNotice(notices, text, copy, open) {
  notices.temporary(text, { href: DOWNLOADS_LINK, label: copy.viewDownload, open });
}

export function downloadStartedText(name, copy) {
  return fill(copy.downloadStarted, { name });
}

export function downloadName(id, models, records) {
  const model = (models || []).find((entry) => entry.spec.id === id);
  const record = (records || []).find((entry) => entry.id === id);
  return model?.spec.name || record?.name || id;
}

export function formatDownloadBytes(bytes) {
  if (!bytes) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

export function resumableDownload(record) {
  return ["paused", "stopped", "error"].includes(record?.state);
}

export function downloadPercent(record) {
  if (!record.total) return null;
  return Math.min(100, Math.round(((record.bytes || 0) / record.total) * 100));
}

export function downloadProgressText(record, copy) {
  const done = formatDownloadBytes(record.bytes);
  if (!record.total) return fill(copy.downloadProgressAmount, { done });
  return fill(copy.downloadProgressOf, { done, total: formatDownloadBytes(record.total), percent: downloadPercent(record) });
}

export function downloadStatusText(state, record, copy, note = "") {
  const status = fill(copy.downloadStatus, { state, progress: downloadProgressText(record, copy) });
  return note ? fill(copy.downloadStatusNote, { status, note }) : status;
}

export function updateDownloadRow(row, record, copy, label) {
  const amount = row.querySelector(".download-amount");
  const text = downloadStatusText(label, record, copy);
  if (amount.textContent !== text) amount.textContent = text;
  const percent = downloadPercent(record);
  const bar = row.querySelector("progress");
  bar.hidden = percent === null || record.state === "cancelled";
  if (!bar.hidden && (!bar.hasAttribute("value") || bar.value !== percent)) bar.value = percent;
  const note = row.querySelector(".download-resume");
  const resume = downloadResumeText(record, copy);
  note.hidden = !resume;
  if (note.textContent !== resume) note.textContent = resume;
}

export function downloadResumeText(record, copy) {
  const resume = record.resume || {};
  const notes = (resume.restarts || []).map((restart) => fill(
    restart.reason === "no_range" ? copy.downloadRestartNoRange : copy.downloadRestartSize,
    { file: restart.file },
  ));
  if (resumableDownload(record)) {
    if (record.bytes > 0) notes.unshift(fill(copy.downloadCanResume, { size: formatDownloadBytes(record.bytes) }));
  } else if (resume.from_bytes > 0 && record.state !== "cancelled") {
    notes.unshift(fill(copy.downloadResumedFrom, { size: formatDownloadBytes(resume.from_bytes) }));
  }
  return notes.join(" ");
}

/** The download a model shows, including one an earlier app session left behind. */
export function modelDownload(job, records, id) {
  if (job?.id === id) return job;
  const listed = (records || []).find((record) => record.id === id && resumableDownload(record));
  return listed || job || { state: "idle" };
}

/** Starts the progress where the saved bytes end, before the backend reports it. */
export function startingDownload(id, job, records, total) {
  const previous = job?.id === id ? job : (records || []).find((record) => record.id === id);
  const bytes = resumableDownload(previous) ? previous.bytes || 0 : 0;
  return {
    id,
    state: "running",
    bytes,
    total: previous?.total || total || 0,
    resume: bytes ? { from_bytes: bytes } : null,
  };
}

export function imagePartSource(record, part) {
  const { repo, file } = record?.source || {};
  const options = part?.options || [];
  if (!repo || !file) return options[0];
  return options.find((option) => option.repo === repo && option.file === file)
    || { repo, file, label: record.name || file, size_bytes: record.total || 0 };
}
