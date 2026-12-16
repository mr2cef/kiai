import type { Grade } from "../types";

export const GRADE_LABEL: Record<Grade, string> = {
  brilliant: "Brilliant",
  excellent: "Excellent",
  good: "Good",
  inaccuracy: "Inaccuracy",
  mistake: "Mistake",
  blunder: "Blunder",
};

/** Fallback colors when a grade has no cue (below min_grade). */
export const GRADE_COLOR: Record<Grade, string> = {
  brilliant: "#7cc0e8",
  excellent: "#86c79a",
  good: "#bccb8f",
  inaccuracy: "#e3b55a",
  mistake: "#de8a4f",
  blunder: "#d0503f",
};

/** "−4.2" style point loss, "0" for none. */
export function formatLoss(points: number): string {
  if (points < 0.05) return "0";
  return `−${points.toFixed(1)}`;
}

export function formatPercent(p: number): string {
  return `${Math.round(p * 100)}%`;
}
