# Architecture

## Overview

```
┌──────────────── Tauri app (one binary + bundled sidecar) ───────────────┐
│                                                                          │
│  ui/  (Svelte, TS)          IPC (Tauri commands/events)                  │
│  ┌──────────────┐  ───────────────────────────────►  ┌────────────────┐  │
│  │ Board, panel │                                    │ app (Rust)     │  │
│  │ audio, graph │  ◄───────────────────────────────  │  GameSession   │  │
│  └──────────────┘        events: MoveRated,          │  Rater         │  │
│                          AiMoved, AnalysisUpdate     │  AiPlayer      │  │
│                                                      └───────┬────────┘  │
│                                     go_core (pure rules) ◄───┤           │
│                                                              │ JSON lines│
│                                                      ┌───────▼────────┐  │
│                                                      │ katago analysis│  │
│                                                      │ (sidecar)      │  │
│                                                      └────────────────┘  │
└──────────────────────────────────────────────────────────────────────────┘
```

## Repo layout (target)

```
Cargo.toml        # workspace root
crates/
  go_core/        # board, rules, ko, scoring, SGF. No I/O.
  engine/         # KataGo process mgmt + analysis JSON protocol
  coach/          # rating logic (FEEDBACK_MODEL.md), cues, AI strength styles
src-tauri/        # Tauri app (crate `kiai`): commands, events, settings
  binaries/       # KataGo sidecar (fetched, gitignored)
ui/               # SvelteKit (static adapter) + TS
  src/lib/board/     # SVG board
  src/lib/feedback/  # grade badge, cue playback, overlays
scripts/
  fetch-katago.sh / .ps1   # download + verify KataGo and model
  katago.lock              # pinned URLs + SHA-256
katago/           # extracted releases + models for dev (gitignored)
docs/
```

## KataGo integration

- Sidecar naming: `src-tauri/binaries/katago-<target-triple>[.exe]`. It is registered as `externalBin` only in the release configs (`src-tauri/tauri.release*.conf.json`), so dev builds and CI work without KataGo. The release workflow runs the fetch script first. At runtime `src-tauri/src/paths.rs` searches: env override, next to the exe, dev sidecar, PATH, Homebrew. On Windows the release DLLs must ship next to the exe. macOS has no official binary, so we use Homebrew's for dev and build our own for release.
- Start `katago analysis -config analysis.cfg -model <net>.bin.gz` as a long-lived child process (Tauri `externalBin` sidecar).
- Send one JSON query per line on stdin and read JSON responses from stdout. Match them by `id`.
- Per move we send a query with `analyzeTurns` for the position **before** and **after** the player's move. Fields used: `rootInfo.scoreLead`, `rootInfo.winrate`, `moveInfos[]` (move, visits, scoreLead, winrate, prior, order), and optionally `ownership`.
- Use `reportDuringSearch` so feedback can appear fast (rough) and then refine.
- **Pondering:** while the human thinks, the session analyses their position in the background. The result drives the urgent cue and is reused as the "before" analysis of the next rating, so a rating query usually only analyses one position. A move played before pondering finishes terminates it.
- Cancel stale queries with `{"action":"terminate"}` when a new move arrives.
- GPU backends: ship OpenCL (portable) by default. Allow users to swap in a CUDA/TensorRT/Metal build or use the Eigen (CPU) fallback.

## AI opponent

- Full strength: take the top `moveInfos` entry.
- Weakened: sample from the policy (`includePolicy: true`), using KaTrain-style rank or score-loss strategies. This lives in `coach::ai_styles`.

## The "single binary" question

KataGo is C++ with GPU backends, so it cannot reasonably be linked into the Rust binary. The deliverable is therefore:

- **Installer bundles** (AppImage / .deb, .msi, .dmg) that contain the app binary and the KataGo sidecar.
- The neural net is bundled as a resource for now (b18, ~98 MB, Linux .deb ≈ 135 MB). WP 2.8 switches to a download on first start.

From the user's point of view this is "one download, double-click, play".
