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
