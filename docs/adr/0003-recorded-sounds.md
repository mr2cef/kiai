# ADR 0003: Recorded CC0 sounds instead of synthesis

## Status

Accepted, 2026-12-14. The library sounds and short names went with ADR 0012.

## Context

M1/M2 synthesized every cue with Web Audio oscillators: no files, no licenses. In the first hands-on test, the user found the sounds poor and asked for real ones that can be chosen per cue.

## Decision

- Ship 58 recordings as `ui/static/sounds/*.ogg` (~0.5 MB). All are CC0: Kenney Interface Sounds, Kenney Impact Sounds, and two heartbeats from OpenGameArt, trimmed to one beat. `CREDITS.md` lists the sources.
- `coach::SOUND_LIBRARY` lists the files, and `SOUND_ALIASES` maps the old names (`chime`, `click`, `thud`, `buzz`, `heartbeat`) plus `stone` to files. Old configs keep working. Rust validates the names and resolves aliases, so the UI only plays a file name or a user path, in line with "cue resolution happens in Rust".
- The synthesizer is removed. `pitch` maps to playback rate.
- New config: `heartbeat.sound` and a `[stone]` section (placement sound, on by default, independent of `mode`).

## Consequences

- Only CC0 sounds go into the library. A non-CC0 sound needs its license recorded and an ADR update.
- Adding a sound means adding the file and its name to `SOUND_LIBRARY`. A test checks that the aliases point into the library.
- On Linux, WebKitGTK needs GStreamer's good plugins to play audio. The `.deb`/`.rpm` declare this dependency.
