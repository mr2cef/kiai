# Roadmap

Detailed work packages with acceptance criteria: [DEVELOPMENT_PLAN.md](DEVELOPMENT_PLAN.md).

## M0: Skeleton
- [x] 0.1 Repo + GitHub (branch protection: open, see DEVELOPMENT_PLAN)
- [x] 0.2 Cargo workspace + Tauri 2 + Svelte
- [x] 0.3 `fetch-katago` script with checksums
- [x] 0.4 CI on 3 OS
- [x] 0.5 Verify KataGo net license

## M1: Play with feedback (MVP)
- [x] 1.1–1.4 `go_core`: rules, ko, game, coordinates
- [x] 1.5–1.7 `engine`: KataGo process, FakeEngine, typed JSON
- [x] 1.8–1.10 `coach`: config, rater, cue resolver
- [x] 1.11–1.14 App: session, board, feedback player, AI
- [x] 1.15 Release builds

## M2: Coaching and configurable signals
- [x] 2.1 Settings UI for per-grade cues + preview
- [x] 2.2 Custom sound files
- [x] 2.3 Modes off / delayed / teaching
- [x] 2.4 Provisional/final firing
- [x] 2.5 Urgent cue
- [x] 2.6 Heartbeat background
- [x] 2.7 Rank-adjustable AI (20k–9d + full strength)
- [x] 2.8 First-start wizard: GPU/CPU backend, model download

## M3: Review
- [x] 3.1 SGF read/write (collections, variations, handicap, encodings) and handicap games
- [x] 3.2 Score graph, click to jump, next/previous mistake
- [x] 3.3 Game summary: accuracy, moves per grade, biggest mistakes
- [x] 3.4 Territory (ownership) overlay
- [x] Variations in the review: try moves, make main line, delete

## Later
- SGF editor: markup (TR/SQ/CR/MA/LB, arrows, lines), editing comments, move annotations (BM/TE …), NGF/GIB import, encoding detection for Asian charsets, reading KaTrain's `KT` analysis
- Continue playing against the AI from any review position
- i18n (en, de)
- Online "intuition mode" (both players get the inverted signal)
- Auto-update
- Thresholds scaled to player rank
