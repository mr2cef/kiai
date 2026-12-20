# ADR 0005: Sound sets from real recordings, and a sound menu

## Status

Accepted, 2026-12-17. Replaces the sound part of ADR 0004 (the synthesized Kaya and Kosmos sets).

## Context

The user judged every synthesized sound (Kaya and Kosmos, `scripts/synth-sounds.py`) as bad and asked for refined, "mystical" sounds, if need be from real recordings. Five candidate sets and four heartbeats were built in `sound-lab/` from recordings with clear licenses (University of Iowa instrument samples, KaTrain and Sabaki stones under MIT, CC0 heartbeats). The user asked to ship all of them and to choose in the app, from a sound menu.

## Decision

- **Roles.** A sound set has eight roles: `stone`, `excellent`, `brilliant`, `inaccuracy`, `mistake`, `blunder`, `urgent`, `heartbeat` (`coach::SET_ROLES`). A config names a role (`sound = "mistake"`) and Rust plays the active set's file for it (`SoundSet::sound`, `coach::sound_in_set`). The presets only name roles, so every preset works with every set.
- **Sets.** `sound_set` is one of `goban` (default), `temple`, `crystal`, `mist`, `silence`. Files are named `<set>_<role>.ogg`. Silence has only `stone`, `brilliant` and `blunder`: other roles resolve to no sound, and visuals stay.
- **Heartbeats.** The heartbeats inside the lab sets were judged odd and are not shipped. Four heartbeats from one CC0 recording are (`heartbeat_natural`, `heartbeat_low`, `heartbeat_body`, `heartbeat_far`). Each set's `heartbeat` role points to one of them; a config can name one directly.
- **Loudness lives in the files.** Every file is normalised to a per-role loudness (EBU R128). The presets therefore use volume 1.0 for every cue, so the app sounds like the lab page. The mistake cue plays once: the recording is already a complete gesture.
- **Old configs keep working.** `kaya` reads as `goban`, `cosmos` as `mist`. The retired synthesized names (`rin`, `taiko`, `cosmos_void` …) map to their roles but are no longer offered. The short names `chime`, `click`, `thud`, `buzz` now point to roles.
- **Sound menu.** A dialog (speaker icon, or the set name in the side panel) chooses the set (with a short demo game per set), the heartbeat (on/off, from the set or one of four, with a demo), the stone sound and the volume. Changes save at once. Per-grade cues stay in the feedback settings.
- `scripts/synth-sounds.py` and the synthesized files are removed.

## Consequences

- The KaTrain and Sabaki stones are MIT: their notices must ship with the files (`ui/static/sounds/CREDITS.md`).
- About 2 MB of sound files. Rebuilding them needs the raw recordings (`sound-lab/fetch-raw.sh`, ~310 MB, not in the repo), numpy and ffmpeg.
- A new set is a new `SoundSet` variant, its files, and an entry in the UI list (`SOUND_SETS` in `soundList.ts`).

## Update 2026-12-20 (WP 4.8)

The user kept all five sets and all four heartbeats, but wants the stone to sound the same everywhere. Every set now plays `goban_stone` for the `stone` role. The files `temple_stone`, `crystal_stone`, `mist_stone` and `silence_stone` are gone; their names stay as retired aliases for the stone role, so saved configs still load. The Sabaki recording was only used for `mist_stone`, so its notice left `CREDITS.md`.
