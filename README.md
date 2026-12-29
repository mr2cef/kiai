# Kiai

[![CI](https://github.com/mr2cef/kiai/actions/workflows/ci.yml/badge.svg)](https://github.com/mr2cef/kiai/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/mr2cef/kiai?include_prereleases&label=download)](https://github.com/mr2cef/kiai/releases/latest)

**気合 — Feel every move.**

Play Go against an AI and get feedback on every move **while you play**. You don't have to wait for a review after the game.

Kiai combines two ideas:

- **KaTrain-style analysis.** KataGo rates each move by how many points it lost, how the win rate changed, and what the better alternatives were.
- **SensAI-style live feedback.** The program gives you an immediate, intuitive signal (color, sound, optional heartbeat) after each move. This builds intuition without turning the game into a hint sheet.

The goal is one downloadable app for Linux, Windows and macOS.

> Status: **pre-alpha**. You can play against KataGo with live per-move feedback and review your games. See [docs/ROADMAP.md](docs/ROADMAP.md).

## Download

Get the latest version from the **[releases page](https://github.com/mr2cef/kiai/releases)**.

| System | File |
|---|---|
| Linux | `Kiai_<version>_amd64.AppImage` (any distro), `.deb` (Debian/Ubuntu) or `.rpm` (Fedora/openSUSE) |
| Windows | `Kiai_<version>_x64-setup.exe` or `.msi` |
| macOS | `Kiai_<version>_universal.dmg`. Run `brew install katago` first |

The Linux and Windows packages include KataGo and two neural nets. Kiai starts on the processor; with a separate graphics card, choose it under Settings → Engine for stronger and faster analysis. The builds are not signed yet, so Windows SmartScreen and macOS Gatekeeper may warn on first start.

## Features

| Feature | Status |
|---|---|
| Play vs. KataGo on 9×9 / 13×13 / 19×19, with handicap 2–9 | ✓ |
| Per-move feedback: point loss + grade (Brilliant … Blunder) | ✓ |
| Signal for every grade (sound/visual), fully configurable per grade, custom sounds | ✓ |
| Feedback modes: off / instant / delayed / teaching, presets, heartbeat, urgent cue | ✓ |
| AI strength at every rank from 20k to 9d, or full strength | ✓ |
| Human-like opponents from 20k to 9d, or in the style of past professionals | ✓ |
| Response time: the AI answers obvious moves at once and thinks longer over difficult ones | ✓ |
| First-start wizard: GPU or CPU, model download | ✓ |
| Review: whole-game analysis of both players, score graph, next mistake, summary, territory overlay | ✓ |
| Variations in the review, SGF open/save (variations and comments kept) | ✓ |
| Play a friend online with an invitation code, peer to peer, live feedback if both agree | ✓ |
| SGF editor: stones, signs, text, arrows, comments, judgements, variation tree, undo | ✓ |
| Review together with up to seven friends, by invitation code | ✓ |
| NGF/GIB import, freehand drawing, position search | later |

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
