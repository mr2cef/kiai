"""Fixes found by the sound audit (2026-12-21), applied to the shipped files.

- Late cues: reversed swells made some cues audible only after 0.3-3.6 s,
  so feedback arrived long after the move. Cut the quiet lead-in so each is
  audible within LEAD s, with a short fade-in that keeps the swell's shape.
- Quiet cues: the limiter (-3 dBFS) held a few transient-heavy cues ~2.5 dB
  under their role's target. Allow -1 dBFS and bring them up.

Usage: python3 polish.py <sounds dir>   (edits the .ogg files in place)
"""
import subprocess, sys, pathlib
import numpy as np
import dsp

DIR = pathlib.Path(sys.argv[1])
LEAD = 0.12  # seconds from start to audible
LATE = ["mist_blunder", "mist_brilliant", "mist_urgent", "temple_blunder", "temple_inaccuracy"]
QUIET = {"temple_mistake": "mistake", "mist_mistake": "mistake"}

def load(name):
    b = subprocess.run(["ffmpeg", "-v", "error", "-i", str(DIR / f"{name}.ogg"), "-f", "f32le",
                        "-ac", "2", "-ar", str(dsp.SR), "-"], capture_output=True, check=True).stdout
    return np.frombuffer(b, np.float32).reshape(-1, 2).astype(np.float64)

def audible_at(x):
    """First sample where the 10 ms envelope reaches -20 dB of its peak."""
    w = int(0.01 * dsp.SR)
    e = np.convolve(np.abs(x).max(1), np.ones(w) / w, "same")
    return int(np.argmax(e > e.max() * 0.1))

for name in LATE:
    x = load(name); before = dsp.loudness(x)
    start = max(0, audible_at(x) - int(LEAD * dsp.SR))
    x = x[start:].copy()
    n = int(LEAD * dsp.SR)
    x[:n] *= np.sin(np.linspace(0, np.pi / 2, n))[:, None] ** 2
    x *= 10 ** ((before - dsp.loudness(x)) / 20)  # keep its loudness
    dsp.save(dsp.limit(x, -1), DIR / f"{name}.ogg")
    print(f"{name}: cut {start / dsp.SR:.2f} s, audible at {audible_at(x) / dsp.SR * 1000:.0f} ms")

for name, role in QUIET.items():
    x = load(name)
    for _ in range(3):
        x = dsp.limit(x * 10 ** ((dsp.TARGET[role] - dsp.loudness(x)) / 20), -1)
    dsp.save(x, DIR / f"{name}.ogg")
    print(f"{name}: {dsp.loudness(x):.1f} LUFS (target {dsp.TARGET[role]})")
