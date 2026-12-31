# Changelog

All notable changes are documented here. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), versioning: [SemVer](https://semver.org/).

## [Unreleased]
### Changed
- The wood grain is an image and the flash at the board's edge is drawn with gradients, so the board looks the same on every system.

### Added
- Review: turn or mirror the board, or swap the colours; choose who plays next; delete all other variations; "Start here" opens a copy that begins with this position; "Find…" looks for words in comments and names; ▶ plays the moves one after another.
- Settings → Help: "Play a test sound" works without a game and whatever the sound settings are, and "Copy for a bug report" copies the state of sound and KataGo with the last problems. Your user name, folders, network addresses and invitation codes are left out.

### Fixed
- "Go to a move": you can type the number at once, without clicking the field first.
- Opening another record while KataGo was still analysing showed "Review analysis failed: analysis was cancelled".

## [0.9.5] - 2026-12-29
### Changed
- New installations start with the processor and the Light net, which the Linux and Windows packages now include. The graphics card is a choice, with a warning about integrated graphics. If you already use it, nothing changes.

### Fixed
- If the computer froze while KataGo started on the graphics card, Kiai uses the processor from the next start on and says why. On macOS, which has no KataGo for the processor, KataGo waits until you restart it.
- On the very first start, KataGo was already loading on the graphics card before you could choose the processor. It now waits for your choice.

## [0.9.4] - 2026-12-24
### Fixed
- The Linux AppImage was silent on Bluetooth headphones. Kiai now plays its sounds itself instead of through the web view, on every system.
- Some stones had no shadow.

### Changed
- On Linux, sound no longer needs GStreamer. It needs ALSA's route to PipeWire or PulseAudio (`pipewire-alsa`), which desktop distributions install.

## [0.9.3] - 2026-12-24
### Changed
- Your own judgement of a move (`!!` to `??`) now stands on the stone and in the tree, and the panel says in words what the signs mean.
- Key positions show a ★ in the tree, and you can jump from one to the next.
- The name of a position stands above its comment. Name and "Who is better?" moved to "More".

## [0.9.2] - 2026-12-23
### Changed
- When KataGo or a human-like opponent resigns depends on its strength: on 19×19 it must be more than 20 points (9 dan, professionals, full strength) to 60 points (20 kyu) behind, less on smaller boards. Your win chance must show 100 %, both for ten of its turns in a row. It resigns from move 144 on 19×19 (67 on 13×13, 32 on 9×9). A closer game is played to the end and counted.

## [0.9.1] - 2026-12-23
### Changed
- KataGo and the human-like opponents give up only in the endgame (from move 200 on 19×19, 93 on 13×13, 44 on 9×9) and only when you win with 100 %. Before, they could resign from move 30.

### Fixed
- The urgent cue and the heartbeat were almost inaudible on small speakers, because they were so low. In Goban, Temple and Mist the urgent cue is now two strokes of a bell, and all four heartbeats have overtones that such speakers can play.

## [0.9.0] - 2026-12-23
### Changed
- The review of your game is there at once: it uses what KataGo found out during the game. A move has the same grade in both.
- Against a friend only the host's KataGo works, and both get feedback from it. The guest does not need a running KataGo.
- **You and your friends need the same version**: this one cannot connect to 0.8 or older.
- A friend's review takes the place of the open file. Kiai asks first if that has unsaved changes.
- The rating waits at most 1.5 seconds for KataGo, then gives a first guess and corrects it silently.
- A download of a net goes on when you close the dialog, and its progress is shown when you come back.
- A changed analysis depth also applies to records that are already open.

### Removed
- The feedback mode "Delayed" and the timing settings. Settings that used them load as "Instant".
- 58 single sounds from before the sound sets. The five sets and your own files stay.

### Fixed
- The panel on the right kept showing the first guess after KataGo had corrected the rating.
- The engine settings stayed empty when `KIAI_KATAGO_MODEL` pointed at a net of the list.

## [0.8.1] - 2026-12-23
### Changed
- While you play, only your last three moves keep their rating on the board. The review shows all of them.

### Fixed
- Ko: after taking back, the stone showed the rating of the captured stone that had been there before.
- The panel on the right could be scrolled sideways by a few pixels.

## [0.8.0] - 2026-12-23
### Added
- An SGF editor in Review (#26): place and remove stones, draw signs, letters, numbers, text, arrows and lines, write comments, judge moves and positions, name them, and edit the game info. Everything can be undone and redone.
- A tree of all variations. Variations can be reordered, made the main line, deleted, copied and pasted, also as SGF text from other programs.
- Start with an empty board, or open pasted SGF text. Files with several games let you choose the game.
- Review together: invite up to seven friends with a code. Everybody sees the same position and can move, draw and write. "Try alone" lets you try something without the others, and show it to them afterwards.
- KataGo's moves on the board, as in KaTrain: every move it looked at, coloured by its quality, with the loss.
- Leads and losses in the review in points or as win chance.
- Jump to the next comment or variation, or to a move number.

### Changed
- The review panel shows all tools at once; KataGo's details fold away at the bottom.
- Closing the window asks first if there are unsaved changes in Review.

## [0.7.1] - 2026-12-23
### Fixed
- Saving an SGF file with several games keeps all of them. Before, only the first one was written, and the others were lost when the file was replaced.
- Saving keeps the evaluations of other programs (`V`) at positions KataGo has not analysed.
- Umlauts and other special characters survive saving: the file now says that its text is UTF-8. Files that name another encoding (e.g. GB2312, Shift_JIS, Big5) are read in it.
- A crash or a full disk while saving no longer destroys the old file.

## [0.7.0] - 2026-12-23
### Added
- Human-like opponents (ADR 0009): play against KataGo's net trained on human games, from 20k to 9d, with modern or classic openings, or in the style of professionals from the 1850s to the 2020s. The net (99 MB) downloads on demand from the new-game form or Settings → Engine. The player line and saved games name the opponent, e.g. "Human-like 5k".
- Response time: the AI answers obvious moves at once and takes longer over difficult ones, up to a limit set in the new-game form (Instant to 3 minutes). "Play now" or Space ends the wait.
- The review of your game and an opened SGF file are kept side by side, also while you go on playing. The review of a running game follows it, and variations stay.

### Changed
- No more ☰ menu: Play and Review are tabs at the top, next to mute and settings, and work the same in both places. New shortcuts: Ctrl 1 and Ctrl 2 switch, Ctrl S saves the game.
- One "New game…" dialog for the computer and for a friend online. It scrolls on small windows, remembers your last choices, and asks before it ends a running game.
- Settings: Engine shows a restart bar only after a change; keyboard shortcuts moved to the new Help section.
- Every dialog closes with ✕, Esc and a click outside. Esc no longer leaves the review.

### Fixed
- English only: file dialogs, the text-field menu and the installers no longer follow the system language, except the Windows file dialogs. The right-click menu with "Reload" is gone outside text fields.

### Known issues
- On integrated graphics, starting the first game against a human-like opponent may freeze the computer while KataGo tunes itself for the graphics card. Seen on one AMD integrated chip (Renoir); the cause is likely but not proven. If your computer has integrated graphics, choose Settings → Engine → Processor first.

## [0.6.0] - 2026-12-21
### Added
- The stone sound comes in five takes of a real stone (KaTrain's recordings, loudness-matched), so consecutive moves no longer sound identical. A capture is heard as stones being taken off the board.

### Changed
- Settings: everything you hear is under Sound (stone, each grade's sound, urgent move, heartbeat, with the details under "Advanced"); Feedback keeps when Kiai reacts, the marks and the thresholds. The win chance bar moved from Appearance to Feedback and now also shows the lead in points.

### Fixed
- Late feedback sounds: some cues of the Mist and Temple sets swelled in for up to 3.6 s before they could be heard (Mist brilliant, urgent and blunder; Temple blunder and inaccuracy). They now sound within 0.12 s. Temple's and Mist's mistake sounds were 2.5 dB too quiet.

## [0.5.0] - 2026-12-20
### Added
- Keyboard shortcut overview: press `?` (or ☰ → Keyboard shortcuts). Ctrl , opens Settings from the review too.
- Choose the neural net (ADR 0008): Settings → Engine lists Light (11 MB, for slow computers and the processor), Balanced, Standard and Strongest (271 MB). Each downloads on demand, verified against a pinned checksum, and can be cancelled. "Add a net file…" takes any KataGo net; downloaded and added nets can be removed. With the processor and no net installed, the wizard suggests Light.

### Changed
- Every sound set plays the Goban stone, so the click on each move stays the same when the set changes. All five sets and four heartbeats stay.

### Fixed
- Review: Escape in Settings no longer also leaves the review, and the review's keys stay quiet while a dialog is open.
- AppImage: the CPU build of KataGo crashed at once (exit 139, even `katago version`). linuxdeploy rewrites the ELF header of the KataGo AppImage under `usr/lib`, so its runtime looks for the SquashFS in the wrong place. The AppImage now also ships an untouched copy in `usr/share/kiai/katago-cpu/`, which the app prefers, like the GPU build since 0.2.0. The release workflow runs `katago version` for every bundled KataGo (`scripts/check-bundle.sh`).

## [0.4.0] - 2026-12-18
### Added
- Play a friend online (ADR 0007): ☰ → Play a friend online. One side creates an invitation code (board, colour, live feedback on or off), the other pastes it and accepts. Peer to peer over iroh, no server of our own; n0's public relays help when no direct connection works. With feedback, each side rates its own moves with its own KataGo; the host's KataGo counts.

### Changed
- Minimum Rust version 1.91 (needed by iroh).

## [0.3.0] - 2026-12-18
### Fixed
- AppImage: sounds play again. The AppImage now bundles the GStreamer plugins that WebKit needs for audio.

### Changed
- New frontend (ADR 0006). The play screen shows only the players, the last move's grade, Pass / Undo / Resign and New game; the rest is in a ☰ menu. Resigning asks first, the end of a game shows a result card, and a KataGo pass is spelled out.
- One settings dialog (Feedback, Sound, Appearance, Engine) replaces the feedback settings, the sound menu and the engine dialog. Common choices up front, the rest under "Advanced"; every change is saved at once.
- Colors are generated from a seed: harmonious, muted, contrast-checked, in light and dark (follows the OS). Settings → Appearance shuffles them.
- Grade colors follow the theme (`color = "auto"`); the old built-in colors in saved configs are read as `auto`. A preset switch keeps volume and mute.
- Review: graph, move, mistake jumps (↑/↓), accuracy and the biggest mistakes; the per-grade table is folded away.

### Removed
- The serif typeface (Cormorant Garamond), the gold accent and the logo in the panel.

## [0.2.0] - 2026-12-17
### Fixed
- AppImage: KataGo no longer crashes at start. linuxdeploy set an rpath on the static KataGo build, which broke it; the AppImage now runs an untouched copy from `usr/share/kiai`.

### Added
- Five sound sets from real recordings (Goban, Temple, Crystal, Mist, Silence) and four heartbeats (Natural, Low, Body, Far), built in `sound-lab/` (ADR 0005). Cues name a role (`stone`, `mistake` …) and play in the chosen set.
- Sound menu (speaker icon): sound set with a short demo game per set, heartbeat on/off and choice, stone sound, volume and mute. Changes save at once.

### Fixed
- A game that ends by two passes is now counted with dead stones removed: KataGo's ownership of the final position decides which stones are dead, and the board shows territory and dead stones. Before, dead stones counted as alive.

### Changed
- Ko points are marked on the board and cannot be clicked; stones sit slightly off their intersection like on a real board; animations respect "reduce motion".
- New "ink & kaya" design: dark warm surfaces, bundled Inter and Cormorant Garamond typefaces, 気合 logo, kaya board with wood grain, slate and clamshell stones with shadows and a placement animation, muted grade colours (ADR 0004).
- Play screen: player rows with the side to move, win-chance bar, grade card, quiet move list; "New game" is a dialog with segmented choices and a strength slider (20k … 9d, full).
- Review, feedback settings and the engine wizard redesigned in the same style.
- Presets name sound roles and play every cue at volume 1.0 (the files are loudness-balanced); a mistake plays once. Old configs keep working: `kaya` reads as `goban`, `cosmos` as `mist`, and the names of the removed synthesized sounds play their role. The stone sound varies slightly from stone to stone.

### Removed
- The synthesized Kaya and Kosmos sound sets and `scripts/synth-sounds.py`.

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

[Unreleased]: https://github.com/mr2cef/kiai/compare/v0.9.3...HEAD
[0.9.3]: https://github.com/mr2cef/kiai/compare/v0.9.2...v0.9.3
[0.9.2]: https://github.com/mr2cef/kiai/compare/v0.9.1...v0.9.2
[0.9.1]: https://github.com/mr2cef/kiai/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/mr2cef/kiai/compare/v0.8.1...v0.9.0
[0.8.1]: https://github.com/mr2cef/kiai/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/mr2cef/kiai/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/mr2cef/kiai/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/mr2cef/kiai/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/mr2cef/kiai/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/mr2cef/kiai/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/mr2cef/kiai/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/mr2cef/kiai/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/mr2cef/kiai/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/mr2cef/kiai/releases/tag/v0.1.0
