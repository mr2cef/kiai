// UI preferences that live only in this window (localStorage): color theme
// and what the play screen shows. Feedback and sound settings live in
// feedback.toml (Rust).

import type { AiStrength, Color, Grade } from "../types";
import { DEFAULT_SEED, palette, type Mode } from "./palette";

export type Unit = "points" | "percent";
export type Scheme = "system" | "light" | "dark";

type Stored = {
  seed: number;
  scheme: Scheme;
  showWinrate: boolean;
  /** KataGo visits per analysed position (play and review). */
  visits: number;
  /** Longest wait of the AI before a difficult move, in seconds. */
  thinkingSecs: number;
  /** The same for human-like opponents, who think by default. */
  thinkingSecsHuman: number;
  /** The last opponent; null: nothing chosen yet. */
  opponent: AiStrength | null;
  /** The other choices of the last new game. */
  size: number;
  color: Color;
  handicap: number;
  /** Leads and losses in points or as win chance. */
  unit: Unit;
  /** Review: what KataGo shows on the board. */
  showTerritory: boolean;
  showCandidates: boolean;
  /** The KataGo part of the review panel is open. */
  kataOpen: boolean;
  /** Shown to friends in a shared review. */
  name: string;
};

const KEY = "kiai.prefs";
const DEFAULTS: Stored = {
  seed: DEFAULT_SEED,
  scheme: "system",
  showWinrate: false,
  visits: 200,
  thinkingSecs: 0,
  thinkingSecsHuman: 10,
  opponent: null,
  size: 9,
  color: "black",
  handicap: 0,
  unit: "points",
  showTerritory: false,
  showCandidates: true,
  kataOpen: false,
  name: "",
};

function load(): Stored {
  try {
    const raw = globalThis.localStorage?.getItem(KEY);
    return raw ? { ...DEFAULTS, ...JSON.parse(raw) } : { ...DEFAULTS };
  } catch {
    return { ...DEFAULTS };
  }
}

const darkQuery = () => globalThis.matchMedia?.("(prefers-color-scheme: dark)");

class Prefs {
  seed = $state(DEFAULT_SEED);
  scheme = $state<Scheme>("system");
  showWinrate = $state(false);
  visits = $state(200);
  thinkingSecs = $state(0);
  thinkingSecsHuman = $state(10);
  opponent = $state<AiStrength | null>(null);
  size = $state(9);
  color = $state<Color>("black");
  handicap = $state(0);
  unit = $state<Unit>("points");
  showTerritory = $state(false);
  showCandidates = $state(true);
  kataOpen = $state(false);
  name = $state("");
  systemDark = $state(darkQuery()?.matches ?? true);

  mode: Mode = $derived(
    this.scheme === "system"
      ? this.systemDark
        ? "dark"
        : "light"
      : this.scheme,
  );
  palette = $derived(palette(this.seed, this.mode));

  constructor() {
    const s = load();
    this.seed = s.seed;
    this.scheme = s.scheme;
    this.showWinrate = s.showWinrate;
    this.visits = s.visits;
    this.thinkingSecs = s.thinkingSecs;
    this.thinkingSecsHuman = s.thinkingSecsHuman;
    this.opponent = s.opponent;
    this.size = s.size;
    this.color = s.color;
    this.handicap = s.handicap;
    this.unit = s.unit;
    this.showTerritory = s.showTerritory;
    this.showCandidates = s.showCandidates;
    this.kataOpen = s.kataOpen;
    this.name = s.name;
  }

  save() {
    const s: Stored = {
      seed: this.seed,
      scheme: this.scheme,
      showWinrate: this.showWinrate,
      visits: this.visits,
      thinkingSecs: this.thinkingSecs,
      thinkingSecsHuman: this.thinkingSecsHuman,
      opponent: this.opponent,
      size: this.size,
      color: this.color,
      handicap: this.handicap,
      unit: this.unit,
      showTerritory: this.showTerritory,
      showCandidates: this.showCandidates,
      kataOpen: this.kataOpen,
      name: this.name,
    };
    try {
      globalThis.localStorage?.setItem(KEY, JSON.stringify(s));
    } catch {
      // Private mode or full storage: the choice lasts for this session.
    }
  }
}

export const prefs = new Prefs();

/** A cue's own color, or the theme's color for the grade (`auto`). */
export function gradeColor(grade: Grade, cueColor?: string | null): string {
  return cueColor && cueColor.startsWith("#")
    ? cueColor
    : prefs.palette.grades[grade];
}

/** Writes the theme into CSS custom properties and keeps it current. */
export function applyTheme(): () => void {
  const q = darkQuery();
  const onChange = (e: MediaQueryListEvent) => (prefs.systemDark = e.matches);
  q?.addEventListener("change", onChange);
  const stop = $effect.root(() => {
    $effect(() => {
      const root = document.documentElement;
      for (const [k, v] of Object.entries(prefs.palette.tokens)) {
        root.style.setProperty(`--${k}`, v);
      }
      root.style.colorScheme = prefs.mode;
      root.dataset.mode = prefs.mode;
    });
    $effect(() => prefs.save());
  });
  return () => {
    q?.removeEventListener("change", onChange);
    stop();
  };
}
