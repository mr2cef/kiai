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
  brilliant: "#3fb6ff",
  excellent: "#2ecc71",
  good: "#a3d977",
  inaccuracy: "#f1c40f",
  mistake: "#e67e22",
  blunder: "#e74c3c",
};

/** "−4.2" style point loss, "0" for none. */
export function formatLoss(points: number): string {
  if (points < 0.05) return "0";
  return `−${points.toFixed(1)}`;
}

export function formatPercent(p: number): string {
  return `${Math.round(p * 100)}%`;
}
