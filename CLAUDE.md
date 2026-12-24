# CLAUDE.md

Guidance for Claude Code (and humans) working in this repo. Keep this file short. Put details in `docs/` and link to them.

## Project

Kiai: a desktop app for playing Go against KataGo, with live per-move feedback. Read docs/ARCHITECTURE.md before structural changes. Read docs/FEEDBACK_MODEL.md before touching move grading or cues. Read docs/UI_STRUCTURE.md before adding or moving a control. Work follows the work packages in docs/DEVELOPMENT_PLAN.md (one WP per branch).

## Stack

- Cargo workspace at the repo root. `crates/go_core`, `crates/engine`, `crates/coach` are libraries. `src-tauri/` (crate `kiai`, Rust edition 2024, Tauri 2) is the app and owns game state, the KataGo process, and wiring.
- `ui/`: TypeScript + SvelteKit (static adapter, Svelte 5 runes) + Vite. Renders the board, shows feedback. **No game logic in the UI.**
- KataGo runs as a Tauri sidecar using the JSON analysis engine (`katago analysis`), **not GTP**.

## Commands

```bash
pnpm install                                         # once, from repo root
scripts/fetch-katago.sh                              # KataGo + net into src-tauri/binaries, katago/
cargo test --workspace                               # Rust tests
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
pnpm --dir ui test                                   # vitest
pnpm --dir ui lint                                   # prettier + svelte-check
pnpm --dir ui format
pnpm tauri dev                                       # run app
pnpm tauri build                                     # release bundle
```

## Rules

- UI text is English only, for good: no translations, no language setting (issue #25).
- Clippy on `-D warnings` also flags unused dependencies. Add a dependency only in the WP that uses it.
- IMPORTANT: Go rules (captures, ko, scoring) live in the `go_core` crate and are pure, deterministic and unit-tested. Never call KataGo from `go_core`.
- IMPORTANT: Never commit KataGo binaries or `.bin.gz` model files. They are fetched by `scripts/fetch-katago.*` and pinned with SHA-256 in `scripts/katago.lock`.
- Feedback thresholds and per-grade cues are config (`feedback.toml`), not magic numbers in code. Cue resolution and playback happen in Rust; the UI only says when a resolved cue plays.
- Every KataGo query is async and cancellable. A new move must cancel stale analysis.
- Coordinates: internal is `(x, y)` from top-left and 0-based. Convert to GTP (`"D4"`, which skips `I`) only at the engine boundary.
- New dependency or architectural change: add an ADR in `docs/adr/`.
- Keep commits small. Use conventional commit messages (`feat:`, `fix:`, `docs:` …).

## Workflow for Claude

1. Explore and plan first. For non-trivial work, write the plan before coding.
2. Write or extend tests first where practical (especially `go_core` and rating logic).
3. Run test + clippy + fmt before saying a task is done.
4. Update `docs/` when behavior or architecture changes.
