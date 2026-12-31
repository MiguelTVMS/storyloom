import { fill } from "./i18n.js";
import { setIconButton } from "./icons.js";

export const SPEECH_RATE = 16000;
export const MAX_SECONDS = 120;
const MISSING_MODEL = "the local speech model is not installed";

export function resample(chunks, fromRate, toRate = SPEECH_RATE) {
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const input = new Float32Array(total);
  let offset = 0;
  chunks.forEach((chunk) => {
    input.set(chunk, offset);
    offset += chunk.length;
  });
  if (fromRate === toRate) return input;
  const ratio = fromRate / toRate;
  const output = new Float32Array(Math.floor(total / ratio));
  for (let index = 0; index < output.length; index += 1) {
    const start = Math.floor(index * ratio);
    const end = Math.max(start + 1, Math.min(total, Math.floor((index + 1) * ratio)));
    let sum = 0;
    for (let at = start; at < end; at += 1) sum += input[at];
    output[index] = sum / (end - start);
  }
  return output;
}

export function encodeWav(samples, rate = SPEECH_RATE) {
  const bytes = new Uint8Array(44 + samples.length * 2);
  const view = new DataView(bytes.buffer);
  const tag = (at, text) => [...text].forEach((char, index) => view.setUint8(at + index, char.charCodeAt(0)));
  tag(0, "RIFF");
  view.setUint32(4, 36 + samples.length * 2, true);
  tag(8, "WAVE");
  tag(12, "fmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * 2, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  tag(36, "data");
  view.setUint32(40, samples.length * 2, true);
  samples.forEach((sample, index) => {
    const clamped = Math.max(-1, Math.min(1, sample));
    view.setInt16(44 + index * 2, Math.round(clamped * 32767), true);
  });
  return bytes;
}

export function appendTranscript(current, text) {
  const spoken = String(text || "").trim();
  if (!spoken) return current;
  if (!current.trim()) return spoken;
  return /\s$/.test(current) ? `${current}${spoken}` : `${current} ${spoken}`;
}

export async function startRecording(env, onLimit) {
  const media = env.navigator?.mediaDevices;
  const Context = env.AudioContext || env.webkitAudioContext;
  if (!media?.getUserMedia || !Context) throw new Error("no-microphone");
  const stream = await media.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } });
  const context = new Context();
  const source = context.createMediaStreamSource(stream);
  const processor = context.createScriptProcessor(4096, 1, 1);
  const chunks = [];
  let length = 0;
  let limited = false;
  processor.onaudioprocess = (event) => {
    if (limited) return;
    const data = event.inputBuffer.getChannelData(0);
    chunks.push(Float32Array.from(data));
    length += data.length;
    if (length >= context.sampleRate * MAX_SECONDS) {
      limited = true;
      onLimit();
    }
  };
  source.connect(processor);
  processor.connect(context.destination);
  if (context.state === "suspended") await context.resume();
  return {
    async stop() {
      processor.onaudioprocess = null;
      source.disconnect();
      processor.disconnect();
      stream.getTracks().forEach((track) => track.stop());
      const rate = context.sampleRate;
      await context.close();
      return length ? encodeWav(resample(chunks, rate)) : null;
    },
  };
}

export function createSpeech({ backend, copy, status, confirm, record, formatSize, onDownload, announceDownload, enqueue = (task) => task() }) {
  const targets = [];
  let active = null;
  let busy = false;

  function paint() {
    const c = copy();
    targets.forEach((target) => {
      const recording = active?.target === target;
      setIconButton(target.button, recording ? "stop" : "mic", recording ? c.speechStop : c.speechStart);
      target.button.setAttribute("aria-pressed", recording ? "true" : "false");
      target.button.classList.toggle("recording", recording);
      target.button.disabled = Boolean(target.blocked) || busy || Boolean(active && !recording);
    });
  }

  async function install(plan) {
    const c = copy();
    const question = fill(c.speechInstallQuestion, { model: plan.model_name, size: formatSize(plan.size_bytes) });
    if (!(await confirm(question))) return false;
    announceDownload(plan.model_name);
    onDownload(true);
    try {
      await backend.invoke("install_speech_model");
    } finally {
      onDownload(false);
    }
    return true;
  }

  // Runs a transcription and offers the local model when it is the missing piece.
  async function transcribe(command, args) {
    const c = copy();
    const run = () => enqueue(() => {
      status(c.speechWorking);
      return backend.invoke(command, args);
    });
    try {
      return await run();
    } catch (err) {
      const message = String(err.message || err);
      if (message.includes("speech-to-text returned no text")) throw new Error(c.speechNoWords);
      if (!message.includes(MISSING_MODEL)) throw err;
      status("");
      if (!(await install(await backend.invoke("speech_plan")))) return null;
      return run();
    }
  }

  async function finish() {
    const { target, recording, context } = active;
    active = null;
    busy = true;
    paint();
    try {
      const wav = await recording.stop();
      if (!wav) {
        status(copy().speechEmpty);
        return;
      }
      const result = await transcribe("transcribe_recording", { data: Array.from(wav) });
      status("");
      if (result?.text && target.context() !== context) {
        status(fill(copy().speechMoved, { text: result.text }));
      } else if (result?.text) {
        target.input.value = appendTranscript(target.input.value, result.text);
        target.onInput();
        target.input.focus();
      }
    } catch (err) {
      status(String(err.message || err));
    } finally {
      busy = false;
      paint();
    }
  }

  async function begin(target) {
    busy = true;
    paint();
    try {
      const plan = await backend.invoke("speech_plan");
      if (plan.needs_download && !(await install(plan))) return;
      const recording = await record(() => {
        if (active?.target === target) finish();
      });
      active = { target, recording, context: target.context() };
      status(copy().speechListening);
    } catch (err) {
      const message = String(err.message || err);
      status(message === "no-microphone" || err.name === "NotAllowedError" || err.name === "NotFoundError"
        ? copy().speechNoMicrophone
        : message);
    } finally {
      busy = false;
      paint();
    }
  }

  return {
    bind(button, input, onInput = () => {}, context = () => null) {
      const target = { button, input, onInput, context, blocked: false };
      targets.push(target);
      button.addEventListener("click", () => {
        if (busy) return;
        if (active?.target === target) return finish();
        if (!active) return begin(target);
      });
      paint();
      return {
        block(blocked) {
          target.blocked = blocked;
          paint();
        },
      };
    },
    transcribe,
    translate: paint,
  };
}
