import assert from "node:assert/strict";
import { test } from "node:test";
import { createGenerationQueue } from "../generation-queue.js";

test("runs generations in submission order and advances after failure", async () => {
  const started = [];
  const waiting = [];
  const enqueue = createGenerationQueue((count) => waiting.push(count));
  let finishImage;
  const image = enqueue(() => new Promise((resolve) => {
    started.push("gallery");
    finishImage = resolve;
  }));
  const reply = enqueue(() => {
    started.push("reply");
    throw new Error("model failed");
  });
  const chatImage = enqueue(() => {
    started.push("chat image");
    return "saved";
  });

  assert.deepEqual(started, ["gallery"]);
  assert.deepEqual(waiting, [0, 1, 2]);
  finishImage();
  await image;
  await assert.rejects(reply, /model failed/);
  assert.equal(await chatImage, "saved");
  assert.deepEqual(started, ["gallery", "reply", "chat image"]);
  assert.deepEqual(waiting, [0, 1, 2, 1, 0]);
  assert.equal(await enqueue(() => "next"), "next");
});
