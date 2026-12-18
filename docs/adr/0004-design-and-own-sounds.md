# ADR 0004: "Ink & kaya" design and Kiai's own synthesized sounds

## Status

Accepted, 2026-12-16. Extends ADR 0003. The sound part (Kaya and Kosmos sets) is superseded by ADR 0005, the design part by ADR 0006.

## Context

After v0.1.0 the user found the UI plain and the recorded sounds (Kenney UI and impact packs) cheap: they sound like a video game, not like Go. The app should feel calm and refined ("edel"). No free (CC0) recording of a Go stone on a kaya board could be found; Freesound needs a login and commercial packs are not redistributable.

## Decision

**Design.** One design system in `ui/src/app.css` (tokens + base styles for buttons, inputs, switches, dialogs). Dark warm "ink" surfaces, hairlines instead of boxes, gold only as a fine accent. Typefaces are bundled so every OS looks the same: Inter (UI) and Cormorant Garamond (headings, grades, numbers that matter), both OFL, via the `@fontsource` packages. The logo 気合 is an SVG path from Noto Serif CJK JP (OFL), so no Japanese font is needed. The board is drawn in SVG: kaya wood with a procedural grain, slate and clamshell stones with contact shadows and a short placement animation. Grade colours are muted to fit the palette.

**Sounds.** Kiai ships its own set, synthesized offline by `scripts/synth-sounds.py` (numpy + ffmpeg; modal synthesis, deterministic): `stone_kaya`, `kaya_tick`, `rin`, `bowl_bright`, `koto`, `mokugyo`, `taiko`, `temple_bell`, `bowl_low`, `heartbeat_soft`. They are CC0 like the rest of the library. `coach::KIAI_SOUNDS` lists them; pickers show them first with readable names. The presets use them, and the short names now point to them (`chime` → `rin`, `click` → `mokugyo`, `thud` → `taiko`, `buzz` → `temple_bell`, `heartbeat` → `heartbeat_soft`, `stone` → `stone_kaya`), so existing configs sound better without changes. The Kenney recordings stay in the library for configs that name them.

The stone sound gets a small random variation of rate (±3 %) and gain (±12 %) per stone so it does not sound mechanical. This is presentation in the player, not cue resolution.

**Kosmos set (addendum).** The user found the kaya set too plain and asked for something "cosmic". A second set, `cosmos_*` (`coach::COSMOS_SOUNDS`), is synthesized by the same script: stereo, FM glass bells with a slowly fading-in octave halo, tones that glide, sub pulses with 2nd/3rd harmonics (audible on laptop speakers), and a wide space made of two decorrelated noise tails. Each sound is the twin of one kaya sound. The config key `sound_set` (`kaya` | `cosmos`) swaps them during cue resolution in Rust (`coach::sound_in_set`), so presets and user configs need no second copy. The settings screen and the main panel have a switch.

## Consequences

- New UI dependencies: `@fontsource-variable/inter`, `@fontsource/cormorant-garamond` (fonts only, ~0.5 MB in the bundle).
- Changing a Kiai sound means editing and rerunning the script, then committing the `.ogg`. The script needs numpy and ffmpeg with libvorbis; the app does not.
- Users can still use their own recordings (e.g. a real stone) as custom sound files.
