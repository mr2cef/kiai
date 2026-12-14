// Synthesized cue sounds (Web Audio). No audio files needed.
// The pure helpers are unit-tested; `playCue` needs a real AudioContext.

import type { Cue, HeartbeatCue } from "../types";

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

let audioError: ((message: string) => void) | null = null;
let audioErrorShown = false;

/** Called once when the audio device cannot be opened. */
export function onAudioError(cb: (message: string) => void) {
  audioError = cb;
}

function audio(): AudioContext {
  ctx ??= new AudioContext();
  if (ctx.state === "suspended")
    ctx.resume().catch((e: unknown) => {
      if (audioErrorShown) return;
      audioErrorShown = true;
      audioError?.(
        `No sound: the audio device could not be opened (${String(e)}). ` +
          "On Linux, install the GStreamer plugins " +
          "(e.g. gst-plugins-good) and restart Kiai.",
      );
    });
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

/** Loads the bytes of a custom sound file (injected by the app, see api.ts). */
type SoundLoader = (path: string) => Promise<ArrayBuffer>;
let loader: SoundLoader | null = null;
let onSoundError: (msg: string) => void = (m) => console.warn(m);
const buffers = new Map<string, Promise<AudioBuffer>>();

export function configureCustomSounds(
  load: SoundLoader,
  onError: (msg: string) => void,
): void {
  loader = load;
  onSoundError = onError;
  buffers.clear();
}

/** Seconds between repeated beats of a custom sound. */
export function fileSpacing(duration: number): number {
  return Math.min(Math.max(duration, 0.15), 0.8);
}

function decode(ac: AudioContext, path: string): Promise<AudioBuffer> {
  let p = buffers.get(path);
  if (!p) {
    if (!loader) return Promise.reject(new Error("no sound loader"));
    p = loader(path).then((bytes) => ac.decodeAudioData(bytes));
    p.catch(() => buffers.delete(path));
    buffers.set(path, p);
  }
  return p;
}

async function playFile(cue: Cue, path: string) {
  const ac = audio();
  try {
    const buf = await decode(ac, path);
    const t0 = ac.currentTime + 0.01;
    const rate = semitoneRatio(cue.pitch);
    const spacing = fileSpacing(buf.duration / rate);
    for (let i = 0; i < cue.repeat; i++) {
      const src = ac.createBufferSource();
      const gain = ac.createGain();
      src.buffer = buf;
      src.playbackRate.value = rate;
      gain.gain.value = cue.volume;
      src.connect(gain).connect(ac.destination);
      src.start(t0 + i * spacing);
    }
  } catch (e) {
    onSoundError(`Could not play ${path}: ${e}. Using the built-in chime.`);
    playCue({ ...cue, sound: "chime" });
  }
}

/** Plays a resolved cue: a built-in synthesized sound or a custom file. */
export function playCue(cue: Cue): void {
  if (!cue.sound || cue.volume <= 0 || cue.repeat <= 0) return;
  if (!isBuiltin(cue.sound)) {
    void playFile(cue, cue.sound);
    return;
  }
  const ac = audio();
  const t0 = ac.currentTime + 0.01;
  const ratio = semitoneRatio(cue.pitch);
  for (const t of beatTimes(cue.sound, cue.repeat)) {
    beat(ac, t0 + t, cue.sound, ratio, cue.volume);
  }
}

/** Fraction of the gap to the target bpm closed on each beat. */
export const BPM_GLIDE = 0.25;

/** The bpm of the next beat when gliding from `current` toward `target`. */
export function glideBpm(current: number, target: number): number {
  const next = current + (target - current) * BPM_GLIDE;
  return Math.abs(target - next) < 0.5 ? target : next;
}

/** Seconds of audio scheduled ahead, and how often the scheduler runs (ms). */
const LOOKAHEAD = 0.3;
const TICK_MS = 100;

let heart: {
  target: HeartbeatCue;
  bpm: number;
  next: number;
  timer: ReturnType<typeof setInterval>;
} | null = null;

function scheduleBeats() {
  if (!heart) return;
  const ac = audio();
  // After a stall (hidden window), restart instead of playing a burst.
  if (heart.next < ac.currentTime) heart.next = ac.currentTime + 0.05;
  while (heart.next < ac.currentTime + LOOKAHEAD) {
    beat(ac, heart.next, "heartbeat", 1, heart.target.volume);
    heart.bpm = glideBpm(heart.bpm, heart.target.bpm);
    heart.next += 60 / heart.bpm;
  }
}

/**
 * Starts, retunes or stops (`null`) the background heartbeat. Retuning
 * glides to the new bpm, so there is no audible jump.
 */
export function setHeartbeat(cue: HeartbeatCue | null): void {
  if (!cue) {
    if (heart) clearInterval(heart.timer);
    heart = null;
    return;
  }
  if (heart) {
    heart.target = cue;
    return;
  }
  heart = {
    target: cue,
    bpm: cue.bpm,
    next: audio().currentTime + 0.1,
    timer: setInterval(scheduleBeats, TICK_MS),
  };
  scheduleBeats();
}
