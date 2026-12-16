#!/usr/bin/env python3
"""Synthesizes Kiai's own sound set (ADR 0004) into ui/static/sounds/.

Modal synthesis: every sound is a sum of exponentially decaying partials
(bowls, bells, wood, membranes), shaped by a mallet attack, placed in a
small wooden room by a synthetic impulse response. Deterministic (fixed
seed), so the output is reproducible. Needs numpy and ffmpeg (libvorbis).

    python3 scripts/synth-sounds.py [--out DIR] [--wav]
"""

import argparse
import pathlib
import subprocess
import sys
import tempfile
import wave

import numpy as np

SR = 48_000
rng = np.random.default_rng(19)


# ---------------------------------------------------------------- helpers


def t(dur: float) -> np.ndarray:
    return np.arange(int(dur * SR)) / SR


def decay(tt: np.ndarray, t60: float) -> np.ndarray:
    """Exponential decay reaching -60 dB after t60 seconds."""
    return np.exp(-6.9078 * tt / t60)


def mode(tt, freq, amp, t60, beat=0.0, phase=None):
    """One partial; with `beat`, a split pair that beats slowly (as in
    real bowls and bells, whose modes come in near-degenerate pairs)."""
    ph = rng.uniform(0, 2 * np.pi) if phase is None else phase
    env = amp * decay(tt, t60)
    if beat:
        return env * 0.5 * (
            np.sin(2 * np.pi * (freq - beat / 2) * tt + ph)
            + np.sin(2 * np.pi * (freq + beat / 2) * tt + ph * 1.3)
        )
    return env * np.sin(2 * np.pi * freq * tt + ph)


def attack(tt, ms):
    """Mallet contact: raised-cosine onset over `ms` milliseconds."""
    a = np.clip(tt / (ms / 1000), 0, 1)
    return 0.5 - 0.5 * np.cos(np.pi * a)


def bandpass(x, lo, hi, slope=2.0):
    """Gentle FFT band-pass (Butterworth-like magnitude, zero phase)."""
    n = len(x)
    f = np.fft.rfftfreq(n, 1 / SR)
    h = np.ones_like(f)
    if lo:
        h *= 1 / np.sqrt(1 + (lo / np.maximum(f, 1e-3)) ** (2 * slope))
    if hi:
        h *= 1 / np.sqrt(1 + (f / hi) ** (2 * slope))
    return np.fft.irfft(np.fft.rfft(x) * h, n)


def noise(dur):
    return rng.standard_normal(int(dur * SR))


def fade_out(x, ms):
    n = min(len(x), int(ms / 1000 * SR))
    x = x.copy()
    x[-n:] *= np.cos(np.linspace(0, np.pi / 2, n)) ** 2
    return x


def room(x, rt60=0.9, wet=0.12, pre_ms=9):
    """A small wooden room: decaying, darkening noise as impulse response."""
    tt = t(rt60 * 1.2)
    ir = noise(len(tt) / SR) * decay(tt, rt60)
    ir = bandpass(ir, 150, 5000, 1.0)
    # high frequencies die faster
    ir = 0.6 * ir + 0.4 * bandpass(ir, 0, 1500, 1.0)
    ir /= np.sqrt(np.sum(ir**2))
    pre = np.zeros(int(pre_ms / 1000 * SR))
    ir = np.concatenate([pre, ir])
    n = len(x) + len(ir)
    y = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(ir, n), n)[: len(x) + len(ir)]
    out = np.concatenate([x, np.zeros(len(ir))]) * (1 - wet) + y * wet * 3.0
    return fade_out(trim(out, -60), 80)


def trim(x, floor_db=-70):
    lim = np.max(np.abs(x)) * 10 ** (floor_db / 20)
    idx = np.nonzero(np.abs(x) > lim)[0]
    return x[: idx[-1] + 1] if len(idx) else x


def normalize(x, loud_db=-15.0, peak_db=-1.0):
    """Level by the loudest 50 ms window (rough loudness), capped by peak."""
    w = int(0.05 * SR)
    p = np.convolve(x**2, np.ones(w) / w, mode="valid")
    rms = np.sqrt(np.max(p)) if len(p) else np.sqrt(np.mean(x**2))
    g = 10 ** (loud_db / 20) / max(rms, 1e-9)
    g = min(g, 10 ** (peak_db / 20) / np.max(np.abs(x)))
    return x * g


# ----------------------------------------------------------------- sounds


def singing_bowl(f0, dur, hardness_ms, bright=1.0):
    """Struck singing bowl: partials ~1 : 2.71 : 5.1 : 8.1 : 11.6."""
    tt = t(dur)
    parts = [
        (1.00, 1.00, dur * 1.6, 0.9),
        (2.71, 0.55 * bright, dur * 0.9, 1.7),
        (5.10, 0.26 * bright, dur * 0.5, 2.6),
        (8.10, 0.12 * bright, dur * 0.3, 3.4),
        (11.6, 0.05 * bright, dur * 0.18, 4.1),
    ]
    x = sum(mode(tt, f0 * r, a, d, b) for r, a, d, b in parts)
    # felt mallet: soft thump under the ring
    thump = bandpass(noise(dur), 80, 900) * decay(tt, 0.05) * 0.15
    return fade_out((x + thump) * attack(tt, hardness_ms), 400)


def rin(f0, dur):
    """Small Buddhist rin bell, struck with a padded stick."""
    tt = t(dur)
    parts = [
        (1.000, 1.00, dur * 1.3, 1.1),
        (2.320, 0.45, dur * 0.8, 2.0),
        (4.250, 0.22, dur * 0.45, 2.9),
        (6.630, 0.10, dur * 0.25, 3.7),
        (9.380, 0.04, dur * 0.12, 0),
    ]
    x = sum(mode(tt, f0 * r, a, d, b) for r, a, d, b in parts)
    tick = bandpass(noise(dur), 2000, 9000) * decay(tt, 0.006) * 0.25
    return fade_out((x + tick) * attack(tt, 1.2), 300)


def temple_bell(f0, dur):
    """Dark bonsho-like strike: a wooden log against bronze."""
    tt = t(dur)
    parts = [
        (0.50, 0.55, dur * 1.8, 0.35),  # hum tone below the strike note
        (1.00, 1.00, dur * 1.2, 0.8),
        (1.19, 0.45, dur * 0.9, 1.1),  # minor third: the sombre colour
        (1.50, 0.40, dur * 0.7, 1.4),
        (2.00, 0.30, dur * 0.55, 1.9),
        (2.51, 0.18, dur * 0.35, 2.4),
        (3.36, 0.10, dur * 0.22, 3.0),
        (4.40, 0.05, dur * 0.14, 0),
    ]
    x = sum(mode(tt, f0 * r, a, d, b) for r, a, d, b in parts)
    log = bandpass(noise(dur), 60, 700) * decay(tt, 0.07) * 0.35
    return fade_out((x + log) * attack(tt, 6), 700)


def wood_knock(freqs, dur, click=0.4, t60s=None):
    """Hollow wood (mokugyo, kaya tick): few short modes + contact click."""
    tt = t(dur)
    t60s = t60s or [0.18, 0.09, 0.05, 0.03]
    amps = [1.0, 0.45, 0.25, 0.12]
    x = sum(mode(tt, f, a, d) for f, a, d in zip(freqs, amps, t60s))
    c = bandpass(noise(dur), 1500, 8000) * decay(tt, 0.004) * click
    return fade_out((x + c) * attack(tt, 0.6), 30)


def taiko(f0, dur):
    """Large drum: circular-membrane modes, falling pitch, skin slap."""
    tt = t(dur)
    glide = f0 * (1 + 0.35 * np.exp(-tt / 0.04))
    phase = 2 * np.pi * np.cumsum(glide) / SR
    ratios = [(1.0, 1.0, 0.9), (1.59, 0.35, 0.45), (2.14, 0.2, 0.3), (2.30, 0.15, 0.25)]
    x = sum(a * decay(tt, d) * np.sin(r * phase) for r, a, d in ratios)
    slap = bandpass(noise(dur), 100, 2500) * decay(tt, 0.035) * 0.45
    body = bandpass(noise(dur), 40, 220) * decay(tt, 0.25) * 0.25
    return fade_out((x + slap + body) * attack(tt, 2.0), 80)


def stone_on_kaya(dur=0.45):
    """A slate stone snapped onto a thick kaya board: the crisp contact
    click of the stone, the board's wooden body and a tiny second contact
    as the stone settles."""
    tt = t(dur)

    def hit(gain, bright):
        click = bandpass(noise(dur), 1800, 9000 * bright) * decay(tt, 0.0035)
        stone = sum(
            mode(tt, f, a, d)
            for f, a, d in [(3150, 0.5, 0.030), (4870, 0.32, 0.022), (7300, 0.16, 0.015)]
        )
        board = sum(
            mode(tt, f, a, d)
            for f, a, d in [
                (182, 0.55, 0.11),
                (338, 0.80, 0.09),
                (530, 0.70, 0.07),
                (790, 0.45, 0.05),
                (1130, 0.32, 0.04),
                (1640, 0.18, 0.03),
            ]
        )
        return gain * (0.9 * click + 0.45 * stone * bright + board) * attack(tt, 0.25)

    x = hit(1.0, 1.0)
    settle = int(0.013 * SR)
    x[settle:] += hit(0.16, 0.6)[:-settle]
    return fade_out(x, 60)


def heartbeat(dur=0.75):
    """Soft, muffled heartbeat (lub-dub) with a little 2nd harmonic so it
    stays audible on laptop speakers."""
    tt = t(dur)

    def beat(f, gain, t0):
        sh = np.clip(tt - t0, 0, None)
        on = (tt >= t0).astype(float)
        fr = f * (1 + 0.5 * np.exp(-sh / 0.02))
        ph = 2 * np.pi * np.cumsum(fr * on) / SR
        env = on * decay(sh, 0.16) * attack(sh, 8)
        thump = bandpass(noise(dur), 30, 260) * env * 0.25
        return gain * (env * (np.sin(ph) + 0.3 * np.sin(2 * ph)) + thump)

    return fade_out(beat(52, 1.0, 0.0) + beat(64, 0.62, 0.21), 120)


def koto(f0, dur):
    """Plucked silk string (Karplus-Strong with a soft pluck)."""
    n = int(dur * SR)
    p = int(SR / f0)
    buf = bandpass(rng.uniform(-1, 1, p * 4), 0, 4000)[:p]
    out = np.zeros(n)
    for i in range(n):
        out[i] = buf[i % p]
        buf[i % p] = 0.4985 * (buf[i % p] + buf[(i + 1) % p])
    tt = t(dur)
    return fade_out(out * attack(tt, 1.5), 300)


# name -> (generator, room rt60, room wet, loudness dB)
SOUNDS = {
    # positive
    "bowl_bright": (lambda: singing_bowl(660, 3.4, 5, 1.0), 1.1, 0.14, -11),
    "rin": (lambda: rin(1245, 2.6), 1.0, 0.12, -13),
    "koto": (lambda: koto(392, 2.0), 0.9, 0.12, -12),
    # neutral
    "kaya_tick": (lambda: wood_knock([2350, 3900, 5600, 7600], 0.12, 0.3, [0.035, 0.02, 0.012, 0.008]), 0.6, 0.08, -18),
    "stone_kaya": (stone_on_kaya, 0.5, 0.07, -10),
    # warnings
    "mokugyo": (lambda: wood_knock([640, 1580, 2820, 4100], 0.4), 0.8, 0.10, -10),
    "taiko": (lambda: taiko(78, 1.1), 1.0, 0.12, -8),
    "temple_bell": (lambda: temple_bell(147, 3.2), 1.3, 0.16, -9),
    # intuition
    "bowl_low": (lambda: singing_bowl(262, 3.4, 9, 0.6), 1.2, 0.14, -10),
    "heartbeat_soft": (heartbeat, 0.4, 0.05, -7),
}


def write_wav(path, x):
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
    with wave.open(str(path), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(SR)
        w.writeframes(pcm.tobytes())


def main():
    ap = argparse.ArgumentParser()
    root = pathlib.Path(__file__).resolve().parent.parent
    ap.add_argument("--out", default=root / "ui" / "static" / "sounds", type=pathlib.Path)
    ap.add_argument("--wav", action="store_true", help="also keep .wav files")
    ap.add_argument("names", nargs="*", help="only these sounds")
    a = ap.parse_args()
    a.out.mkdir(parents=True, exist_ok=True)
    for name, (gen, rt, wet, loud) in SOUNDS.items():
        if a.names and name not in a.names:
            continue
        x = normalize(room(gen(), rt, wet), loud)
        ogg = a.out / f"{name}.ogg"
        with tempfile.TemporaryDirectory() as d:
            wav = pathlib.Path(d) / "x.wav"
            write_wav(wav, x)
            if a.wav:
                write_wav(a.out / f"{name}.wav", x)
            subprocess.run(
                ["ffmpeg", "-loglevel", "error", "-y", "-i", str(wav),
                 "-c:a", "libvorbis", "-q:a", "6", "-map_metadata", "-1", str(ogg)],
                check=True,
            )
        print(f"{ogg.name:22s} {len(x) / SR:5.2f}s  peak {20 * np.log10(np.max(np.abs(x))):5.1f} dBFS")


if __name__ == "__main__":
    sys.exit(main())
