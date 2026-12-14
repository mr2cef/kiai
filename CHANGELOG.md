# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]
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
