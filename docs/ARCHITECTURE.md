# Architecture

## Overview

```
┌──────────────── Tauri app (one binary + bundled sidecar) ───────────────┐
│                                                                          │
│  ui/  (Svelte, TS)          IPC (Tauri commands/events)                  │
│  ┌──────────────┐  ───────────────────────────────►  ┌────────────────┐  │
│  │ Board, panel │                                    │ app (Rust)     │  │
│  │ graph        │  ◄───────────────────────────────  │  GameSession   │  │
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
  net/            # rooms for friends over iroh, invitation codes (ADR 0007, 0012)
src-tauri/        # Tauri app (crate `kiai`): commands, events, settings
  binaries/       # KataGo sidecar (fetched, gitignored)
  sounds/         # sound library, compiled in; played by src/sound.rs (ADR 0013)
ui/               # SvelteKit (static adapter) + TS
  src/app.css        # design system: base styles on generated tokens (ADR 0006)
  src/lib/theme/     # palette generator, UI preferences (localStorage)
  src/lib/board/     # SVG board (kaya, stones)
  src/lib/feedback/  # grade labels, passes cues on to the player
  src/lib/play/      # side panel of a game, new-game dialog (computer or friend online)
  src/lib/review/    # review screen: tools, tree, notes, friends, KataGo
  src/lib/settings/  # the settings dialog (Feedback, Sound, Appearance, Engine, Help)
  src/lib/setup/     # KataGo setup (first-start wizard, engine section, net list)
  src/lib/ui/        # dialog, top bar, icons (UI_STRUCTURE.md)
scripts/
  fetch-katago.sh / .ps1   # download + verify KataGo and model
  katago.lock              # pinned URLs + SHA-256
sound-lab/        # builds the sound sets from recordings (ADR 0005)
katago/           # extracted releases + models for dev (gitignored)
docs/
```

## KataGo integration

- AppImage: linuxdeploy rewrites the ELF header of every binary under `usr/bin` and `usr/lib`, which breaks the KataGo builds (they are AppImages themselves). The release config therefore also puts both KataGo builds in `usr/share/kiai/` (`katago`, `katago-cpu/katago`), and `paths.rs` looks there first. `scripts/check-bundle.sh` runs `katago version` for every bundled KataGo; the release workflow calls it after bundling.
- Sidecar naming: `src-tauri/binaries/katago-<target-triple>[.exe]`. It is registered as `externalBin` only in the release configs (`src-tauri/tauri.release*.conf.json`), so dev builds and CI work without KataGo. The release workflow runs the fetch script first. At runtime `src-tauri/src/paths.rs` searches: env override, next to the exe, dev sidecar, PATH, Homebrew. On Windows the release DLLs must ship next to the exe. macOS has no official binary, so we use Homebrew's for dev and build our own for release.
- Start `katago analysis -config analysis.cfg -model <net>.bin.gz` as a long-lived child process (Tauri `externalBin` sidecar).
- Send one JSON query per line on stdin and read JSON responses from stdout. Match them by `id`.
- **One analysis per position** (ADR 0012, `src-tauri/src/session/analysis.rs`): each position of a game is analysed as soon as it arises, also while the human thinks. The rating of a move (from the positions before and after it), the urgent cue, the AI's reply, the count and the review read the same result. Fields used: `rootInfo`, `moveInfos[]`, `ownership`, and `policy` for the rank levels.
- `reportDuringSearchEvery` brings partial results, for a first guess when the final one takes longer than 1.5 s.
- `Session::ask` is the only place in a game that talks to KataGo. Undo, resigning and a new game stop running queries with `{"action":"terminate"}`; results that still arrive are dropped (`generation`).
- How closely KataGo looks (visits) is a preference of the UI, which tells Rust once (`set_visits`). Games and reviews both use it.
- GPU backends: ship OpenCL (portable) by default. Allow users to swap in a CUDA/TensorRT/Metal build or use the Eigen (CPU) fallback.

## The flow of a game

`Session::go_on` runs after every change of the position: the start, a move by the human, the AI or a friend, an undo, a take-back in teaching mode. It starts the analyses this app has to do, sends the state to the UI, and spawns the rest: the rating of the human's move, then the AI's reply, or the count. Against a friend the reply is the friend's message instead of KataGo's.

## End of game

Two passes end the game. The session then asks KataGo for the ownership of the final position (`includeOwnership`, at least 400 visits). Stones on points owned by the other color with ownership ≥ 0.5 are dead; `Game::rescore` (pure, in `go_core`) recounts the area score without them. While this runs, `GameState.counting` is set; afterwards `ownership` and `dead` let the board show territory. If KataGo fails, the plain area score (dead stones counted as alive) stays.

## AI opponent

- **Full strength:** play the top `moveInfos` entry after search.
- **Rank levels** (`coach::ai_styles`, KaTrain-style "pick"): the AI looks at `n` random legal moves and plays the one the policy net (`includePolicy: true`) likes best. A move with policy ≥ 0.8 is always played, and pass is played when it is the policy's top move.
- Every rank from 20k to 9d is selectable (29 levels), plus full strength. `n = legal moves × pick_fraction(rank)`:
  - kyu: `0.6 × 2^(-(k − 1)/5)`, i.e. 0.6 at 1k, halving every 5 ranks (≈ 0.04 at 20k)
  - dan: linear from 0.6 (1k) to 1.0 (9d). 9d sees every move, so it plays the raw policy without search. Only "full strength" adds search.
- The rank labels are rough. They are not calibrated against human players.
- **Human-like** (`rank_…`, `preaz_…`) and **past pros** (`proyear_…`), ADR 0009: moves come from KataGo's net trained on human games, which runs next to the main net in the same KataGo (`-human-model`), loaded with the first game that needs it. For the reply, the session sends a query of its own with `Query::human` (1 visit, `humanSLProfile`, recent moves included) and `coach::ai_styles::pick_human_move` draws a move at random, weighted by `humanPolicy`. It passes when the main net's best move is a pass. The analysis for the rating stays the same.

Self-play measurement (`strength_levels_differ_in_self_play`, 9×9, 4 games × 40 moves per sampled level, point loss judged at 100 visits). The kyu range separates clearly. Below about 1 point per move (1k and stronger), 4 games on 9×9 are too noisy to order the dan ranks; a 19×19 calibration with more games is open work.

| Level | 20k | 15k | 10k | 5k | 1k | 3d | 6d | 9d | Full |
|---|---|---|---|---|---|---|---|---|---|
| Points lost per move | 6.7 | 3.6 | 2.6 | 2.0 | 0.4 | 0.16 | 0.42 | 0.03 | 0.02 |

### Resigning

`coach::resigns`. All of this must hold:

- The AI is further behind than its strength allows. On 19×19: 60 points at 20k, 50 at 10k, 40 at 5k, 32 at 1d, 20 at 9d, for professionals and at full strength, with straight lines in between. Half of it on 9×9, three quarters on 13×13.
- Its win chance is below 0.5 % (the player's shows as 100 %).
- Both were so on its last ten turns.
- At least 0.4 moves per point of the board are played: move 144 on 19×19, 67 on 13×13, 32 on 9×9.

The values for 5k and 9d and the first move come from the settings KataGo ships for human-like opponents (`gtp_human5k_example.cfg`, `gtp_human9d_search_example.cfg`); the other ranks are derived from them.

### Response time

KataGo spends the same effort on every position, so Kiai adds the wait itself (`coach::pacing`, issue #24):

`wait = longest × (1 − p)^exponent × opening × chance`, never more than `longest`, the "Response time" the player picks (0 = instant, up to 3 min).

- `p` is how obvious the reply is: the policy share of KataGo's move at full strength, of the policy's **top** move for the rank levels (they often play an unlikely move by chance and would think longest about their worst moves).
- The first moves are quicker, because many are equally good and the policy alone would call them difficult.
- Only the reply waits. The player's move is rated at once, and computing time counts towards the wait. `Session::hurry` ("Play now"), undo, resign and a new game end it.
- Slider steps, exponent, opening and variation are `[thinking]` in `feedback.toml`; changing the preset keeps them.

## Review (M3)

- `go_core::sgf` reads and writes SGF. It is pure, like the rest of `go_core`. A file becomes an `SgfTree` (an arena of nodes with properties); the first child is the main line.
- `src-tauri/src/review/` uses that tree as the review tree, so comments, unknown properties and variations survive a save. Next to each node it stores KataGo's analysis of the position after it, with ownership.
- Saving never loses data: all games of the file are written back (only the first one is shown), properties change only where KataGo has an analysis, and the new text replaces the old file in one step. Files are read in the encoding their `CA` names (ADR 0010) and written as UTF-8.
- Analysis runs per line in one query (`analyzeTurns`), and only for positions without an analysis. Opening a file analyses the main line with progress events. A new variation is usually one position. The review of the game takes over the game's analyses and waits for those still under way (`Review::learn`).
- Ratings, the summary and the graph are derived from the analyses when the state is built. The UI renders `ReviewState`, which comes as a `review` event, once per change; commands do not return it. What the user does is one `Action` (`review_act`).
- The `Reviewer` keeps two reviews, the game on the play screen and one SGF file or friend's review, and shows one of them (`ReviewState.source`). Opening the review of a running game again appends its new moves, drops moves that were taken back, and keeps the user's variations.
- Every change is an `Edit` (`go_core::edit`), made from a `Change` the UI sends. `History` turns edits into undo and redo, separately for each author. Free stones or a side to move in the middle of a record start a new KataGo query (`Segment`).
- A shared review (`review/shared.rs`, ADR 0011) goes through one place, `Reviews::perform`: the host applies the actions of all people and sends out the resulting edits. A guest's copy lies in the place of the file, and the guest's own KataGo leaves it alone while connected.
- Handicap: `Game::with_setup` / `with_handicap` hold setup stones. KataGo gets them as `initialStones` + `initialPlayer`.
- Not supported yet: non-square or other board sizes than 9/13/19.

## Online games (M5)

`crates/net` connects apps with iroh (ADR 0007, 0012). A `Room` is opened for a `Purpose` (a game for one guest, a review for seven) and has a code (one-time secret + iroh address); a `Guest` joins with it. Both carry any JSON-line messages; the crate knows nothing about Go.

`session/online.rs` defines the messages of a game: `Setup` → `Accept` or `Decline`, then `Move`, `Resign`, `Analysis` and `Count`. `Session::start_online` runs the game on a `Link`: the human's moves are sent, the friend's moves arrive through a reader task and are checked by `go_core`. Only the host's KataGo works: it analyses the positions (if feedback was agreed) and counts, and the guest gets the results. Each side rates its own player's moves. `GameState.online` tells the UI (`host`, `feedback`, `connected`). The Tauri commands `online_invite`, `online_join`, `online_accept` and `online_cancel` are in `src-tauri/src/online.rs`.

## Language

Kiai is English only (issue #25). Parts that the system draws follow the system language unless told otherwise:

- **Linux:** `main` restarts the process with `LANGUAGE=en` (via `exec`, as setting the variable in place would need `unsafe`) before GTK and WebKitGTK start, so file dialogs and the text-field menu are English. Number and character handling keep the system locale (KataGo still reads and writes decimal points).
- **Windows:** WebView2 starts with `--lang=en-US` (`additionalBrowserArgs` in `tauri.conf.json`, which also has to repeat wry's default `--disable-features` list). The installers are English. The system file dialogs follow the Windows language; that is a known exception.
- **macOS:** `src-tauri/Info.plist` declares English as the only localization, so system panels use English.
- The web view's right-click menu is off outside text fields (`ui/src/lib/ui/contextmenu.ts`).
- Our own errors start with an English sentence; a system message appears at most in brackets after it.

## Diagnostics

`src-tauri/src/diagnostics.rs` wraps the logger and keeps the last 30 warnings and errors of Kiai's own crates. Settings → Help shows them with the state of sound and KataGo, and copies all of it as text. `Private::clean` takes out paths in the home folder, the user name, network addresses and anything as long as an invitation code. So a warning must not contain text that a friend wrote or a whole message; log that with `debug!`.

## The "single binary" question

KataGo is C++ with GPU backends, so it cannot reasonably be linked into the Rust binary. The deliverable is therefore:

- **Installer bundles** (AppImage / .deb, .msi, .dmg) that contain the app binary and the KataGo sidecar.
- The neural nets are bundled as resources: b18 (~98 MB), and on Linux and Windows b10 (11 MB) for the processor. Without one (e.g. macOS/Homebrew), the first-start wizard downloads it, verified against the SHA-256 pin in `scripts/katago.lock` (ADR 0002).
- **Nets** (ADR 0008, `src-tauri/src/models.rs`): Settings → Engine offers a pinned catalog (Light b10, Balanced b15, Standard b18, Strongest b28), any added `.bin.gz`, and removal of downloaded or added nets. The choice is `model` in `engine.toml`; `KIAI_KATAGO_MODEL` overrides it. Nets live in `<resources>/models` (bundled) and `<app data>/models` (downloaded, added).
- Linux and Windows installers ship two KataGo builds: OpenCL (sidecar) and Eigen/CPU (resource `katago-cpu/`). The wizard (and "⚙ Engine") picks one, saved in `engine.toml`; switching restarts KataGo. The processor with the Light net is the default, and KataGo does not start before the wizard is done (ADR 0014).
- **Freezes** (ADR 0014, `src-tauri/src/gpu_guard.rs`): a marker file in `<app data>/gpu-start/` exists while KataGo loads on the graphics card. If one is left over from a Kiai that no longer runs, the computer may have frozen, and `start_engine` switches to the processor.

From the user's point of view this is "one download, double-click, play".
