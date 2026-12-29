# ADR 0014: The processor first, and no second freeze

## Status

Accepted, 2026-12-29. Issue #48. Changes the default of ADR 0002.

## Context

On a computer with integrated AMD graphics (Renoir) the whole computer froze three times while KataGo loaded a 384-channel net on the graphics card. The likely cause is KataGo's OpenCL tuning; that is not proven. The graphics card was the default, and KataGo started on it while the first-start wizard was still open, so choosing the processor there came too late.

The processor is slower. Measured on a processor with 16 threads, 200 visits per position: 10 to 17 seconds with the Standard net (b18), 1 to 1.5 seconds with Light (b10).

## Decision

1. **The wizard offers the processor with the Light net.** The graphics card is a choice, with a warning about integrated graphics. macOS has no KataGo for the processor and keeps the graphics card. Saved choices do not change.
2. **KataGo does not start before the wizard is done.**
3. **The Linux and Windows installers bring the Light net** (11 MB) next to the Standard net, so the default works offline.
4. **A marker on disk** (`src-tauri/src/gpu_guard.rs`): before each start on the graphics card, also the restart for the human net, Kiai writes a file to `<app data>/gpu-start/` and syncs it. It goes away when KataGo is ready or has ended, and when Kiai closes. Kiai holds a lock on it, so a second window does not take it for a freeze.
5. **A marker left behind** means that the computer may have frozen. Kiai then saves the processor and the Light net as the choice and says why. Without a KataGo for the processor (macOS), or if the choice cannot be saved, KataGo does not start until the user presses Restart.

## Consequences

- A computer freezes at most once, unless the user chooses the graphics card again. The engine settings keep a warning there (`gpu_froze` in `engine.toml`).
- If Kiai is killed or crashes while KataGo loads on the graphics card, that counts as a freeze too. It cannot be told apart safely, and the way back is one click.
- Only freezes until KataGo is ready are noticed, not later ones.
- New users with a good graphics card start with a weaker net and have to choose the graphics card for more.

## Alternatives

- **Recognise integrated graphics and only then use the processor**: needs OpenCL or a system API per platform, and which chips are affected is not known.
- **Compare the boot id** to tell a crash of Kiai from a freeze: only easy on Linux, and it misses a freeze of the desktop alone.
- **Standard net on the processor**: too slow for live feedback.
