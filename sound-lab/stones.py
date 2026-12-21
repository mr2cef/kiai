"""Builds the stone sounds every set shares (WP 4.8 and after): five takes of
a real stone on a board and the sound of a capture, all from KaTrain (MIT),
in Goban's close, dry room and loudness-matched.

Usage: python3 stones.py <raw dir with kt_stone1-5.wav, kt_capturing.wav> <out dir>
Writes goban_stone.ogg, goban_stone_2.ogg … goban_stone_5.ogg, goban_capture.ogg.
"""
import sys, pathlib
import dsp
from dsp import norm, reverb, save, tail_trim, trim

RAW = pathlib.Path(sys.argv[1]); OUT = pathlib.Path(sys.argv[2])
ROOM = dict(t60=0.6, wet=0.12, bright=7000, dark=2500)  # as Goban in build.py
# stone3 stays the first take, so goban_stone sounds as before.
TAKES = ["kt_stone3", "kt_stone1", "kt_stone2", "kt_stone4", "kt_stone5"]
dsp.TARGET["capture"] = dsp.TARGET["stone"] - 2  # a bit behind the stone

def build(src, role):
    x = trim(dsp.load(RAW / f"{src}.wav"), -40)
    return dsp.level(tail_trim(norm(reverb(x, **ROOM), -6)), role)

# The limiter keeps these short clicks below their target, each by a
# different amount; turn every take down to the quietest so they match.
takes = [build(src, "stone") for src in TAKES]
floor = min(dsp.loudness(x) for x in takes)
for i, x in enumerate(takes):
    x = x * 10 ** ((floor - dsp.loudness(x)) / 20)
    name = "goban_stone" if i == 0 else f"goban_stone_{i + 1}"
    save(x, OUT / f"{name}.ogg")
    print(f"{name}: {dsp.loudness(x):.1f} LUFS, {len(x) / dsp.SR:.2f} s")
cap = build("kt_capturing", "capture")
cap = cap * 10 ** ((min(floor - 1, dsp.loudness(cap)) - dsp.loudness(cap)) / 20)
save(cap, OUT / "goban_capture.ogg")
print(f"goban_capture: {dsp.loudness(cap):.1f} LUFS, {len(cap) / dsp.SR:.2f} s")
