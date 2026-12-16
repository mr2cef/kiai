/** Display name of an opponent level: "full" or a rank like "5k". */
export function opponentLabel(level: string): string {
  return level === "full" ? "Full strength" : `About ${level}`;
}

/** Short tag shown next to "KataGo": "5k", "2d" or "full". */
export function opponentTag(level: string | null): string | null {
  if (!level) return null;
  return level === "full" ? "full strength" : level;
}
