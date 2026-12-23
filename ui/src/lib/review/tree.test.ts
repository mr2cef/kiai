import { describe, expect, it } from "vitest";
import type { NodeView } from "../types";
import { layoutTree } from "./tree";

const tree = (children: number[][]) =>
  children.map((c, id) => ({ id, children: c }) as unknown as NodeView);

const at = (children: number[][]) =>
  Object.fromEntries(
    layoutTree(tree(children)).nodes.map((n) => [n.id, `${n.x},${n.y}`]),
  );

describe("tree layout", () => {
  it("keeps the main line on top and shares rows", () => {
    // 0-1-2-3, 4 beside 1, 5 beside 3
    const p = at([[1, 4], [2], [3, 5], [], [], []]);
    expect(p).toEqual({
      0: "0,0",
      1: "1,0",
      2: "2,0",
      3: "3,0",
      5: "3,1",
      4: "1,1",
    });
  });

  it("never puts two nodes on one place", () => {
    const children = [
      [1, 6, 9],
      [2, 7],
      [3],
      [4, 8],
      [5],
      [],
      [10],
      [11],
      [12, 14],
      [],
      [],
      [],
      [13],
      [],
      [],
    ];
    const { nodes, width, height } = layoutTree(tree(children));
    expect(nodes).toHaveLength(children.length);
    expect(new Set(nodes.map((n) => `${n.x},${n.y}`)).size).toBe(nodes.length);
    expect(width).toBe(Math.max(...nodes.map((n) => n.x)) + 1);
    expect(height).toBe(Math.max(...nodes.map((n) => n.y)) + 1);
  });

  it("copes with very long and very nested records", () => {
    const children = Array.from({ length: 6000 }, (_, i) =>
      i % 2 ? [] : i + 2 < 6000 ? [i + 1, i + 2] : [],
    );
    // The very last one is a leaf nobody points to.
    expect(layoutTree(tree(children)).nodes).toHaveLength(5999);
  });
});
