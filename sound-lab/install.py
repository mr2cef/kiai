#!/usr/bin/env python3
"""Copy a chosen sound-lab set into the app's sound library.

Each role replaces the Kiai sound that the presets use for it, so every
preset and alias keeps working without a config change.

    python3 sound-lab/install.py goban hb=b              # whole set + heartbeat B
    python3 sound-lab/install.py tempel stone=goban hb=a  # mix: stone from Goban

Sets: goban, tempel, kristall, nebel, stille. Heartbeats: a, b, c, d.
A role the base set leaves out (Stille) must be given from another set.
Run from the repo root after `build.py` and `hb.py`.
"""

import shutil
import sys
from pathlib import Path

LAB = Path(__file__).resolve().parent / "out"
DEST = Path(__file__).resolve().parent.parent / "ui" / "static" / "sounds"

SETS = {"goban": "1-goban", "tempel": "2-tempel", "kristall": "3-kristall",
        "nebel": "4-nebel", "stille": "5-stille"}
HEARTBEATS = {"a": "a-echt", "b": "b-tief", "c": "c-koerper", "d": "d-fern"}

# role -> Kiai library name the presets play for it
ROLE_TARGET = {
    "stone": "stone_kaya",
    "excellent": "rin",
    "brilliant": "bowl_bright",
    "inaccuracy": "mokugyo",
    "mistake": "taiko",
    "blunder": "temple_bell",
    "urgent": "bowl_low",
    "heartbeat": "heartbeat_soft",
}


def main(args: list[str]) -> None:
    if not args or args[0] not in SETS:
        sys.exit(__doc__)
    sources = {role: LAB / SETS[args[0]] / f"{role}.ogg" for role in ROLE_TARGET}
    for arg in args[1:]:
        role, _, value = arg.partition("=")
        if role == "hb" and value in HEARTBEATS:
            sources["heartbeat"] = LAB / "heartbeats" / f"{HEARTBEATS[value]}.ogg"
        elif role in ROLE_TARGET and value in SETS:
            sources[role] = LAB / SETS[value] / f"{role}.ogg"
        else:
            sys.exit(f"unknown argument {arg!r}\n{__doc__}")
    missing = [r for r, p in sources.items() if not p.exists()]
    if missing:
        sys.exit(f"no file for {', '.join(missing)}: pick them from another set")
    for role, src in sources.items():
        dst = DEST / f"{ROLE_TARGET[role]}.ogg"
        shutil.copyfile(src, dst)
        print(f"{role:11} {src.relative_to(LAB.parent)} -> {dst.name}")


if __name__ == "__main__":
    main(sys.argv[1:])
