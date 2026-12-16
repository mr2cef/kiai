# Checklist: `design/refresh`

Things to check by hand before this branch goes into `main`. Automated
tests are green; these need eyes and ears. Delete this file when the PR
is merged.

Start: `pnpm tauri dev` (after `pnpm install` and `scripts/fetch-katago.sh`).

## Kosmos sound set

Switch: side panel, bottom, **Kaya | Kosmos** (or Settings → Sound).
Preset **Full** plays a sound for every grade. The ▶ buttons in Settings
play each grade's real cue. Headphones show the stereo width best.

- [ ] Stone (`cosmos_stone`): pleasant over a whole game, or tiring? Too long (1.5 s tail)?
- [ ] Brilliant (`cosmos_bloom`): rising glass chord. Too long or too sweet?
- [ ] Excellent (`cosmos_chime`): glass bell turning in space.
- [ ] Good (`cosmos_tick`, Full only): tiny glass spark.
- [ ] Inaccuracy (`cosmos_drift`): tone sinking a minor third. Is the warning clear enough?
- [ ] Mistake (`cosmos_pulse`, plays twice): sub pulse with a metallic tone.
- [ ] Blunder (`cosmos_void`): falling sub, dark bell, wind. Too dark or too long (5 s)?
- [ ] Urgent (`cosmos_swell`, turn on in Settings → urgent cue): swelling pad and ping.
- [ ] Heartbeat (`cosmos_heartbeat`, Intuition preset): at fast bpm, does the tail smear?
- [ ] Laptop speakers: are pulse, void and heartbeat still audible?
- [ ] Loudness: Kaya and Kosmos about equally loud?
- [ ] The set survives an app restart and a preset switch.

Changing a sound: edit `scripts/synth-sounds.py`, then
`python3 scripts/synth-sounds.py cosmos_<name>` (needs numpy and ffmpeg
with libvorbis), commit the `.ogg`.

## Kaya sound set

- [ ] Still "fad"? Keep it as the default, or make Kosmos the default?

## End of game (dead stones)

- [ ] Play until both pass while a dead stone is still on the board (e.g. 9×9,
      a lone stone in the opponent's area). Status shows "KataGo is counting".
- [ ] The board then shows territory and marks the dead stone. Is the result correct?
- [ ] Undo after the count: territory disappears, the game goes on.
- [ ] Resignation: no count, result as before.

## Board

- [ ] Ko: after a ko capture, a small square marks the point. It cannot be
      clicked and no ghost stone shows. The mark disappears after a ko threat.
- [ ] Stones slightly off their intersections: natural, or sloppy? (9, 13, 19)
- [ ] OS setting "reduce motion": no placement or flash animation.

## Still to do (UX)

- [ ] Confirmation before resigning
- [ ] End-of-game card (result, "Review this game", "New game")
- [ ] Keyboard shortcuts, the same in play and review, with a `?` help overlay
- [ ] Notice on the board when KataGo passes
- [ ] Open the PR `design/refresh` → `main`
