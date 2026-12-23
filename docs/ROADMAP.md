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
- [x] SGF editor with undo and a variation tree (#26)
- [x] Review together with friends (ADR 0011)

## v0.2.1: fixes (shipped in 0.3.0)
- [x] AppImage plays no sound: WebKit finds no GStreamer elements (`appsrc`, `autoaudiosink`, `decodebin`, `giostreamsrc`). Installing GStreamer on the host does not help. Fix: `bundle.linux.appimage.bundleMediaFramework: true` in `src-tauri/tauri.release.conf.json`, plus `gstreamer1.0-plugins-base` and `gstreamer1.0-plugins-good` on the Ubuntu runner in `release.yml`. Done when the CI AppImage plays the stone sound on Arch. Check that the bundled libraries are not rpath-patched into breaking, like KataGo was.

## M4: Calm UI and new theme
- [x] 4.1 UI inventory: keep / move / drop for every element
- [x] 4.2 Theme: generated from a seed instead of mockups (ADR 0006)
- [x] 4.3 Play screen reduced to the essentials
- [x] 4.4 One settings dialog: presets and sound up front, the rest under "Advanced"
- [x] 4.5 Review screen reduced the same way
- [x] 4.6 Apply the new theme
- [x] 4.7 Resign confirmation, end-of-game card, KataGo-pass notice, `?` shortcut overview
- [x] 4.8 Sound sets: all five stay, every set uses the Goban stone, all four heartbeats stay

## M5: Play a friend online, without our own server
- [x] 5.1 Spike: iroh connection with invitation code, also relay-only; ADR 0007
- [x] 5.2 Game protocol: hello, setup, accept/decline, move, resign, count
- [x] 5.3 Invite a friend by code, join by pasting it
- [x] 5.4 Live feedback on or off, chosen in the invitation
- [ ] 5.5 Test between two real networks (behind home routers)

## M6: Engine choices
- [x] 6.1 Net manager: Light / Balanced / Standard / Strongest from a pinned catalog, add your own net file, remove nets, cancel downloads (ADR 0008)
- [x] 6.2 Human-like opponents and past pros with KataGo's human net (ADR 0009, issue #23)
- [x] 6.3 One concept for menus, dialogs and settings ([UI_STRUCTURE.md](UI_STRUCTURE.md), issue #22)

## Later
- SGF editor, what is left: choosing the side to move, freehand pen, counting territory, flattening, position search, image export, rotating, NGF/GIB import, guessing undeclared Asian encodings, reading KaTrain's `KT` analysis
- Continue playing against the AI from any review position
- Online: reconnect after a dropped connection; a lobby for strangers (Nostr or iroh-gossip)
- Online "intuition mode" (both players get the inverted signal)
- Auto-update
- Thresholds scaled to player rank
