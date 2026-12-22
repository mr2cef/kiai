// The "Response time" slider: the longest the AI waits before a difficult
// move. The steps come from feedback.toml (`[thinking]`).

/** A step in words: "Instant", "up to 30 s", "up to 2 min". */
export function responseLabel(secs: number): string {
  if (secs <= 0) return "Instant";
  return `up to ${shortTime(secs)}`;
}

/** "30 s", "2 min", "1.5 min". */
export function shortTime(secs: number): string {
  if (secs < 60) return `${secs} s`;
  return `${Math.round((secs / 60) * 10) / 10} min`;
}

/** Slider position of `secs`: the closest step, as the steps may change. */
export function responseIndex(steps: number[], secs: number): number {
  let best = 0;
  steps.forEach((s, i) => {
    if (Math.abs(s - secs) < Math.abs(steps[best] - secs)) best = i;
  });
  return best;
}
