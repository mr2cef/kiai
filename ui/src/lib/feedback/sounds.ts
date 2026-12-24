// Cue playback. Rust plays the sounds (src-tauri/src/sound.rs, ADR 0013) and
// reports problems as `error` events.

import { invoke } from "@tauri-apps/api/core";
import type { Cue, HeartbeatCue } from "../types";

const failed = (e: unknown) => console.warn("sound:", e);

/**
 * Plays a resolved cue: a built-in sound or a custom file. `vary` (0–1)
 * adds a little random variation, used for the stone sound.
 */
export function playCue(cue: Cue, vary = 0): void {
  if (!cue.sound) return;
  invoke("play_cue", { cue, vary }).catch(failed);
}

/** Starts, retunes or stops (`null`) the background heartbeat. */
export function setHeartbeat(cue: HeartbeatCue | null): void {
  invoke("set_heartbeat", { cue }).catch(failed);
}
