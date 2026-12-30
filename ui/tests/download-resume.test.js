import assert from "node:assert/strict";
import { describe, test } from "node:test";

import { createPreviewBackend } from "../backend.js";
import {
  DOWNLOADS_LINK,
  updateDownloadRow,
  downloadName,
  downloadPercent,
  downloadStartedText,
  showDownloadNotice,
  downloadProgressText,
  downloadResumeText,
  formatDownloadBytes,
  imagePartSource,
  modelDownload,
  startingDownload,
} from "../download-resume.js";
import { STRINGS } from "../i18n.js";

const copy = STRINGS["en-US"];

describe("resumed downloads", () => {
  test("progress shows the saved bytes and the share done", () => {
    assert.equal(formatDownloadBytes(0), "0 B");
    assert.equal(formatDownloadBytes(512), "512 B");
    assert.equal(formatDownloadBytes(2048), "2.0 KB");
    assert.equal(formatDownloadBytes(3 * 1024 * 1024), "3.0 MB");
    assert.equal(formatDownloadBytes(2 * 1024 ** 3), "2.00 GB");
    assert.equal(downloadPercent({ bytes: 5, total: 0 }), null);
    assert.equal(downloadPercent({ total: 10 }), 0);
    assert.equal(downloadProgressText({ bytes: 100 }, copy), "Downloaded 100 B");
    assert.equal(downloadProgressText({ bytes: 256, total: 1024 }, copy), "Downloaded 256 B / 1.0 KB (25%)");
  });

  test("the notice says where a download resumed or why it started again", () => {
    assert.equal(downloadResumeText({ state: "running" }, copy), "");
    assert.match(downloadResumeText({ state: "running", resume: { from_bytes: 2048 } }, copy), /Resumed from 2\.0 KB/);
    assert.equal(downloadResumeText({ state: "cancelled", resume: { from_bytes: 8 } }, copy), "");
    assert.match(downloadResumeText({ state: "error", bytes: 10 }, copy), /10 B already downloaded stays/);
    assert.equal(downloadResumeText({ state: "paused", bytes: 0 }, copy), "");
    const notice = downloadResumeText({
      state: "running",
      resume: {
        from_bytes: 4,
        restarts: [{ file: "a.bin", reason: "no_range" }, { file: "b.bin", reason: "size_mismatch" }],
      },
    }, copy);
    assert.match(notice, /a\.bin started again because the server cannot continue/);
    assert.match(notice, /b\.bin started again because the saved part does not match/);
    assert.match(downloadResumeText({ state: "running", resume: { from_bytes: 4 } }, STRINGS["pt-BR"]), /Retomado/);
  });

  test("a download left by an earlier session can start where it stopped", () => {
    const listed = { id: "m", state: "stopped", bytes: 40, total: 100 };
    const idle = { state: "idle", id: null };
    assert.equal(modelDownload(idle, [listed], "m"), listed);
    assert.equal(modelDownload(idle, [listed], "other"), idle);
    assert.equal(modelDownload(listed, [], "m"), listed);
    assert.equal(modelDownload(null, null, "m").state, "idle");
    assert.deepEqual(startingDownload("m", idle, [listed], 0), {
      id: "m", state: "running", bytes: 40, total: 100, resume: { from_bytes: 40 },
    });
    assert.equal(startingDownload("m", { id: "m", state: "complete", bytes: 9 }, [], 12).bytes, 0);
    assert.equal(startingDownload("n", null, undefined, 12).total, 12);
    assert.equal(startingDownload("n", null, [], 0).total, 0);
  });

  test("an image part resumes the file it started with", () => {
    const first = { repo: "a/one", file: "one.safetensors" };
    const second = { repo: "a/two", file: "vae/two.safetensors" };
    const part = { options: [first, second] };
    assert.equal(imagePartSource(undefined, part), first);
    assert.equal(imagePartSource({}, undefined), undefined);
    assert.equal(imagePartSource({ source: second }, part), second);
    const chosen = imagePartSource({ total: 9, source: { repo: "b/c", file: "x.bin" } }, part);
    assert.deepEqual(chosen, { repo: "b/c", file: "x.bin", label: "x.bin", size_bytes: 9 });
    assert.equal(imagePartSource({ name: "VAE", source: { repo: "b/c", file: "x.bin" } }).label, "VAE");
  });

  test("the preview keeps the bytes of an interrupted download", async () => {
    const backend = createPreviewBackend();
    const id = "smollm2-135m-instruct-q4";
    const pending = backend.invoke("download_model", { id });
    await new Promise((resolve) => setTimeout(resolve, 30));
    const { bytes } = await backend.invoke("pause_download", { id });
    await assert.rejects(pending, /download paused/);
    const again = backend.invoke("download_model", { id });
    const status = await backend.invoke("download_status");
    assert.equal(status.resume.from_bytes, bytes);
    assert.equal((await backend.invoke("list_downloads"))[0].resume.from_bytes, bytes);
    await backend.invoke("cancel_download");
    await assert.rejects(again, /download cancelled/);
  });
});

describe("download notice", () => {
  test("announces the download and links to Model files", () => {
    const shown = [];
    const open = () => {};
    const text = downloadStartedText("tiny-gguf", copy);
    assert.equal(text, "Download started: tiny-gguf");
    showDownloadNotice({ temporary: (...args) => shown.push(args) }, text, copy, open);
    assert.deepEqual(shown, [[text, { href: "storyloom://models/downloads", label: "View download", open }]]);
    assert.equal(DOWNLOADS_LINK, "storyloom://models/downloads");
    assert.equal(downloadStartedText("tiny-gguf", STRINGS["pt-BR"]), "Download iniciado: tiny-gguf");
    assert.equal(STRINGS["pt-BR"].viewDownload, "Ver download");
  });

  test("names a download from the model or the download list", () => {
    const models = [{ spec: { id: "a", name: "Model A" } }];
    const records = [{ id: "b", name: "File B" }];
    assert.equal(downloadName("a", models, records), "Model A");
    assert.equal(downloadName("b", models, records), "File B");
    assert.equal(downloadName("c", null, null), "c");
  });
});

test("progress ticks update existing nodes when the download size becomes known", () => {
  const bar = { hasAttribute: () => false };
  const amount = {};
  const note = {};
  const nodes = { progress: bar, ".download-amount": amount, ".download-resume": note };
  const row = { querySelector: key => nodes[key] };
  const record = { state: "running", bytes: 0 };
  updateDownloadRow(row, record, copy, "Downloading");
  assert.ok(bar.hidden && note.hidden);
  record.total = 100;
  updateDownloadRow(row, record, copy, "Downloading");
  assert.equal(bar.hidden, false);
  assert.equal(bar.value, 0);
  record.bytes = 57;
  record.resume = { from_bytes: 10 };
  updateDownloadRow(row, record, copy, "Downloading");
  assert.equal(bar.value, 57);
  assert.match(amount.textContent, /57%/);
  assert.equal(note.hidden, false);
});
