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
| 2.7 | M | Rank-adjustable AI: policy sampling, KaTrain-style "pick": every rank 20k … 9d plus full strength | The strength levels differ measurably in self-play (point loss per move) |
| 2.8 | S | First-start wizard: download the model with a progress bar, pick a backend (OpenCL/CPU) | Fresh install without a model → wizard → playable |

## M3: Review (≈ 2 weeks)

| WP | Size | Content |
|---|---|---|
| 3.1 | M | SGF read/write (collections, variations, handicap `AB`/`HA`, passes, escaping, UTF-8/Latin-1, unknown properties kept); grades written as `C` comments + `V`/`KG`/`KL`; handicap games |
| 3.2 | M | Score graph, click to jump to a move, next/previous mistake (per player, from a grade) |
| 3.3 | S | Game summary: accuracy %, count per grade, biggest mistakes |
| 3.4 | S | Ownership/territory overlay |
| 3.5 | M | Variations in the review: play a move to add one, follow, make main line, delete; analysed on demand |

## M4: Calm UI ("less is more") and a new theme (≈ 3 weeks)

Feedback after v0.2.0: the UI shows too much at once, and nobody finds their way
around. The ink & kaya palette (dark brown, gold) does not work either. Rule for
this milestone: **every element on screen must earn its place**. The default
view shows what is needed to play; everything else is one click away or gone.

Decisions come first (4.1, 4.2): no code until the inventory and the theme
direction are agreed.

| WP | Size | Content | Done when |
|---|---|---|---|
| 4.1 | S | **UI inventory**: list every visible control and text on the play screen, review, feedback settings, sound menu, engine dialog and new-game form. Mark each one *keep*, *move* (behind a menu or "Advanced") or *drop* | `docs/UI_INVENTORY.md` has a decision for every element, approved by the user |
| 4.2 | S | **Theme direction**: 2–3 static mockups of the same play screen, e.g. (a) light "washi": off-white paper, ink black, one muted accent; (b) neutral graphite, no warm tint, the board as the only color; (c) a light/dark pair that follows the OS. The user picks one | One direction chosen; ADR 0006 records it and supersedes the design part of ADR 0004 |
| 4.3 | M | **Play screen**: the board dominates. The side panel shows the players and whose turn, the last move's verdict in one line, and Pass / Undo / Resign. Move list, prisoners, win-chance bar and status text are hidden by default or only appear when they matter. The row of tool buttons at the bottom becomes "New game" plus one menu | Besides the board, at most about 5 controls are visible; a first-time user starts and plays a game without help |
| 4.4 | M | **One settings dialog** instead of feedback settings, sound menu and engine dialog side by side. Front page: preset as cards with one line each (Silent, Minimal, Coach, Full, Intuition), sound set, volume. Per-grade cues, thresholds, `fire_on`, `max_wait_ms`, urgent cue and heartbeat details go under "Advanced" (collapsed) | Choosing a preset and a sound takes one screen; no setting is lost, only moved |
| 4.5 | S | **Review screen**: board, score graph and the summary. Variation tools and per-grade statistics only on demand | Same "≤ 5 controls" rule as 4.3 |
| 4.6 | M | **Apply the theme** from 4.2: replace the tokens in `ui/src/app.css`, check every component, fewer fonts and sizes. Grade colors stay distinguishable (also with color blindness), text contrast WCAG AA. Check whether 6 grade colors can become 3 (good / doubtful / bad) plus brilliant | No hard-coded colors outside `app.css`; screenshots of play, review and settings approved by the user |
| 4.7 | S | **Leftovers from the design checklist**: confirm before resigning, end-of-game card (result, "Review this game", "New game"), notice when KataGo passes, keyboard shortcuts shared by play and review with a `?` overlay | Each item works in the release build |
| 4.8 | S | **Sound-set decision**: the user picks the sets and heartbeat to keep; the rest goes (files, `SoundSet` variant, `SOUND_SETS`, CREDITS). Fewer sets also means a shorter sound menu | `docs/CHECKLIST-design-refresh.md` is done and deleted |

## M5: Play strangers online, without our own server (≈ 4–5 weeks)

Goal: find a stranger on the internet and play them with Kiai, without a
server we run. Feedback is fair because it is part of the seek: whoever
accepts plays under the same mode. Public Go servers (Fox, OGS, KGS) are out
for live feedback: their rules forbid AI help in games against people, and Fox
has no public API.

Discovery needs *some* public infrastructure (relays or a DHT); the game itself
runs directly between the two apps. Every move is checked by `go_core` on both
sides, so the boards cannot drift apart. Clock and rank are trusted, not
enforced.

| WP | Size | Content | Done when |
|---|---|---|---|
| 5.1 | S | **Spike and ADR 0007**: compare (a) a Nostr lobby on several public relays plus iroh for the game, (b) pure iroh: iroh-gossip topic bootstrapped over the BitTorrent Mainline DHT (e.g. `distributed-topic-tracker`), (c) WebRTC in the webview with tracker/Nostr signalling (Trystero-style). Criteria: works behind home NAT and mobile hotspots, time to find a peer, number of dependencies, what third parties see | Two apps on different networks find each other with the chosen option; ADR 0007 written |
| 5.2 | M | **Game protocol** in a new crate `crates/net`: versioned messages (setup, move, pass, resign, undo request/answer, result; no chat), sequence numbers, resync after reconnect | Property test: two sessions with random drops and reorders end in the same position |
| 5.3 | M | **Invite by code**: ☰ → Play online → Invite / Join. The code holds the address and a key. Both sides confirm the settings | A game between two machines on different networks runs to the count |
| 5.4 | M | **Open lobby**: post a seek (board size, rough rank, time, feedback mode), list and accept seeks, seeks expire | Two strangers' apps pair up without exchanging anything by hand |
| 5.5 | S | **Feedback mode per online game**: "both with feedback" (each side's own KataGo, own cues) or "no feedback" (review afterwards). Shown in the seek and during the game | The mode cannot change mid-game; the review works for online games |
| 5.6 | M | **Clock and safety**: byo-yomi/Fischer clock kept on each side, timeout claims, abort if the peer is gone too long, local block list. A seek can stay open while you play KataGo; Kiai tells you when someone accepts | A game with a disconnect is either resumed or ends with a clear result |
| 5.7 | S | **LAN**: find Kiai instances on the local network via mDNS, no internet needed | Two machines in one network see each other without a code |

Risk: an empty lobby while there are few users. Mitigation: invite codes
(5.3) work from day one; the waiting seek (5.6) keeps the lobby useful.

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
