# ADR 0009: Human-like opponents with KataGo's human net

## Status

Accepted, 2026-12-22. Issue #23.

## Context

Below full strength, the AI looks at a random subset of moves and plays the one KataGo's policy likes best. That mixes strong moves with random oversights, which does not feel like a person. KataGo has a net trained on human games (`b18c384nbt-humanv0`, 99 MB) that predicts what a player of a given rank or period would play.

## Decision

1. **The human net runs next to the main net** (`-human-model`). The main net keeps rating moves, driving the urgent cue and counting.

2. **The reply is a query of its own** (`Query::human`): 1 visit, `includePolicy`, and the overrides `humanSLProfile` and `ignorePreRootHistory: false`. The human net should see the recent moves; the rating query must not change.

3. **The move is drawn at random, weighted by `humanPolicy`** (`coach::ai_styles::pick_human_move`, pure and seeded). Always taking the top move would be stronger than the rank. The human net can pass too early or not at all, so the opponent passes when the main net's best move is a pass, and only then.

4. **Opponents:** human-like (`rank_20k` to `rank_9d`), the same with classic openings (`preaz_…`), and professionals of a period (`proyear_1800` to `proyear_2023`; the form offers four periods). KataGo's own ranks and full strength stay, as they need no download.

5. **The net is an extra, downloaded on demand**, from the new-game form or Settings → Engine. It is pinned as `model-human` in `scripts/katago.lock` and stored with the other nets, but never listed or picked as the main net. Downloading or removing it restarts KataGo. `KIAI_HUMAN_MODEL` overrides the path.

6. **Human-like is the default opponent once the net is installed.** Its response time is remembered separately (default "up to 10 s"), and its `humanPolicy` says how obvious a move is to a player of that rank.

## Consequences

- KataGo holds two b18-sized nets in memory while the human net is installed, also in games that do not use it.
- Each reply takes one more evaluation.
- Without search the human net falls short of real players at high dan and professional level. The form says "style, not their full strength".
- The net's license is KataGo's MIT-style network license, which names the human net. It allows downloading and bundling.
- The strength of the ranks is not measured yet (issue #28). No published measurement of the net's own play was found.
- No new dependencies.

## Alternatives

- **Bundle the net**: every installer would grow by 99 MB, also for people who never use it.
- **One query for rating and reply**: saves an evaluation, but the overrides would change how the player's moves are rated.
- **Human net with search** (KataGo's guide describes it): stronger at dan level, but slower and with more to tune. It can follow later.
- **Remove KataGo's weakened ranks**: they are the only weaker opponents without a download.
