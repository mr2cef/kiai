# Roadmap

Detailed work packages with acceptance criteria: [DEVELOPMENT_PLAN.md](DEVELOPMENT_PLAN.md).

## M0: Skeleton
- [x] 0.1 Repo + GitHub (branch protection: open, see DEVELOPMENT_PLAN)
- [x] 0.2 Cargo workspace + Tauri 2 + Svelte
- [x] 0.3 `fetch-katago` script with checksums
- [x] 0.4 CI on 3 OS
- [x] 0.5 Verify KataGo net license

## M1: Play with feedback (MVP)
- [ ] 1.1–1.4 `go_core`: rules, ko, game, coordinates
- [ ] 1.5–1.7 `engine`: KataGo process, FakeEngine, typed JSON
- [ ] 1.8–1.10 `coach`: config, rater, cue resolver
- [ ] 1.11–1.14 App: session, board, feedback player, AI
- [ ] 1.15 Release builds

## M2: Coaching and configurable signals
- [ ] 2.1 Settings UI for per-grade cues + preview
- [ ] 2.2 Custom sound files
- [ ] 2.3 Modes off / delayed / teaching
- [ ] 2.4 Provisional/final firing
- [ ] 2.5 Urgent cue
- [ ] 2.6 Heartbeat background
- [ ] 2.7 Rank-adjustable AI
- [ ] 2.8 First-start model wizard

## M3: Review
- [ ] 3.1 SGF · 3.2 Graph · 3.3 Summary · 3.4 Ownership overlay

## M4: Explain
- [ ] 4.1–4.2 Opt-in LLM explanations · 4.3 i18n (en, de)

## Later
- Online "intuition mode" (both players get the inverted signal)
- Auto-update
- Thresholds scaled to player rank
