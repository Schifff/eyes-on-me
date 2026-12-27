// Records the lines in voice/lines.json.
import { env } from "@huggingface/transformers";
import { KokoroTTS } from "kokoro-js";
import crypto from "node:crypto";
import fs from "node:fs";
env.cacheDir = "./cache";

// A voice file has rows of 256 numbers: the first half is how the voice sounds, the second half how it
// speaks. Her sound is always the same mix. Each feeling borrows its manner of speaking from another
// voice, and `push` exaggerates it. Speed 1 is normal talking.
const sound = { af_kore: 0.45, af_nicole: 0.4, af_bella: 0.15 };
const tones = {
  Calm: { speed: 0.7, push: 1.0, manner: { af_kore: 0.65, af_nicole: 0.35 } },
  Happy: { speed: 0.8, push: 1.6, manner: { af_jessica: 0.6, af_heart: 0.4 } },
  Proud: { speed: 0.68, push: 1.15, manner: { af_aoede: 0.7, af_nicole: 0.3 } },
  Annoyed: { speed: 0.74, push: 1.2, manner: { am_fenrir: 0.6, bf_emma: 0.4 } },
  Angry: { speed: 0.92, push: 1.7, manner: { af_sarah: 1 } },
  Sad: { speed: 0.88, push: 1.5, manner: { af_nicole: 1 } },
  Disappointed: { speed: 0.7, push: 1.1, manner: { am_puck: 0.7, af_nicole: 0.3 } },
};
// Punctuation also steers how a sentence is said.
const spoken = {
  Angry: (t) => t.replace(/\.(?= |$)/g, "!"),
  Sad: (t) => t.replace(/\.(?= |$)/g, "..."),
  Disappointed: (t) => t.replace(/, /g, "... "),
};
const voices = "node_modules/kokoro-js/voices";
const read = (name) => {
  const b = fs.readFileSync(`${voices}/${name}.bin`);
  return new Float32Array(b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength));
};
const blend = (parts) => {
  const all = Object.entries(parts).map(([name, part]) => [read(name), part]);
  return all[0][0].map((_, i) => all.reduce((sum, [v, part]) => sum + v[i] * part, 0));
};
const base = blend(sound);
for (const [tone, { push, manner }] of Object.entries(tones)) {
  const other = blend(manner);
  const own = base.map((v, i) => (i % 256 < 128 ? v : v + (other[i] - v) * push));
  fs.writeFileSync(`${voices}/her_${tone}.bin`, Buffer.from(own.buffer));
}

// Finished recordings are kept in raw/, named after everything that shapes them. Only new or changed
// lines are recorded. raw/index.json says which recording belongs to which line.
const lines = JSON.parse(fs.readFileSync("../../voice/lines.json", "utf8"));
fs.mkdirSync("raw", { recursive: true });
const files = lines.map(({ text, tone }) => {
  const words = spoken[tone]?.(text) ?? text;
  const name = crypto.createHash("sha1").update(JSON.stringify([words, sound, tones[tone]])).digest("hex").slice(0, 16);
  return { name: `${name}.wav`, words, tone };
});
if (process.argv[2]) {
  // Take over recordings made before raw/ existed: node record.mjs <folder with 00.wav, 01.wav ...>
  files.forEach((f, i) => fs.copyFileSync(`${process.argv[2]}/${String(i).padStart(2, "0")}.wav`, `raw/${f.name}`));
}
const missing = files.filter((f) => !fs.existsSync(`raw/${f.name}`));
if (missing.length) {
  const tts = await KokoroTTS.from_pretrained("onnx-community/Kokoro-82M-v1.0-ONNX", { dtype: "fp32", device: "cpu" });
  tts._validate_voice = () => "a"; // our own mixes are not on its list; "a" is American pronunciation
  for (const { name, words, tone } of missing) {
    const audio = await tts.generate(words, { voice: `her_${tone}`, speed: tones[tone].speed });
    // Save under another name first, so that an interrupted recording is never taken for a finished one.
    await audio.save(`raw/unfinished.wav`);
    fs.renameSync("raw/unfinished.wav", `raw/${name}`);
  }
}
fs.writeFileSync("raw/index.json", JSON.stringify(files.map((f) => f.name)));
console.log(`${lines.length} lines, ${missing.length} newly recorded`);
