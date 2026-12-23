# ADR 0012: One flow for every game, one analysis for every position

## Status

Accepted, 2026-12-23. Changes parts of ADR 0003, 0007 and 0011.

## Context

Kiai had grown the same thing several times: a game against KataGo and one against a friend each had their own way to start, move and end; the game and its review both had KataGo analyse every position (all 9 of 9 in a measured game), so the same move could get two different grades; online games and shared reviews used two connection protocols; and every click in a review built and sent the state twice (about 95 KB each at 240 moves).

## Decision

- **KataGo analyses a position once.** `Session` keeps the analyses by number of moves. The rating, the urgent cue, the AI's reply, the final count and the review all read them. A normal move no longer cancels the analysis that is running, because it is needed as the "before" of the next rating; undo, resigning and a new game do. The review asks KataGo only for what the game has not looked at, or not as closely as the user wants now.
- **Ratings are derived, not stored**, in the game as in the review. Both always show the same grade, and changed thresholds apply at once.
- **One place decides how a game goes on** (`Session::go_on`), after a move by anybody, an undo or a take-back.
- **In an online game only the host's KataGo works.** It sends each analysis along. The guest rates their own moves from it, with their own thresholds and sounds, and needs no running KataGo. If the host's KataGo does not run, nobody gets feedback. This is how shared reviews worked already.
- **One connection protocol.** Games use the `Room` of the shared reviews, for one guest. The code says whether it is for a game or a review, so the wrong dialog can explain it. The ALPN is `kiai/2`: **friends need the same version of Kiai**, and 0.8 cannot connect to newer versions.
- **A friend's review takes the place of the open file**, instead of being a third one. Kiai asks first if there are unsaved changes.
- **State comes as an event only.** Commands do not return it a second time. The review has 11 commands; everything the user does in it is one `Action`, the same as guests send to the host.
- **Fewer settings.** The mode "Delayed", the timing of the signal and 58 single sounds from before the sound sets are gone. The signal waits up to 1.5 s for KataGo's final word, then goes with a first guess. Configs that still have these settings keep everything else.

## Consequences

- The review of a game is there at once.
- On a slow computer a quick player makes KataGo finish the position before, too. The AI's reply never waited for less.
- An online game sends more data: one analysis with the ownership of all points for each move.
- No new dependencies; `crates/net` no longer knows anything about Go.
