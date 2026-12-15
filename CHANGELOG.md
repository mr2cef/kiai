# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [0.1.0] - 2026-12-15
### Added
- Project docs: README, architecture, feedback model, roadmap, ADR 0001.
- Development plan; configurable per-grade move signals in feedback model.
- M0 skeleton: Cargo workspace (`go_core`, `engine`, `coach`, `kiai` app), Tauri 2 + SvelteKit UI.
- `scripts/fetch-katago.sh/.ps1` with SHA-256 pinned downloads (`scripts/katago.lock`).
- GitHub Actions: CI (fmt, clippy, tests on Linux/Windows/macOS, UI lint/test) and tag-based release builds.
- Verified KataGo network license.
- M1: `go_core` rules (captures, positional superko, area scoring, GTP coords).
- M1: `engine` KataGo analysis client with id routing, cancel, crash handling; `FakeEngine`.
- M1: `coach` feedback config with presets, move rater, per-grade cue resolver.
- M1: playable app: SVG board, live per-move grades with synthesized sounds and markers,
  instant/delayed/teaching/off modes, preset picker, undo/pass/resign.
- M1: release configs bundling KataGo (Linux/Windows, OpenCL) and the b18 net; macOS uses Homebrew KataGo.
- M2: feedback settings screen with per-grade cue editor and preview, custom `.ogg/.wav` sounds.
- M2: cue fires once per move, on a provisional result (`fire_on`) or after `max_wait_ms`; final results refine silently.
- M2: background analysis of the player's position: urgent-move cue, faster ratings.
- M2: heartbeat background loop whose speed follows the winrate, with gliding bpm and its own volume.
- M2: AI opponent at every rank from 20k to 9d (KaTrain-style policy sampling) or full strength.
- M2: first-start wizard: GPU or CPU KataGo, verified model download (ADR 0002).
- M3: SGF read/write: collections, variations, handicap, passes, escaping, UTF-8/Latin-1, unknown properties kept.
- M3: handicap games (2–9 stones) against the AI.
- M3: review: whole-game analysis of both players, score graph, next/previous mistake, summary (accuracy, grades, biggest mistakes), territory overlay, KataGo's suggested move.
- M3: variations in the review: try moves, make main line, delete; ratings saved to SGF as comments.
- Sounds: 58 CC0 recordings replace the synthesized cues; every cue, the heartbeat and the new stone-placement sound can use any of them (settings list with ▶ preview).
- Fix: the feedback settings dialog crashed on open. Audio device errors are shown; Linux packages depend on the GStreamer good plugins.

[Unreleased]: https://github.com/mr2cef/kiai/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/mr2cef/kiai/releases/tag/v0.1.0
