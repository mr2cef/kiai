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

/** The player's lead in points: "+3.5 points", "−1.0 points", "even". */
export function formatLead(points: number): string {
  if (Math.abs(points) < 0.05) return "even";
  const sign = points > 0 ? "+" : "−";
  return `${sign}${Math.abs(points).toFixed(1)} points`;
}
