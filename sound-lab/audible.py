"""Makes the low cues audible on small speakers, applied to the shipped files.

The heartbeats and three urgent cues lay almost entirely below 200 Hz. They
measured as loud as the other cues, but laptop speakers hardly play them.

- Urgent (Goban, Temple, Mist): two strokes of the set's own bell, an octave
  down, over the old gong, which alone had no attack and stayed below 400 Hz.
- Heartbeats: overtones of the same beat (soft saturation; the ear hears the
  low tone in them).

Both are levelled by what is left above the frequencies small speakers lose.

Usage: python3 audible.py <sounds dir> [--measure]   (edits files in place)
Run it once on files from the lab: a second run would change them again.
"""
import re, subprocess, sys, pathlib
import numpy as np
import dsp

DIR = pathlib.Path(sys.argv[1])
CUT = 400.0  # Hz, below this a small speaker has little to say
HEART_CUT = 200.0  # Hz, for the heartbeats, which should stay dark
TOP = 1400.0  # Hz, no added overtones above this
# Loudest 400 ms above the cut, in LUFS. Most other cues lie around -20 to -27.
# The heartbeat was chosen by ear against a stronger version.
URGENT = {"goban": -18.0, "temple": -18.0, "mist": -18.0}
HEART = {"heartbeat_natural": -28.0, "heartbeat_low": -28.0,
         "heartbeat_body": -28.0, "heartbeat_far": -30.0}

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

def small(x, cut=CUT):
    return momentary(band(x, low=cut))

def overtones(x, drive=4.0, bias=0.35):
    """What saturating the low band adds between HEART_CUT and TOP."""
    low = band(x, high=300)
    # Even out the level first, so the tail gets overtones as well as the hit.
    w = int(0.03 * dsp.SR)
    env = np.sqrt(np.convolve((low ** 2).mean(1), np.hanning(w) / np.hanning(w).sum(), "same"))
    y = low / np.maximum(env, env.max() * 0.05)[:, None]
    y = np.tanh(drive * (y / 2 + bias)) - np.tanh(drive * bias)
    return band(y * env[:, None], low=HEART_CUT, high=TOP)

def urgent(gong, bell, target):
    stroke = dsp.cut(dsp.pitch(dsp.trim(bell, -30), -12), 2.6, 2.0)
    x = dsp.mix((0, stroke, 1), (0.3, stroke, 1))
    for _ in range(4):
        x = dsp.limit(x * 10 ** ((target - small(x)) / 20), -1)
    return dsp.limit(dsp.mix((0, x, 1), (0, dsp.cut(gong, len(x) / dsp.SR, 1.0), 0.6)), -1)

def heart(x, target):
    o = overtones(x)
    o *= 10 ** ((target - small(o, HEART_CUT)) / 20)
    for _ in range(4):
        y = dsp.limit(x + o, -1)
        o *= 10 ** ((target - small(y, HEART_CUT)) / 20)
    return y

def main():
    if "--measure" in sys.argv:
        for p in sorted(DIR.glob("*.ogg")):
            x = load(p.stem)
            print(f"{p.stem:20} all {momentary(x):6.1f}  above {CUT:.0f} Hz {small(x):6.1f}  peak {20*np.log10(np.abs(x).max()):5.1f}")
        return
    made = {f"{s}_urgent": urgent(load(f"{s}_urgent"), load(f"{s}_excellent"), t) for s, t in URGENT.items()}
    made |= {name: heart(load(name), t) for name, t in HEART.items()}
    for name, y in made.items():
        cut = HEART_CUT if name in HEART else CUT
        print(f"{name:20} above {cut:.0f} Hz {small(load(name), cut):6.1f} -> {small(y, cut):6.1f}   all {momentary(load(name)):6.1f} -> {momentary(y):6.1f}")
        dsp.save(y, DIR / f"{name}.ogg")

if __name__ == "__main__":
    main()
