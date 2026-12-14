# Kiai

[![CI](https://github.com/mr2cef/kiai/actions/workflows/ci.yml/badge.svg)](https://github.com/mr2cef/kiai/actions/workflows/ci.yml)

**気合 — Feel every move.**

Play Go against an AI and get feedback on every move **while you play**. You don't have to wait for a review after the game.

Kiai combines two ideas:

- **KaTrain-style analysis.** KataGo rates each move by how many points it lost, how the win rate changed, and what the better alternatives were.
- **SensAI-style live feedback.** The program gives you an immediate, intuitive signal (color, sound, optional heartbeat) after each move. This builds intuition without turning the game into a hint sheet.

The goal is one downloadable app for Linux, Windows and macOS.

> Status: **pre-alpha (M1)**. You can play against KataGo with live per-move feedback. See [docs/ROADMAP.md](docs/ROADMAP.md).

## Features (planned)

| Feature | Milestone |
|---|---|
| Play vs. KataGo on 9×9 / 13×13 / 19×19 | M1 |
| Per-move feedback: point loss + grade (Brilliant … Blunder) | M1 |
| Signal for every grade (sound/visual), fully configurable per grade | M1/M2 |
| Feedback modes: off / instant / delayed / teaching, presets, heartbeat, urgent cue | M2 |
| Adjustable AI strength (rank-based, KaTrain-style policy play) | M2 |
| Teaching mode: undo blunders, show best move | M2 |
| Post-game review with win-rate graph, SGF export | M3 |
| Optional natural-language explanations (LLM, opt-in) | M4 |

## Tech in one sentence

A Rust + [Tauri 2](https://tauri.app) desktop app with a TypeScript board UI. It talks to [KataGo](https://github.com/lightvector/KataGo)'s JSON **analysis engine**, which runs as a bundled sidecar binary. Details: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Docs

- [docs/RESEARCH.md](docs/RESEARCH.md): what KaTrain and SensAI Go do, and what we take from each
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): components, data flow, KataGo protocol
- [docs/FEEDBACK_MODEL.md](docs/FEEDBACK_MODEL.md): how a move gets rated
- [docs/ROADMAP.md](docs/ROADMAP.md): milestones
- [docs/DEVELOPMENT_PLAN.md](docs/DEVELOPMENT_PLAN.md): work packages, acceptance criteria, risks
- [docs/adr/](docs/adr/): architecture decision records
- [CONTRIBUTING.md](CONTRIBUTING.md): how to build and contribute

## License

MIT, see [LICENSE](LICENSE). KataGo (MIT) and its neural networks are third-party components. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
