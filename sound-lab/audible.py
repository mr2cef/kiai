"""Makes the low cues audible on small speakers, applied to the shipped files.

The heartbeats and three urgent cues lie almost entirely below 200 Hz. They
measure as loud as the other cues, but laptop speakers hardly play them. This
adds overtones of the same sound (soft saturation; the ear hears the low tone
in them) and sets the level by what is left above 200 Hz.

Usage: python3 audible.py <sounds dir> [--measure]   (edits files in place)
Run it once on files from the lab: a second run would saturate them again.
"""
import re, subprocess, sys, pathlib
import numpy as np
import dsp

DIR = pathlib.Path(sys.argv[1])
CUT = 200.0  # Hz, about where laptop speakers give up
TOP = 1400.0  # Hz, keeps the added overtones dark
# Loudest 400 ms above CUT, in LUFS. The other cues lie around -22 to -28.
URGENT, HEART = -24.0, -28.0
TARGETS = {
    "goban_urgent": URGENT, "temple_urgent": URGENT, "mist_urgent": URGENT,
    "heartbeat_natural": HEART, "heartbeat_low": HEART,
    "heartbeat_body": HEART, "heartbeat_far": HEART - 2,
}

def load(name):
    b = subprocess.run(["ffmpeg", "-v", "error", "-i", str(DIR / f"{name}.ogg"), "-f", "f32le",
                        "-ac", "2", "-ar", str(dsp.SR), "-"], capture_output=True, check=True).stdout
    return np.frombuffer(b, np.float32).reshape(-1, 2).astype(np.float64)

def band(x, low=None, high=None):
    """Fourth-order high-pass at `low` and low-pass at `high`, zero phase."""
    n = len(x) + dsp.SR
    X = np.fft.rfft(x, n, axis=0)
    f = np.maximum(np.fft.rfftfreq(n, 1 / dsp.SR), 1e-3)
    if low: X *= (1 / np.sqrt(1 + (low / f) ** 8))[:, None]
    if high: X *= (1 / np.sqrt(1 + (f / high) ** 8))[:, None]
    return np.fft.irfft(X, n, axis=0)[: len(x)]

def momentary(x):
    """Loudest 400 ms (EBU R128 momentary)."""
    x = np.vstack([x, np.zeros((dsp.SR, 2))])
    r = subprocess.run(["ffmpeg", "-hide_banner", "-v", "verbose", "-f", "f32le", "-ar", str(dsp.SR), "-ac", "2",
                        "-i", "-", "-af", "ebur128=framelog=verbose", "-f", "null", "-"],
                       input=x.astype(np.float32).tobytes(), capture_output=True)
    return max(float(m) for m in re.findall(r"M:\s*(-?[0-9.]+)", r.stderr.decode()))

def small(x):
    return momentary(band(x, low=CUT))

def overtones(x, drive=4.0, bias=0.35):
    """The band above CUT that saturating the low band creates."""
    low = band(x, high=CUT * 1.5)
    # Even out the level first, so the tail gets overtones as well as the hit.
    w = int(0.03 * dsp.SR)
    env = np.sqrt(np.convolve((low ** 2).mean(1), np.hanning(w) / np.hanning(w).sum(), "same"))
    peak = env.max()
    y = low / np.maximum(env, peak * 0.05)[:, None]
    y = np.tanh(drive * (y / 2 + bias)) - np.tanh(drive * bias)
    return band(y * env[:, None], low=CUT, high=TOP)

def main():
    if "--measure" in sys.argv:
        for p in sorted(DIR.glob("*.ogg")):
            x = load(p.stem)
            print(f"{p.stem:20} all {momentary(x):6.1f}  above {CUT:.0f} Hz {small(x):6.1f}  peak {20*np.log10(np.abs(x).max()):5.1f}")
        return
    for name, target in TARGETS.items():
        x = load(name)
        before, full = small(x), momentary(x)
        o = overtones(x)
        o *= 10 ** ((target - small(o)) / 20)
        for _ in range(4):
            y = dsp.limit(x + o, -1)
            o *= 10 ** ((target - small(y)) / 20)
        dsp.save(y, DIR / f"{name}.ogg")
        print(f"{name:20} above {CUT:.0f} Hz {before:6.1f} -> {small(y):6.1f}   all {full:6.1f} -> {momentary(y):6.1f}")

main()
