// Formatting for the model download progress.

/** Bytes as megabytes with one decimal, e.g. "97.6 MB". */
export function formatMb(bytes: number): string {
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

/** Whole percent, clamped to 0–100. */
export function percent(received: number, total: number): number {
  if (total <= 0) return 0;
  return Math.min(100, Math.max(0, Math.floor((received / total) * 100)));
}
