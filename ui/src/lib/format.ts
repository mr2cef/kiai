/** Formats a list of board sizes as "9×9, 13×13, 19×19". */
export function formatBoardSizes(sizes: number[]): string {
  return sizes.map((s) => `${s}×${s}`).join(", ");
}
