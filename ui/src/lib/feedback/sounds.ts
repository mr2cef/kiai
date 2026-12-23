// Cue playback (Web Audio). Built-in sounds are recordings shipped in
// `static/sounds/<name>.ogg`; Rust resolves the roles of a sound set to
// those names. Anything with a path separator or extension is a user file.
// The pure helpers are unit-tested; playback needs a real AudioContext.

import type { Cue, HeartbeatCue } from "../types";

/** A library sound name (no path, no extension) rather than a user file. */
export function isBuiltin(name: string): boolean {
  return /^[a-z0-9_]+$/.test(name);
}

/** URL of a library sound. */
export function builtinUrl(name: string): string {
  return `/sounds/${name}.ogg`;
}

/** Frequency ratio for a semitone offset. */
export function semitoneRatio(semitones: number): number {
  return Math.pow(2, semitones / 12);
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
  for (const k of buffers.keys()) if (!isBuiltin(k)) buffers.delete(k);
}

/** Fallback when a user file cannot be played. */
const FALLBACK = "goban_excellent";

/** Seconds between repeated beats of a sound. */
export function fileSpacing(duration: number): number {
  return Math.min(Math.max(duration, 0.15), 0.8);
}

async function fetchBuiltin(name: string): Promise<ArrayBuffer> {
  const r = await fetch(builtinUrl(name));
  if (!r.ok) throw new Error(`HTTP ${r.status}`);
  return r.arrayBuffer();
}

function decode(ac: AudioContext, path: string): Promise<AudioBuffer> {
  let p = buffers.get(path);
  if (!p) {
    let bytes: Promise<ArrayBuffer>;
    if (isBuiltin(path)) bytes = fetchBuiltin(path);
    else if (loader) bytes = loader(path);
    else return Promise.reject(new Error("no sound loader"));
    p = bytes.then((b) => ac.decodeAudioData(b));
    p.catch(() => buffers.delete(path));
    buffers.set(path, p);
  }
  return p;
}

/**
 * Small random variation of rate and gain, so a sound heard on every move
 * (the stone) does not sound mechanical. `amount` 0 = none.
 */
export function humanize(amount: number, random = Math.random) {
  return {
    rate: 1 + (random() * 2 - 1) * 0.03 * amount,
    gain: 1 + (random() * 2 - 1) * 0.12 * amount,
  };
}

async function playFile(cue: Cue, path: string, vary = 0) {
  const ac = audio();
  try {
    const buf = await decode(ac, path);
    const t0 = ac.currentTime + 0.01;
    const h = humanize(vary);
    const rate = semitoneRatio(cue.pitch) * h.rate;
    const spacing = fileSpacing(buf.duration / rate);
    for (let i = 0; i < cue.repeat; i++) {
      const src = ac.createBufferSource();
      const gain = ac.createGain();
      src.buffer = buf;
      src.playbackRate.value = rate;
      gain.gain.value = Math.min(1, cue.volume * h.gain);
      src.connect(gain).connect(ac.destination);
      src.start(t0 + i * spacing);
    }
  } catch (e) {
    if (isBuiltin(path)) {
      onSoundError(`Could not play the built-in sound ${path}: ${e}.`);
      return;
    }
    onSoundError(`Could not play ${path}: ${e}. Using a built-in sound.`);
    void playFile({ ...cue, sound: FALLBACK }, FALLBACK);
  }
}

/**
 * Plays a resolved cue: a built-in sound or a custom file. `vary` (0–1)
 * adds a little random variation, used for the stone sound.
 */
export function playCue(cue: Cue, vary = 0): void {
  if (!cue.sound || cue.volume <= 0 || cue.repeat <= 0) return;
  void playFile(cue, cue.sound, vary);
}

/**
 * Kiai's stone takes and the capture (`coach::STONE_TAKES`), decoded at
 * start: each move picks a different take, so none may wait for decoding.
 */
export const STONE_SOUNDS = [
  "goban_stone",
  "goban_stone_2",
  "goban_stone_3",
  "goban_stone_4",
  "goban_stone_5",
  "goban_capture",
];

/** Decodes a sound ahead of time so the first play has no delay. */
export function preload(name: string): void {
  void decode(audio(), name).catch(() => {});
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
  /** Decoded beat; `null` until loaded. */
  buffer: AudioBuffer | null;
} | null = null;

function loadBeat(sound: string) {
  decode(audio(), sound).then(
    (b) => {
      if (heart && heart.target.sound === sound) heart.buffer = b;
    },
    (e) => onSoundError(`Could not play the heartbeat ${sound}: ${e}.`),
  );
}

function scheduleBeats() {
  if (!heart) return;
  const ac = audio();
  // After a stall (hidden window), restart instead of playing a burst.
  if (heart.next < ac.currentTime) heart.next = ac.currentTime + 0.05;
  while (heart.next < ac.currentTime + LOOKAHEAD) {
    if (heart.buffer) {
      const src = ac.createBufferSource();
      const gain = ac.createGain();
      src.buffer = heart.buffer;
      gain.gain.value = heart.target.volume;
      src.connect(gain).connect(ac.destination);
      src.start(heart.next);
    }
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
    const changed = heart.target.sound !== cue.sound;
    heart.target = cue;
    if (changed) {
      heart.buffer = null;
      loadBeat(cue.sound);
    }
    return;
  }
  heart = {
    target: cue,
    bpm: cue.bpm,
    next: audio().currentTime + 0.1,
    timer: setInterval(scheduleBeats, TICK_MS),
    buffer: null,
  };
  loadBeat(cue.sound);
  scheduleBeats();
}
