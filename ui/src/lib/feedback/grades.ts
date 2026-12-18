import type { Grade } from "../types";

export const GRADE_LABEL: Record<Grade, string> = {
  brilliant: "Brilliant",
  excellent: "Excellent",
  good: "Good",
  inaccuracy: "Inaccuracy",
  mistake: "Mistake",
  blunder: "Blunder",
};

/** "−4.2" style point loss, "0" for none. */
export function formatLoss(points: number): string {
  if (points < 0.05) return "0";
  return `−${points.toFixed(1)}`;
}

export function formatPercent(p: number): string {
  return `${Math.round(p * 100)}%`;
}
