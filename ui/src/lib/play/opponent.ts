// Who the player can play against. The names of running and saved games come
// from Rust (`AiStrength`'s Display); here are the choices of the form.

import type { AiStrength } from "../types";

/** `human` and `pro` need KataGo's human net. */
export type OpponentKind = "human" | "pro" | "katago";

export const KINDS: { id: OpponentKind; label: string; hint: string }[] = [
  {
    id: "human",
    label: "Human-like",
    hint: "Plays like a person of this rank, mistakes included.",
  },
  {
    id: "pro",
    label: "Past pros",
    hint: "The style of professionals of that time, not their full strength.",
  },
  {
    id: "katago",
    label: "KataGo",
    hint: "The engine itself. Below full strength it overlooks moves.",
  },
];

/** Periods offered for "Past pros"; the net knows 1800 to 2023. */
export const PERIODS: { year: number; label: string }[] = [
  { year: 1850, label: "1850s" },
  { year: 1935, label: "1930s" },
  { year: 1985, label: "1980s" },
  { year: 2020, label: "2020s" },
];

const DEFAULT_RANK = "10k";

export function kindOf(s: AiStrength): OpponentKind {
  return s.type === "human" || s.type === "pro" ? s.type : "katago";
}

export function needsHumanNet(s: AiStrength): boolean {
  return kindOf(s) !== "katago";
}

/** Switches the kind; a rank carries over between the kinds that have one. */
export function withKind(s: AiStrength, kind: OpponentKind): AiStrength {
  if (kindOf(s) === kind) return s;
  const rank = "rank" in s ? s.rank : null;
  switch (kind) {
    case "human":
      return { type: "human", rank: rank ?? DEFAULT_RANK, classic: false };
    case "pro":
      return { type: "pro", year: 1985 };
    case "katago":
      return rank ? { type: "rank", rank } : { type: "full" };
  }
}

/** First choice of a new player: a human-like opponent if that is possible. */
export function defaultOpponent(humanNet: boolean): AiStrength {
  return humanNet
    ? { type: "human", rank: DEFAULT_RANK, classic: false }
    : { type: "full" };
}

/** Slider position on `levels` (weakest first), with full strength last. */
export function levelIndex(levels: string[], s: AiStrength): number {
  if (s.type === "full") return levels.length;
  return "rank" in s ? Math.max(0, levels.indexOf(s.rank)) : 0;
}

/** The strength at a slider position, keeping the kind. */
export function atLevel(
  levels: string[],
  s: AiStrength,
  index: number,
): AiStrength {
  const rank = levels[index];
  if (s.type === "human") return { ...s, rank: rank ?? s.rank };
  return rank ? { type: "rank", rank } : { type: "full" };
}

/** The opponent in one line, for "Last time: …". */
export function inWords(s: AiStrength): string {
  switch (s.type) {
    case "human":
      return `Human-like ${s.rank}${s.classic ? ", classic" : ""}`;
    case "pro":
      return `Past pros, ${PERIODS.find((p) => p.year === s.year)?.label ?? s.year}`;
    case "rank":
      return `KataGo, about ${s.rank}`;
    case "full":
      return "KataGo, full strength";
  }
}

/** Text next to the slider. */
export function levelLabel(s: AiStrength): string {
  if (s.type === "full") return "Full strength";
  if (s.type === "human") return s.rank;
  return s.type === "rank" ? `About ${s.rank}` : "";
}
