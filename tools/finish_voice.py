"""Finishes the recordings (depth, warmth, loudness) and writes voice/*.wav and src/voice_clips.rs."""
import json, pathlib
import numpy as np
from scipy import signal
from scipy.io import wavfile

LOUD = {"Angry": 0.14, "Happy": 0.1, "Annoyed": 0.095, "Sad": 0.055, "Disappointed": 0.07}
# Percent of the length: more is deeper and slower. 106 is about one semitone.
DEEPER = {"Angry": 104, "Happy": 102, "Sad": 107, "Disappointed": 107}
# How much the sharp sounds are softened: anger keeps its edge.
SOFT = {"Angry": 0.2, "Annoyed": 0.35, "Happy": 0.4, "Sad": 0.7, "Disappointed": 0.65}
raw, out = pathlib.Path("tools/kokoro/raw"), pathlib.Path("voice")
lines = json.loads((out / "lines.json").read_text(encoding="utf-8"))
names = json.loads((raw / "index.json").read_text())
assert len(names) == len(lines), "run record.mjs first"
sounds = []
for i, line in enumerate(lines):
    rate, x = wavfile.read(raw / names[i])
    x = x.astype(np.float64)
    x /= np.abs(x).max()
    x = signal.resample_poly(x, DEEPER.get(line["tone"], 106), 100)
    x = signal.sosfilt(signal.butter(2, 60, "high", fs=rate, output="sos"), x)
    x += 0.35 * signal.sosfilt(signal.butter(2, 300, "low", fs=rate, output="sos"), x)
    soft = SOFT.get(line["tone"], 0.55)
    x = (1 - soft) * x + soft * signal.sosfilt(signal.butter(1, 3500, "low", fs=rate, output="sos"), x)
    level = np.sqrt(np.convolve(x**2, np.ones(480) / 480, "same"))
    heard = np.flatnonzero(level > 0.012)
    x = x[max(heard[0] - 900, 0) : heard[-1] + 3000]
    fade = np.linspace(0, 1, 400)
    x[:400] *= fade
    x[-400:] *= fade[::-1]
    x *= LOUD.get(line["tone"], 0.082) / np.sqrt(np.mean(x[np.abs(x) > 0.01] ** 2))
    x = np.where(np.abs(x) > 0.6, np.sign(x) * (0.6 + 0.35 * np.tanh((np.abs(x) - 0.6) / 0.35)), x)  # round off peaks
    sounds.append((rate, (x * 32767).astype("<i2")))
# Only now that everything worked, replace the old recordings.
for old in out.glob("*.wav"):
    old.unlink()
rows = []
for i, (line, (rate, x)) in enumerate(zip(lines, sounds)):
    name = f"{i:02}-{line['tone'].lower()}.wav"
    wavfile.write(out / name, rate, x)
    rows.append(f"    ({json.dumps(line['text'], ensure_ascii=False)}, include_bytes!(\"../voice/{name}\")),\n")
pathlib.Path("src/voice_clips.rs").write_text("// Written by tools/finish_voice.py\npub static CLIPS: &[(&str, &[u8])] = &[\n" + "".join(rows) + "];\n", encoding="utf-8", newline="\n")
print(len(rows), "lines finished,", sum(f.stat().st_size for f in out.glob("*.wav")) // 1024, "KB")
