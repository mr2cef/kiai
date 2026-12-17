# Checklist: `design/refresh`

Things to check by hand before this branch goes into `main`. Automated
tests are green; these need eyes and ears. Delete this file when the PR
is merged.

Start: `pnpm tauri dev` (after `pnpm install` and `scripts/fetch-katago.sh`).

## Sounds (ADR 0005)

The synthesized sets were rejected on 2026-12-16. Since 2026-12-17 the app ships
five sets from real recordings and four heartbeats; pick them in the **sound
menu** (speaker icon at the top of the side panel, or the set name at the
bottom).

- [ ] Each set's ▶ demo in the sound menu: which set stays, which can go?
- [ ] Heartbeats Natural / Low / Body / Far: one that is not odd? (Turn it on,
      then play; it follows the win chance, so a bad move speeds it up.)
- [ ] Stone sound over a whole game: pleasant or tiring? Per set.
- [ ] Loudness: cues about as loud as each other, none startling (presets
      play everything at volume 1.0; the balance is in the files).
- [ ] Silence: mistakes show only the marker, no sound. Is that clear enough?
- [ ] The choice survives an app restart and a preset switch.
- [ ] Afterwards: drop the sets nobody wants (files, `SoundSet` variant,
      `SOUND_SETS` entry, CREDITS).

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
