// Pure helpers for the review screen: navigation, graph geometry, labels.
// Kept free of Svelte so they are unit-tested.

import type { Color, Grade, NodeView, Point } from "../types";
import { GRADES } from "../types";

/** Index of `grade` from best (0) to worst. */
export function gradeIndex(grade: Grade): number {
  return GRADES.indexOf(grade);
}

/**
 * The next (dir = 1) or previous (dir = −1) node on `line` after `cursor`
 * whose move is rated `minGrade` or worse, optionally only for `player`.
 */
export function findMistake(
  nodes: NodeView[],
  line: number[],
  cursor: number,
  dir: 1 | -1,
  minGrade: Grade,
  player: Color | null = null,
): number | null {
  const at = line.indexOf(cursor);
  const min = gradeIndex(minGrade);
  for (let i = at + dir; i >= 0 && i < line.length; i += dir) {
    const n = nodes[line[i]];
    const r = n.rating;
    if (!r || gradeIndex(r.grade) < min) continue;
    if (player && r.player !== player) continue;
    return n.id;
  }
  return null;
}

/** One step along the line (dir = ±1), staying inside it. */
export function step(line: number[], cursor: number, dir: number): number {
  const at = line.indexOf(cursor);
  const i = Math.min(line.length - 1, Math.max(0, at + dir));
  return line[i];
}

/** Letters A, B, C … for the variations (children) of a node. */
export function variationLabels(
  nodes: NodeView[],
  id: number,
): { id: number; point: Point | null; label: string; gtp: string | null }[] {
  return nodes[id].children.map((c, i) => ({
    id: c,
    point: nodes[c].point,
    label: String.fromCharCode(65 + i),
    gtp: nodes[c].gtp,
  }));
}

export type GraphPoint = { id: number; x: number; y: number; lead: number };

/**
 * Score-lead line for the graph. x spans 0..width over the line, y maps
 * ±`scale` points to 0..height (Black up). Nodes without analysis are
 * skipped. `scale` grows to fit the largest lead, at least `minScale`.
 */
export function graphPoints(
  nodes: NodeView[],
  line: number[],
  width: number,
  height: number,
  minScale = 10,
): { points: GraphPoint[]; scale: number } {
  const leads = line
    .map((id) => nodes[id].scoreLead)
    .filter((l): l is number => l !== null);
  const scale = Math.max(minScale, ...leads.map((l) => Math.abs(l)));
  const n = Math.max(1, line.length - 1);
  const points: GraphPoint[] = [];
  line.forEach((id, i) => {
    const lead = nodes[id].scoreLead;
    if (lead === null) return;
    points.push({
      id,
      x: (i / n) * width,
      y: height / 2 - (lead / scale) * (height / 2),
      lead,
    });
  });
  return { points, scale };
}

/** Line index nearest to an x position on the graph. */
export function nodeAtX(line: number[], x: number, width: number): number {
  const n = Math.max(1, line.length - 1);
  const i = Math.round((Math.min(Math.max(x, 0), width) / width) * n);
  return line[Math.min(i, line.length - 1)];
}

/** "B+3.5" / "W+0.5" for Black's score lead. */
export function formatLead(lead: number): string {
  return lead >= 0 ? `B+${lead.toFixed(1)}` : `W+${(-lead).toFixed(1)}`;
}
