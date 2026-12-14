# Research: KaTrain and SensAI Go

As of 2026-12. Sources at the bottom.

## KaTrain

KaTrain is an open-source (MIT) Go app written in Python/Kivy. It ships with KataGo for Windows, Linux and macOS.

What makes it useful:

- **Uses the KataGo analysis engine (JSON), not GTP.** This allows batch and parallel queries and returns rich data per move (score lead, winrate, policy, candidate moves with visits).
- **Point loss per move.** It compares your move with KataGo's best and shows the difference in points. Moves get color-coded dots on the board.
- **Teaching game mode.** It automatically undoes moves that lose more than a threshold, so you can try again.
- **Candidate overlay.** It shows the moves KataGo considered, colored by expected point loss. Faint dots mean high uncertainty.
- **Many AI styles.** Besides full strength it has policy-based weakened bots (rank, "ScoreLoss", local/tenuki/territory styles). These give human-like opponents at a chosen strength.
- **Analysis mode.** It pauses AI moves, teaching and timers while you explore variations.
- Win-rate/score graph, SGF load/save, game report with accuracy stats.

Weak points (opportunities for us):

- The UI is dense and engineer-oriented, and Kivy feels dated.
- Distribution is a Python app (pip or PyInstaller builds), not one lean native binary.
- Feedback is numeric and visual only. It never tries to *train intuition*.

## SensAI Go

SensAI Go is a 2024 **prototype** by one developer ("not-perfect" / golem7), introduced on Life in 19x19. The domain sensaigo.ai was **not reachable** during research, and the author said the prototype would not be released soon. There is no public code.

The core idea:

- A process watches the game while you play. The engine evaluates the position live **from the player's point of view**.
- Feedback is **non-verbal**: a heartbeat sound at 60 bpm at 50% win probability. It gets faster when you are losing and slower when you are winning.
- A special fast heartbeat signals an **urgent move**, meaning one move is much better than all the others.
- There is extra light visual feedback. The philosophy is "it should be felt, not seen".
- Vision: a server mode where both players get the same, inverted signal.

Community reception is mixed. Some players say in-game hints are counterproductive. Others report that instant feedback on big mistakes helped good shapes stick. **Takeaway:** feedback must be configurable and must include an off mode and a delayed mode.

## What we take

| From KaTrain | From SensAI Go |
|---|---|
| Analysis engine + point-loss grading | Live, low-friction feedback during play |
| Teaching mode (undo blunders) | Heartbeat/audio signal derived from winrate |
| Rank-adjustable policy bots | "Urgent move" detection |
| Review graph, SGF | Intuition over numbers, minimal UI |

New in our project: a single native binary (Tauri), clean UX, feedback modes as a first-class setting, and optional LLM explanations later.

## Sources

- KaTrain: https://github.com/sanderland/katrain, https://pypi.org/project/KaTrain/
- KataGo: https://github.com/lightvector/KataGo (see `docs/Analysis_Engine.md` there)
- SensAI Go thread: https://www.lifein19x19.com/viewtopic.php?p=279843
- SensAI article: https://not-perfect.ghost.io/sensaigo/
