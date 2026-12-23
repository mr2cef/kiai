// Places the variation tree: the main line runs along the top row, every
// variation below the move it starts from.

import type { NodeView } from "../types";

export type Placed = { id: number; x: number; y: number };
export type TreeLayout = { nodes: Placed[]; width: number; height: number };

/** Columns and rows, counted from 0. The root is at (0, 0). */
export function layoutTree(nodes: NodeView[]): TreeLayout {
  const placed: Placed[] = [];
  /** Leftmost taken column of each row; lines are placed right to left. */
  const taken: number[] = [];
  let width = 0;
  // A stack instead of recursion: variations can be nested deeply.
  const todo = [{ id: 0, x: 0, above: -1 }];
  while (todo.length) {
    const { id, x, above } = todo.pop()!;
    const line = [id];
    while (nodes[line[line.length - 1]].children.length)
      line.push(nodes[line[line.length - 1]].children[0]);
    let y = above + 1;
    while ((taken[y] ?? Infinity) <= x + line.length) y++;
    for (let row = above + 1; row <= y; row++)
      // The connecting line needs the way down.
      taken[row] = Math.min(taken[row] ?? Infinity, row < y ? x - 1 : x);
    width = Math.max(width, x + line.length);
    line.forEach((n, i) => placed.push({ id: n, x: x + i, y }));
    // The last one pushed is placed first: the rightmost branch, and of
    // several at one move the first.
    line.forEach((n, i) =>
      nodes[n].children
        .slice(1)
        .reverse()
        .forEach((c) => todo.push({ id: c, x: x + i + 1, above: y })),
    );
  }
  return { nodes: placed, width, height: taken.length };
}
