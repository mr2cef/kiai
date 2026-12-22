# ADR 0008: Choosing and managing KataGo nets

## Status

Accepted, 2026-12-20. WP 6.1.

## Context

Kiai shipped one net (b18, ~98 MB) and used the first `*.bin.gz` it found. On slow computers, and with the CPU build in particular, b18 makes KataGo slow: the AI takes long to answer and feedback arrives late. Strong computers could use a bigger net. The user asked for a net manager that is intuitive for most people, but flexible for those who want their own nets.

## Decision

1. **A small catalog of pinned nets**, offered under Settings → Engine (and in the first-start wizard) by what they mean, not by their architecture names:

   | id | Label | File | Size |
   |---|---|---|---|
   | `b10` | Light | `g170e-b10c128-s1141046784-d204142634` | 11 MB |
   | `b15` | Balanced | `g170e-b15c192-s1672170752-d466197061` | 37 MB |
   | `b18` | Standard (default, bundled) | `kata1-b18c384nbt-s9996604416-d4316597426` | 98 MB |
   | `b28` | Strongest | `kata1-b28c512nbt-s13255194368-d5935380940` | 271 MB |

   Each has a one-line hint. Light is marked *Recommended* for the Processor backend, Standard for the Graphics card. With nothing installed, the wizard preselects the suggested net for the chosen backend, so a CPU-only Mac downloads 11 MB instead of 98.

2. **Pins in `scripts/katago.lock`** as `model-<id>`, like `model-b18` before. The fetch scripts take the same ids (`--model b10`). No SHA-256 is published for these files, so the pins are the files as downloaded on 2026-12-20 (katagoarchive.org for the g170 nets, katagotraining.org for kata1). The light g170 nets were checked to load and play in KataGo 1.18.1 (CPU).

3. **The choice is saved** as `model` in `engine.toml`: a file name among the installed nets, or an absolute path. Missing means the default net, so older files keep working. Resolution: `KIAI_KATAGO_MODEL`, then the choice, then `b18` if installed, then the first net found. A chosen net that disappeared falls back to the default with a log warning.

4. **Flexible part**: "Add a net file…" copies any `.bin.gz`/`.txt.gz` (checked for the gzip header) into `<app data>/models`. Downloaded and added nets can be removed there; bundled nets stay. Removing the net in use resets the choice to the default and restarts KataGo.

5. **Downloads can be cancelled**, and nothing is left behind (the `.part` file is deleted). Downloading does not switch the net; "Use this net" (apply) does, so a download never interrupts a running game.

6. Installers still bundle only b18.

## Consequences

- New module `src-tauri/src/models.rs`; `paths::katago_config` takes the chosen net. New commands `download_model(id)`, `cancel_download`, `add_model`, `remove_model`; `SetupInfo` carries `models`, `EngineInfo` the running net.
- The g170 nets are from 2020. They are much weaker than b18 at equal visits, but still play far above most human players, and they are 5 to 10 times faster.
- No new dependencies.

## Alternatives

- **List every net from katagotraining.org at runtime**: always current, but hundreds of near-identical entries, unverified hashes, and a network call to open the settings. Users who want a specific net can download it and add the file.
- **Pick the net automatically from a benchmark**: KataGo's `benchmark` takes minutes and needs the GPU tuned first. A recommendation per backend plus a visible choice is simpler and honest.
- **Ship all four nets**: the installer would grow by ~320 MB for nets most users never use.
- **Human-like net (`b18c384nbt-humanv0`)**: interesting for rank-based play, but needs a different analysis config (`humanSLProfile`). Left for later (now ADR 0009).
