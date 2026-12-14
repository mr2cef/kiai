# Development plan

The detailed plan behind [ROADMAP.md](ROADMAP.md). It is split into **work packages (WP)**. Each WP is small enough to fit in one PR (or a few) and has clear acceptance criteria ("Done when"). Sizes: S ≈ ½–1 day, M ≈ 2–3 days, L ≈ 1 week (solo, part-time, with Claude Code).

Guiding principles:

1. **A playable vertical slice first.** By the end of M1 you can play 9×9 against KataGo and *hear and see* a grade for every move. Polish comes later.
2. **Logic in Rust, tested without UI or engine.** `go_core` and `coach` are pure. `engine` gets a fake KataGo for tests.
3. **Config before code.** Every threshold and cue comes from `feedback.toml` (see [FEEDBACK_MODEL.md](FEEDBACK_MODEL.md)).

---

## M0: Skeleton (≈ 1 week)

| WP | Size | Content | Done when |
|---|---|---|---|
| 0.1 | S | `git init`, push to GitHub, branch protection on `main` | Repo is public, README renders |
| 0.2 | M | Cargo workspace: `crates/go_core`, `crates/engine`, `crates/coach`, `src-tauri` app. Svelte + Vite + TS in `ui/` | `pnpm tauri dev` opens an empty window |
| 0.3 | S | `scripts/fetch-katago.sh/.ps1`: downloads the KataGo release for the OS/backend + a small net (b18), checks SHA-256, places it in `src-tauri/binaries/` with Tauri's target-triple naming | The script runs on Linux. A wrong checksum aborts it |
| 0.4 | M | GitHub Actions: fmt, clippy, tests on ubuntu/windows/macos; `tauri build` artifacts on tag | A green CI badge |
| 0.5 | S | Verify the license of the KataGo nets → update THIRD_PARTY_NOTICES | The TODO is resolved |

## M1: Play with feedback, MVP (≈ 3–4 weeks)

### Rules (`go_core`)
| WP | Size | Content | Done when |
|---|---|---|---|
| 1.1 | M | `Board` (N×N, 9/13/19), `Point`, `Color`, place stone, captures (flood-fill groups + liberties), suicide check | Unit tests: single and multi-group captures, edge/corner, suicide rejected |
| 1.2 | S | Simple ko + positional superko (Zobrist hash history) | Ko tests incl. snapback ≠ ko |
| 1.3 | S | `Game`: move list, pass, resign, undo, komi, rules (area scoring) | Two passes end the game. Undo restores the hash |
| 1.4 | S | GTP coordinate conversion (skipping `I`) | Property test: round-trip for every point |

### Engine (`engine`)
| WP | Size | Content | Done when |
|---|---|---|---|
| 1.5 | M | Spawn the KataGo sidecar, line-based JSON I/O over tokio, `id` correlation, `terminate`, crash detection + restart | Integration test against the real KataGo (marked `#[ignore]` for CI without GPU) |
| 1.6 | S | `FakeEngine` trait implementation with scripted answers | `coach` tests run without KataGo |
| 1.7 | S | Typed query/response structs (serde) for `rootInfo`, `moveInfos`, `policy`, `ownership` | Parses recorded real responses (fixtures in `tests/fixtures/`) |

### Rating (`coach`)
| WP | Size | Content | Done when |
|---|---|---|---|
| 1.8 | M | `FeedbackConfig`: load and validate `feedback.toml`, defaults, presets, merge user overrides | Invalid file → default + error list. Tests for every validation rule |
| 1.9 | M | `Rater`: before/after analysis → point loss, winrate delta, grade (with board scaling, soften-when-decided, brilliant = best + urgent) | Table tests with fixture analyses for every grade |
| 1.10 | S | `CueResolver`: grade + config → `Cue` (applies `min_grade`, master volume, mute) | Tests: below `min_grade` → no cue; mute → volume 0 |

### App + UI
| WP | Size | Content | Done when |
|---|---|---|---|
| 1.11 | M | `GameSession` in Tauri: commands `new_game`, `play`, `pass`, `undo`, `resign`. Events `BoardChanged`, `AiMoved`, `MoveRated` | A full game runs through IPC |
| 1.12 | M | Board component (SVG): grid, hoshi, stones, last-move marker, hover ghost stone, click to play | Usable at 9×9 and 19×19, resizes cleanly |
| 1.13 | M | Feedback player: Web Audio for built-in cues (synthesized, no assets needed) + pitch/repeat/volume. Visual dot/ring/flash on the stone, badge in the side panel | Every grade audibly and visibly distinct with the default preset |
| 1.14 | S | AI opponent at full strength (top move) | AI answers in < 2 s on 9×9 with the small net |
| 1.15 | S | Release builds: AppImage, .msi, .dmg via CI | Download → start → play works on a clean machine (Linux tested by hand) |

**M1 demo:** a 9×9 game where every move plays a sound and leaves a colored dot. Blunders buzz three times.

## M2: Coaching and configurable signals (≈ 3 weeks)

| WP | Size | Content | Done when |
|---|---|---|---|
| 2.1 | M | Settings screen: choose a preset, edit each grade's cue (sound, volume, pitch, repeat, visual, color, badge) with a **"preview" button** per grade, `min_grade` slider | Changes apply immediately and persist in the user config dir |
| 2.2 | S | Custom sound files (`.ogg/.wav`) per grade, file picker, fallback when the file is missing | Missing file → built-in cue + warning |
| 2.3 | S | Modes `off` / `delayed` / `teaching` (auto-undo from `teaching_undo_from`) | Each mode covered by a session test with FakeEngine |
| 2.4 | S | `fire_on` provisional/final + `max_wait_ms` timeout | The signal never fires twice for one move |
| 2.5 | S | Urgent-move cue (before the player moves) | Toggle works. It is not played when off |
| 2.6 | M | Heartbeat background with bpm from winrate, smooth transitions | No audio glitches. Toggle works |
| 2.7 | M | Rank-adjustable AI: policy sampling, KaTrain-style (rank → visits/temperature/policy-weighting) | The 5 strength levels differ measurably in self-play (point loss per move) |
| 2.8 | S | First-start wizard: download the model with a progress bar, pick a backend (OpenCL/CPU) | Fresh install without a model → wizard → playable |

## M3: Review (≈ 2 weeks)

| WP | Size | Content |
|---|---|---|
| 3.1 | M | SGF read/write (incl. grades as comments / KaTrain-compatible properties where possible) |
| 3.2 | M | Win-rate/score graph, click to jump to a move, "next mistake" button |
| 3.3 | S | Game summary: accuracy %, count per grade, biggest mistakes |
| 3.4 | S | Ownership/territory overlay |

## M4: Explanations and i18n (≈ 2 weeks)

| WP | Size | Content |
|---|---|---|
| 4.1 | M | `coach::explain`: structured prompt from grade, best move, ownership change, sequence. Opt-in, the user's own API key in the OS keychain |
| 4.2 | S | Explanation in the side panel, never blocking the game |
| 4.3 | S | i18n (en, de) |

---

## Testing strategy

- **Unit**: `go_core`, `coach` (table tests, property tests with `proptest`).
- **Fixtures**: recorded KataGo JSON responses → deterministic `Rater` tests.
- **Integration**: real KataGo, `#[ignore]` by default, run locally / in a nightly job.
- **UI**: vitest for stores and cue playback logic (Web Audio mocked). Manual checklist for audio.
- **Release smoke test**: start the bundle, play 5 moves, check that every grade cue fires (manual for now).

## Risks

| Risk | Mitigation |
|---|---|
| KataGo is slow on CPU-only machines | Small net by default, cap visits, `fire_on = provisional` option |
| GPU backend packaging per OS | Ship OpenCL + Eigen. Document how to swap the binary |
| Sounds get annoying | `min_grade`, presets, the `Minimal` preset, global mute hotkey |
| Grades feel wrong at a low level | Thresholds editable, board scaling. Later: scaling by player rank |
| Net license unclear | WP 0.5 before the first release |

## Working with Claude Code

- One WP = one session/branch: plan first, then tests, then code, then `/check`.
- After each WP: tick it in ROADMAP.md and add an entry to CHANGELOG.md.
