# Sound lab: candidate sound sets (2026-12-17)

The synthesized sets (Kaya, Kosmos; `scripts/synth-sounds.py`) were rejected.
These are five sets built from **real recordings**, plus four heartbeat
variants. All of them ship in the app (ADR 0005): `out/<n>-<set>/<role>.ogg`
becomes `ui/static/sounds/<set>_<role>.ogg` (goban, temple, crystal, mist,
silence), and the heartbeats A–D become `heartbeat_natural`, `heartbeat_low`,
`heartbeat_body`, `heartbeat_far`. The heartbeats inside the sets are not
shipped. After a rebuild, copy the files over by those names.

## Listen

```bash
python3 -m http.server 8765 --directory sound-lab   # from the repo root
# open http://127.0.0.1:8765/index.html
```

(`fetch()` does not work from `file://`, so a local server is needed.)

| Set | Character |
|---|---|
| 1 Goban | Close and dry: real stone (KaTrain), crotales, woodblock, tamtam |
| 2 Tempel | Granite, bronze, tamtam in a long stone hall |
| 3 Kristall | Crotales tuned to chords; mistakes turn dissonant and deeper |
| 4 Nebel | Bronze and gongs slowed, deepened, reversed swells, wide space |
| 5 Stille | Only stone, one bronze for brilliant, a low gong for blunders |

Heartbeats (`out/heartbeats/`): A echt, B tief, C Körper (sub layer), D fern.
The heartbeats inside the five sets (pitched wood and gong hits) were judged
"komisch"; use one of A–D instead.

The app ships every set, but only Goban's stone: since WP 4.8 every set plays
`goban_stone`, so the other sets' stones from `build.py` are not copied into
`ui/static/sounds/`. `stones.py` builds that stone in five takes
(`goban_stone`, `goban_stone_2` … `_5`, KaTrain's `stone1`–`stone5`) and the
capture sound (`goban_capture`, KaTrain's `capturing.wav`), in Goban's room and
matched to the same loudness. Shared DSP (room, loudness, limiter) is in
`dsp.py`.

`polish.py` holds the fixes from the sound audit of 2026-12-21, applied to
the shipped files: the reversed swells of `mist_blunder`, `mist_brilliant`,
`mist_urgent`, `temple_blunder` and `temple_inaccuracy` became audible only
after 0.3–3.6 s, so their lead-in is cut to 0.12 s; `temple_mistake` and
`mist_mistake` sat 2.5 dB under their target and are lifted (limiter at
−1 dBFS). Run it again after rebuilding the sets.

`audible.py` (2026-12-23) makes the heartbeats and the urgent cues of Goban,
Temple and Mist audible on small speakers. Nearly all of their energy lay below
200 Hz, so they measured as loud as the rest but were hardly heard on a laptop.
The urgent cue is now two strokes of the set's own bell over the old gong (the
user chose it from three variants), and the heartbeats get overtones.
`--measure` shows how much of every file is left above 400 Hz. Run it only once
on lab files.

## Rebuild

```bash
./fetch-raw.sh                   # ~310 MB into raw/ (gitignored)
python3 build.py raw out         # the five sets (takes ~10 min)
python3 stones.py raw out        # the stone takes and the capture
python3 polish.py ../ui/static/sounds   # audit fixes on the shipped files
python3 hb.py                    # heartbeats (run from this folder)
# copy the sets and heartbeats to ../ui/static/sounds by the names above, then:
python3 audible.py ../ui/static/sounds  # low cues audible on small speakers
python3 page.py                  # index.html
```

Needs numpy and ffmpeg with libvorbis. Every file is loudness-normalised
(EBU R128, per role: stone −24, excellent −27, brilliant −24, inaccuracy −27,
mistake −24, blunder −21, urgent −26, heartbeat −25 LUFS) and limited to −3 dBFS.

## Sources and licenses

| Source | License | Used for |
|---|---|---|
| University of Iowa Musical Instrument Samples (theremin.music.uiowa.edu/MIS.html): crotales, gongs/tamtams, woodblocks, granite blocks, claves | "freely available … used for any projects, without restrictions" | most sounds |
| KaTrain `katrain/sounds/stone*.wav` (stone sounds by Jordan Seaward) | MIT (Copyright 2020 Sander Land and other authors) | stone in Goban, Stille |
| Sabaki `data/*.mp3` | MIT (repo license; origin of the recordings undocumented) | stone in Nebel |
| OpenGameArt "Heartbeat sounds" by bart | CC0 | heartbeats A–D |

Not usable: OGS sounds (excluded from its AGPL license by `assets/LICENSE`).
When a set ships, its sources go into `ui/static/sounds/CREDITS.md` (the MIT
notice is required for KaTrain/Sabaki files).
