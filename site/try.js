import { pipeline, env } from 'https://cdn.jsdelivr.net/npm/@huggingface/transformers@4.3.2';

env.allowLocalModels = false;

const MODEL = 'onnx-community/whisper-tiny.en';
const $ = (id) => document.getElementById(id);
const rec = $('rec');
const status = $('status');
const out = $('out');
const level = $('level');

let transcriber;
const IDLE = 'Hold or tap to talk';
const TAP_MS = 350;

let recording = null;
let pending = false;
let stopAsked = false;
let latched = false;
let pressedAt = 0;

function say(text) {
  status.textContent = text;
}

async function pickDevice() {
  try {
    const adapter = await navigator.gpu?.requestAdapter();
    if (adapter && !adapter.info?.isFallbackAdapter) return 'webgpu';
  } catch {}
  return 'wasm';
}

async function isCached() {
  try {
    const cache = await caches.open('transformers-cache');
    return (await cache.keys()).some((r) => r.url.includes(`${MODEL}/`) && r.url.endsWith('.onnx'));
  } catch {
    return false;
  }
}

async function load() {
  const device = await pickDevice();
  const cached = await isCached();
  const progress = {};
  const options = {
    device,
    dtype: device === 'webgpu' ? 'fp32' : 'q8',
    progress_callback: (p) => {
      if (p.status !== 'progress' || !p.total) return;
      progress[p.file] = [p.loaded, p.total];
      const [done, total] = Object.values(progress).reduce((a, b) => [a[0] + b[0], a[1] + b[1]], [0, 0]);
      say(`${cached ? 'Loading saved model' : 'Downloading model'} ${Math.round((done / total) * 100)}%`);
    },
  };
  say(cached ? 'Loading saved model…' : 'Downloading model…');
  // Asks the browser not to clear the saved model when the phone runs low on space.
  navigator.storage?.persist?.().catch(() => {});
  transcriber = await pipeline('automatic-speech-recognition', MODEL, options);
  rec.disabled = false;
  rec.textContent = IDLE;
  say(`Ready (${device === 'webgpu' ? 'GPU' : 'CPU'})`);
}

async function start() {
  if (pending || recording || rec.disabled) return;
  pending = true;
  stopAsked = false;
  // Created and resumed inside the press, so iOS Safari lets it run.
  const ctx = new AudioContext();
  ctx.resume();
  let stream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true } });
  } catch (e) {
    pending = false;
    latched = false;
    ctx.close();
    return say(`Microphone unavailable: ${e.message}`);
  }
  const source = ctx.createMediaStreamSource(stream);
  const node = ctx.createScriptProcessor(4096, 1, 1);
  const chunks = [];
  node.onaudioprocess = (e) => {
    const data = e.inputBuffer.getChannelData(0);
    chunks.push(new Float32Array(data));
    let peak = 0;
    for (const v of data) peak = Math.max(peak, Math.abs(v));
    level.style.width = `${Math.min(100, peak * 300)}%`;
  };
  source.connect(node);
  node.connect(ctx.destination);
  recording = { stream, ctx, node, chunks };
  pending = false;
  rec.textContent = latched ? 'Listening… tap to finish' : 'Listening…';
  say('');
  if (stopAsked) stop();
}

async function stop() {
  latched = false;
  if (pending) {
    stopAsked = true;
    return;
  }
  if (!recording) return;
  const { stream, ctx, node, chunks } = recording;
  recording = null;
  node.disconnect();
  stream.getTracks().forEach((t) => t.stop());
  const rate = ctx.sampleRate;
  await ctx.close();
  level.style.width = '0';
  rec.textContent = IDLE;
  let audio = new Float32Array(chunks.reduce((n, c) => n + c.length, 0));
  let offset = 0;
  for (const c of chunks) {
    audio.set(c, offset);
    offset += c.length;
  }
  if (audio.length < rate * 0.3) return say('Too short. Hold while you speak.');
  if (rate !== 16000) audio = await resample(audio, rate);
  say('Transcribing…');
  rec.disabled = true;
  const started = performance.now();
  try {
    const { text } = await transcriber(audio, { chunk_length_s: 30 });
    const clean = cleanup(text);
    if (clean) out.value = out.value ? `${out.value} ${clean}` : clean;
    say(clean ? `Done in ${((performance.now() - started) / 1000).toFixed(1)} s` : 'No speech heard.');
  } catch (e) {
    say(`Couldn't transcribe: ${e.message}`);
  } finally {
    rec.disabled = false;
  }
}

async function resample(samples, rate) {
  const offline = new OfflineAudioContext(1, Math.ceil((samples.length * 16000) / rate), 16000);
  const buffer = offline.createBuffer(1, samples.length, rate);
  buffer.copyToChannel(samples, 0);
  const source = offline.createBufferSource();
  source.buffer = buffer;
  source.connect(offline.destination);
  source.start();
  return (await offline.startRendering()).getChannelData(0);
}

// Hold to talk, or tap once to start and again to stop.
function press() {
  if (latched) return stop();
  pressedAt = performance.now();
  start();
}

function release() {
  if (latched || (!pending && !recording)) return;
  if (pending || performance.now() - pressedAt < TAP_MS) {
    latched = true;
    if (recording) rec.textContent = 'Listening… tap to finish';
    return;
  }
  stop();
}

function cleanup(text) {
  return text
    .replace(/\[[^\]]*\]|\([^)]*\)/g, ' ')
    .replace(/\b(um+|uh+|erm+|hmm+)\b[,.]?\s*/gi, '')
    .replace(/\s+/g, ' ')
    .trim();
}

rec.addEventListener('pointerdown', (e) => {
  if (e.button > 0) return;
  e.preventDefault();
  rec.setPointerCapture(e.pointerId);
  press();
});
rec.addEventListener('pointerup', release);
rec.addEventListener('pointercancel', stop);
rec.addEventListener('contextmenu', (e) => e.preventDefault());
document.addEventListener('keydown', (e) => {
  if (e.code === 'Space' && document.activeElement !== out && !e.repeat) {
    e.preventDefault();
    press();
  }
});
document.addEventListener('keyup', (e) => {
  if (e.code === 'Space' && document.activeElement !== out) release();
});
$('copy').addEventListener('click', () => navigator.clipboard.writeText(out.value));

load().catch((e) => say(`Couldn't load the model: ${e.message}`));
