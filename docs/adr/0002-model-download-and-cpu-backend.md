# ADR 0002: Model download and CPU backend

- Status: accepted; the default backend changed in ADR 0014
- Date: 2026-12-14
- WP: 2.8

## Context

KataGo needs a neural net (b18, ~98 MB) and a GPU driver for its OpenCL build. Some users have no suitable GPU. On macOS (Homebrew KataGo) and in other setups without a bundled net, the app had no way to get one. The first start should end with a playable app and should not require a terminal.

## Decision

1. **First-start wizard** in the UI. The user picks the backend (graphics card or processor). If no net is installed, the wizard downloads it. The choice is saved in `engine.toml` in the app config dir; when that file is missing, it is a first start.
2. **Download in Rust** with `reqwest` (rustls, no OpenSSL) and `sha2`. The URL and SHA-256 come from `scripts/katago.lock`, embedded at compile time, so the app and the fetch scripts share one pin. The file is written as `.part` and renamed only after the checksum matches.
3. **Both KataGo builds in the installer** (Linux, Windows): OpenCL as the sidecar and Eigen (CPU) as the resource `katago-cpu/`. Fetched with `fetch-katago.* --cpu`. If an installer drops the executable bit on the resource, the app runs a copy from its data dir.
4. **The net stays bundled for now**, so the default installer works offline. The download covers setups without a bundled net. Whether releases stop bundling the net (smaller installer, but needs the internet on first start) is a roadmap decision.

## Consequences

- New dependencies: `reqwest` (+ its rustls/hyper stack, a noticeably larger build) and `sha2`.
- The installer grows by ~40 MB for the CPU build (Linux .deb: 135 → 176 MiB).
- The engine can be restarted at runtime (backend switch, after a download). An engine generation counter stops the old process's status watcher from reporting.
- macOS has no CPU build (Homebrew's KataGo only); the wizard shows the option as unavailable.

## Alternatives

- **Download with `curl` as a subprocess:** no new crates, but it is not on every Windows machine, and there would be no progress events.
- **`ureq` (blocking HTTP):** smaller, but it needs a blocking thread and has no async streaming. `reqwest` fits the tokio runtime we already have.
- **Detect the GPU automatically and pick the backend:** OpenCL failures often only show during KataGo's tuning. We show the error instead and suggest the CPU build.
