// Synthesized cue sounds (Web Audio). No audio files needed.
// The pure helpers are unit-tested; `playCue` needs a real AudioContext.

import type { Cue } from "../types";

export type SoundName = "chime" | "click" | "thud" | "buzz" | "heartbeat";

type Voice = {
  /** Base frequency in Hz (before pitch shift). */
  freq: number;
  wave: OscillatorType;
  /** Seconds a single beat lasts. */
  length: number;
  /** Seconds between beats when repeated. */
  spacing: number;
};

export const VOICES: Record<SoundName, Voice> = {
  chime: { freq: 880, wave: "sine", length: 0.6, spacing: 0.22 },
  click: { freq: 1200, wave: "triangle", length: 0.05, spacing: 0.14 },
  thud: { freq: 110, wave: "sine", length: 0.25, spacing: 0.3 },
  buzz: { freq: 150, wave: "sawtooth", length: 0.22, spacing: 0.28 },
  heartbeat: { freq: 60, wave: "sine", length: 0.12, spacing: 0.6 },
};

export function isBuiltin(name: string): name is SoundName {
  return name in VOICES;
}

/** Frequency ratio for a semitone offset. */
export function semitoneRatio(semitones: number): number {
  return Math.pow(2, semitones / 12);
}

/** Start times (seconds, relative) of each beat of a cue. */
export function beatTimes(sound: SoundName, repeat: number): number[] {
  const v = VOICES[sound];
  return Array.from({ length: Math.max(0, repeat) }, (_, i) => i * v.spacing);
}

let ctx: AudioContext | null = null;

function audio(): AudioContext {
  ctx ??= new AudioContext();
  if (ctx.state === "suspended") void ctx.resume();
  return ctx;
}

function tone(
  ac: AudioContext,
  at: number,
  freq: number,
  wave: OscillatorType,
  length: number,
  volume: number,
  glideTo?: number,
) {
  const osc = ac.createOscillator();
  const gain = ac.createGain();
  osc.type = wave;
  osc.frequency.setValueAtTime(freq, at);
  if (glideTo) osc.frequency.exponentialRampToValueAtTime(glideTo, at + length);
  gain.gain.setValueAtTime(0.0001, at);
  gain.gain.exponentialRampToValueAtTime(Math.max(volume, 0.0002), at + 0.005);
  gain.gain.exponentialRampToValueAtTime(0.0001, at + length);
  let out: AudioNode = gain;
  if (wave === "sawtooth") {
    const lp = ac.createBiquadFilter();
    lp.type = "lowpass";
    lp.frequency.value = 1200;
    gain.connect(lp);
    out = lp;
  }
  osc.connect(gain);
  out.connect(ac.destination);
  osc.start(at);
  osc.stop(at + length + 0.02);
}

function beat(
  ac: AudioContext,
  at: number,
  name: SoundName,
  ratio: number,
  vol: number,
) {
  const v = VOICES[name];
  const f = v.freq * ratio;
  switch (name) {
    case "chime":
      tone(ac, at, f, "sine", v.length, vol);
      tone(ac, at, f * 2, "sine", v.length * 0.6, vol * 0.25);
      break;
    case "thud":
      tone(ac, at, f, "sine", v.length, vol, f * 0.6);
      break;
    case "heartbeat":
      tone(ac, at, f, "sine", v.length, vol, f * 0.7);
      tone(ac, at + 0.18, f * 0.9, "sine", v.length, vol * 0.7, f * 0.6);
      break;
    default:
      tone(ac, at, f, v.wave, v.length, vol);
  }
}

/** Plays a resolved cue. Custom sound files are not supported yet (WP 2.2). */
export function playCue(cue: Cue): void {
  if (!cue.sound || cue.volume <= 0 || cue.repeat <= 0) return;
  if (!isBuiltin(cue.sound)) {
    console.warn(`custom sound files are not supported yet: ${cue.sound}`);
    return;
  }
  const ac = audio();
  const t0 = ac.currentTime + 0.01;
  const ratio = semitoneRatio(cue.pitch);
  for (const t of beatTimes(cue.sound, cue.repeat)) {
    beat(ac, t0 + t, cue.sound, ratio, cue.volume);
  }
}
