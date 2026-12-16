import type { Point } from "../types";

const COLUMNS = "ABCDEFGHJKLMNOPQRST";

/** Star points (hoshi) for a board size. */
export function starPoints(size: number): Point[] {
  const edge = size >= 13 ? 3 : 2;
  const far = size - 1 - edge;
  const mid = (size - 1) / 2;
  const pts: Point[] = [
    { x: edge, y: edge },
    { x: far, y: edge },
    { x: edge, y: far },
    { x: far, y: far },
    { x: mid, y: mid },
  ];
  if (size === 19) {
    pts.push(
      { x: mid, y: edge },
      { x: mid, y: far },
      { x: edge, y: mid },
      { x: far, y: mid },
    );
  }
  return pts;
}

/** Column letters (no I) for coordinate labels. */
export function columnLabels(size: number): string[] {
  return COLUMNS.slice(0, size).split("");
}

/** GTP name of a point, e.g. {x:3,y:15} on 19x19 -> "D4". */
export function gtpName(p: Point, size: number): string {
  return `${COLUMNS[p.x]}${size - p.y}`;
}

/** Stable pseudo-random grain angle (degrees) for the white stone at x, y. */
export function stoneAngle(x: number, y: number): number {
  const h = Math.sin(x * 12.9898 + y * 78.233) * 43758.5453;
  return Math.round((h - Math.floor(h)) * 180);
}
