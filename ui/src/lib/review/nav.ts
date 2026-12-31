// Pure helpers for the review screen: navigation, graph geometry, labels.
// Kept free of Svelte so they are unit-tested.

import type { Color, Grade, MoveRating, NodeView, Point } from "../types";
import type { Unit } from "../theme/prefs.svelte";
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

/** What the ↑ ↓ keys jump to. */
export type Stop = "mistake" | "comment" | "key" | "variation";

/** The next position on `line` with a mistake, a comment, a ★ or variations. */
export function findStop(
  nodes: NodeView[],
  line: number[],
  cursor: number,
  dir: 1 | -1,
  stop: Stop,
  player: Color | null,
): number | null {
  if (stop === "mistake")
    return findMistake(nodes, line, cursor, dir, "mistake", player);
  for (
    let i = line.indexOf(cursor) + dir;
    i >= 0 && i < line.length;
    i += dir
  ) {
    const n = nodes[line[i]];
    const found = {
      comment: !!n.comment,
      key: n.hotspot,
      variation: n.children.length > 1,
    };
    if (found[stop]) return n.id;
  }
  return null;
}

/** The node on `line` after move `number`. */
export function atMove(
  nodes: NodeView[],
  line: number[],
  number: number,
): number | null {
  return line.find((id) => nodes[id].moveNumber === number) ?? null;
}

export type Found = { id: number; moveNumber: number; text: string };

/** Positions whose name or comment has all the words, in reading order. */
export function search(nodes: NodeView[], words: string): Found[] {
  const wanted = words.toLowerCase().split(/\s+/).filter(Boolean);
  if (!wanted.length) return [];
  const found: Found[] = [];
  const open = [0]; // from the start, so deleted variations are left out
  while (open.length) {
    const n = nodes[open.pop()!];
    const text = [n.name, n.comment].filter(Boolean).join(": ");
    const lower = text.toLowerCase();
    if (wanted.every((w) => lower.includes(w)))
      found.push({ id: n.id, moveNumber: n.moveNumber, text });
    open.push(...n.children.toReversed());
  }
  return found;
}

/** Whether deleting all other variations would change anything. */
export function hasOthers(nodes: NodeView[], id: number): boolean {
  for (let p = nodes[id].parent; p !== null; p = nodes[p].parent)
    if (nodes[p].children.length > 1) return true;
  return false;
}

/** The variation `id` belongs to: its first node and place among others. */
export function branch(
  nodes: NodeView[],
  id: number,
): { node: number; index: number } | null {
  for (let n = nodes[id]; n.parent !== null; n = nodes[n.parent]) {
    const siblings = nodes[n.parent].children;
    if (siblings.length > 1)
      return { node: n.id, index: siblings.indexOf(n.id) };
  }
  return null;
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

/** A lead in the chosen unit, 0 = even: points, or percent beyond 50. */
export function leadIn(n: NodeView, unit: Unit): number | null {
  if (unit === "points") return n.scoreLead;
  return n.winrate === null ? null : (n.winrate - 0.5) * 100;
}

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
  unit: Unit = "points",
): { points: GraphPoint[]; scale: number } {
  const leads = line
    .map((id) => leadIn(nodes[id], unit))
    .filter((l): l is number => l !== null);
  const scale =
    unit === "percent"
      ? 50
      : Math.max(minScale, ...leads.map((l) => Math.abs(l)));
  const n = Math.max(1, line.length - 1);
  const points: GraphPoint[] = [];
  line.forEach((id, i) => {
    const lead = leadIn(nodes[id], unit);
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

/** Who is ahead: "Black +2.1" or "Black 61%". */
export function formatLead(n: NodeView, unit: Unit): string | null {
  const lead = leadIn(n, unit);
  if (lead === null) return null;
  const who = lead >= 0 ? "Black" : "White";
  return unit === "points"
    ? `${who} +${Math.abs(lead).toFixed(1)}`
    : `${who} ${Math.round(50 + Math.abs(lead))}%`;
}

/** What a move cost, short enough for the board: "0", "−1.4", "−8%". */
export function shortLoss(points: number, winrate: number, unit: Unit): string {
  const loss =
    unit === "points" ? points.toFixed(1) : String(Math.round(winrate * 100));
  if (Number(loss) <= 0) return "0";
  return unit === "points" ? `−${loss}` : `−${loss}%`;
}

/** The same in words. */
export function lossInWords(r: MoveRating, unit: Unit): string {
  if (unit === "points")
    return r.pointLoss < 0.05
      ? "No points lost"
      : `${r.pointLoss.toFixed(1)} points lost`;
  // The best move costs nothing; the rest is noise of the search.
  const lost = r.pointLoss > 0 ? Math.round(-r.winrateDelta * 100) : 0;
  return lost < 1 ? "No win chance lost" : `${lost}% win chance lost`;
}
