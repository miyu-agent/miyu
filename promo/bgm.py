#!/usr/bin/env python3
"""铺底音：全部用 numpy 现场合成（铺底和弦、轻琶音、低音、转场的气流声、开场和收尾的铃音），不依赖任何素材。
写 bgm.wav（立体声 44.1kHz），再和 bibibobo 的 blips.wav 混成 sound.wav。"""
import json
import wave
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
TL = json.loads((HERE / "timeline.json").read_text())
SR = 44100
DUR = TL["dur"]
N = int(SR * DUR)
rng = np.random.default_rng(11)

LEFT = np.zeros(N)
RIGHT = np.zeros(N)


def hz(m):
    return 440.0 * 2 ** ((m - 69) / 12)


def add(sig, start, pan=0.0, gain=1.0):
    """pan: -1 左，1 右。"""
    i = int(start * SR)
    if i >= N:
        return
    sig = sig[: N - i] * gain
    LEFT[i : i + len(sig)] += sig * np.sqrt(0.5 * (1 - pan))
    RIGHT[i : i + len(sig)] += sig * np.sqrt(0.5 * (1 + pan))


def bell(m, dur=1.4, tau=0.35):
    t = np.arange(int(dur * SR)) / SR
    f = hz(m)
    s = np.sin(2 * np.pi * f * t) + 0.35 * np.sin(2 * np.pi * 2 * f * t) * np.exp(-t * 4) + 0.12 * np.sin(2 * np.pi * 3.01 * f * t) * np.exp(-t * 7)
    return s * np.exp(-t / tau) * np.minimum(1, t * 300)


def pad(m, dur, attack=1.3, release=1.9):
    n = int((dur + release) * SR)
    t = np.arange(n) / SR
    env = np.minimum(1, t / attack) ** 1.5
    rel = np.clip((dur + release - t) / release, 0, 1) ** 1.5
    env = env * rel
    f = hz(m)
    a = np.sin(2 * np.pi * f * 0.9985 * t) + 0.22 * np.sin(2 * np.pi * 2 * f * 0.9985 * t) + 0.08 * np.sin(2 * np.pi * 3 * f * t)
    b = np.sin(2 * np.pi * f * 1.0015 * t) + 0.22 * np.sin(2 * np.pi * 2 * f * 1.0015 * t) + 0.08 * np.sin(2 * np.pi * 3 * f * t)
    trem = 1 + 0.08 * np.sin(2 * np.pi * 0.23 * t + m)
    return a * env * trem, b * env * trem


def pluck(m, dur=0.7, tau=0.16):
    t = np.arange(int(dur * SR)) / SR
    f = hz(m)
    return (np.sin(2 * np.pi * f * t) + 0.2 * np.sin(2 * np.pi * 2 * f * t)) * np.exp(-t / tau) * np.minimum(1, t * 400)


def bass(m, dur):
    n = int(dur * SR)
    t = np.arange(n) / SR
    f = hz(m)
    env = np.minimum(1, t / 0.06) * np.clip((dur - t) / 0.5, 0, 1)
    return (np.sin(2 * np.pi * f * t) + 0.18 * np.sin(2 * np.pi * 2 * f * t)) * env


def whoosh(dur=0.7, f0=300, f1=3200, gain=1.0):
    """带通噪声，中心频率从 f0 滑到 f1。"""
    n = int(dur * SR)
    x = rng.normal(0, 1, n)
    y = np.zeros(n)
    lp = bp = 0.0
    for i in range(n):
        fc = f0 * (f1 / f0) ** (i / n)
        f = 2 * np.sin(np.pi * min(fc, SR / 6.5) / SR)
        hp = x[i] - lp - bp / 2.2
        bp += f * hp
        lp += f * bp
        y[i] = bp
    t = np.arange(n) / n
    return y * np.sin(np.pi * t) ** 2 * gain


# ---- 和弦进行：C – Am7 – Fmaj7 – G，每个 4 秒 ----
CHORDS = [
    {"pad": [48, 55, 60, 64, 67], "arp": [72, 76, 79, 84], "bass": 36},
    {"pad": [45, 52, 57, 60, 64, 67], "arp": [69, 72, 76, 79], "bass": 33},
    {"pad": [41, 48, 53, 57, 60, 64], "arp": [69, 72, 77, 81], "bass": 29},
    {"pad": [43, 50, 55, 59, 62, 67], "arp": [71, 74, 79, 83], "bass": 31},
]
BAR = 4.0
MUSIC_IN, MUSIC_OUT = TL["scenes"]["s2"]["start"], TL["scenes"]["s7"]["start"]

for k in range(int(DUR / BAR) + 1):
    c = CHORDS[k % 4]
    t0 = k * BAR
    for j, m in enumerate(c["pad"]):
        a, b = pad(m, BAR)
        add(a, t0, -0.5, 0.030)
        add(b, t0, 0.5, 0.030)
    if MUSIC_IN <= t0 < MUSIC_OUT:
        add(bass(c["bass"], BAR - 0.15), t0, 0, 0.085)
        for s in range(int(BAR / 0.25)):
            ts = t0 + s * 0.25
            if ts < MUSIC_IN or ts >= MUSIC_OUT:
                continue
            m = c["arp"][(s * 3) % 4] if s % 2 else c["arp"][(s // 2) % 4]
            fade = min(1.0, (ts - MUSIC_IN) / 3.0, (MUSIC_OUT - ts) / 3.0)
            add(pluck(m), ts, 0.55 if s % 2 else -0.55, 0.030 * fade)

# ---- 转场气流声 ----
for name, s in TL["scenes"].items():
    if name in ("s1",):
        continue
    w = whoosh()
    w = w / (np.abs(w).max() + 1e-9) * 0.05
    add(w, s["start"] - 0.35, -0.3, 1.0)
    add(np.roll(w, 400), s["start"] - 0.35, 0.3, 1.0)

# ---- 开场与收尾的铃音 ----
for i, m in enumerate([72, 76, 79, 84]):
    add(bell(m), 0.35 + i * 0.1, -0.4 + i * 0.27, 0.055)
for i, m in enumerate([67, 72, 76, 79, 84]):
    add(bell(m, 2.4, 0.7), TL["scenes"]["s7"]["start"] + 0.3 + i * 0.12, -0.5 + i * 0.25, 0.05)

# ---- 收尾淡出 ----
t = np.arange(N) / SR
fade = np.clip((DUR - 0.15 - t) / 1.6, 0, 1) ** 1.2 * np.clip(t / 0.4, 0, 1)
LEFT *= fade
RIGHT *= fade


def read_mono(path):
    with wave.open(str(path), "rb") as w:
        assert w.getnchannels() == 1 and w.getframerate() == SR
        a = np.frombuffer(w.readframes(w.getnframes()), dtype=np.int16).astype(np.float64) / 32768.0
    return np.pad(a, (0, max(0, N - len(a))))[:N]


blips = read_mono(HERE / "blips.wav")
blips = blips / (np.abs(blips).max() + 1e-9) * 0.62

# 铺底压低：让说话声清楚
bgm = np.stack([LEFT, RIGHT])
bgm = bgm / (np.sqrt((bgm**2).mean()) + 1e-9) * 0.040
mix = bgm + blips[None, :]
peak = np.abs(mix).max()
if peak > 0.95:
    mix *= 0.95 / peak


def write_stereo(path, x):
    pcm = np.clip(x.T * 32767, -32768, 32767).astype(np.int16)
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


write_stereo(HERE / "bgm.wav", bgm)
write_stereo(HERE / "sound.wav", mix)
rms = lambda x: 20 * np.log10(np.sqrt((x**2).mean()) + 1e-12)
print(f"bgm.wav  rms {rms(bgm):.1f} dBFS  peak {np.abs(bgm).max():.3f}")
print(f"sound.wav rms {rms(mix):.1f} dBFS  peak {np.abs(mix).max():.3f}")
