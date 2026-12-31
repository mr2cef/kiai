import { describe, expect, it } from "vitest";
import type { Grade, NodeView } from "../types";
import {
  atMove,
  branch,
  findMistake,
  findStop,
  formatLead,
  graphPoints,
  hasOthers,
  lossInWords,
  nodeAtX,
  search,
  shortLoss,
  step,
  variationLabels,
} from "./nav";

function node(
  id: number,
  grade: Grade | null,
  player: "black" | "white" = "black",
  lead: number | null = 0,
  children: number[] = [],
): NodeView {
  return {
    id,
    parent: id === 0 ? null : id - 1,
    children,
    moveNumber: id,
    color: id === 0 ? null : player,
    point: id === 0 ? null : { x: id, y: id },
    gtp: id === 0 ? null : `X${id}`,
    rating: grade
      ? {
          player,
          move: `X${id}`,
          grade,
          pointLoss: 1,
          winrateDelta: 0,
          winrateAfter: 0.5,
          scoreLeadAfter: 0,
          best: null,
          wasUrgent: false,
          confidence: "final",
        }
      : null,
    scoreLead: lead,
    winrate: 0.5,
    comment: null,
    name: null,
    moveNote: null,
    positionNote: null,
    hotspot: false,
  };
}

const nodes = [
  node(0, null, "black", 0, [1, 5]),
  node(1, "good", "black", 2),
  node(2, "mistake", "white", 6),
  node(3, "blunder", "black", -4),
  node(4, "inaccuracy", "white", null),
  node(5, "excellent", "black", 1),
];
const line = [0, 1, 2, 3, 4];

describe("review navigation", () => {
  it("finds the next and previous mistake", () => {
    expect(findMistake(nodes, line, 0, 1, "mistake")).toBe(2);
    expect(findMistake(nodes, line, 2, 1, "mistake")).toBe(3);
    expect(findMistake(nodes, line, 3, 1, "mistake")).toBeNull();
    expect(findMistake(nodes, line, 4, -1, "mistake")).toBe(3);
    expect(findMistake(nodes, line, 0, 1, "mistake", "black")).toBe(3);
    expect(findMistake(nodes, line, 0, 1, "inaccuracy", "white")).toBe(2);
  });

  it("steps along the line without leaving it", () => {
    expect(step(line, 0, -1)).toBe(0);
    expect(step(line, 2, 1)).toBe(3);
    expect(step(line, 4, 5)).toBe(4);
  });

  it("labels variations A, B …", () => {
    const v = variationLabels(nodes, 0);
    expect(v.map((x) => x.label)).toEqual(["A", "B"]);
    expect(v[1].id).toBe(5);
  });

  it("maps score leads to graph coordinates", () => {
    const { points, scale } = graphPoints(nodes, line, 100, 50);
    expect(scale).toBe(10); // minimum
    expect(points).toHaveLength(4); // node 4 has no analysis
    expect(points[0]).toMatchObject({ x: 0, y: 25 });
    expect(points[2].y).toBeLessThan(25); // Black ahead = up
    expect(points[3].y).toBeGreaterThan(25);
    expect(graphPoints(nodes, line, 100, 50, 3).scale).toBe(6);
  });

  it("picks the node nearest to an x position", () => {
    expect(nodeAtX(line, 0, 100)).toBe(0);
    expect(nodeAtX(line, 49, 100)).toBe(2);
    expect(nodeAtX(line, 999, 100)).toBe(4);
  });

  it("shows leads and losses in points or percent", () => {
    const n = { ...nodes[1], scoreLead: -3.46, winrate: 0.39 };
    expect(formatLead(n, "points")).toBe("White +3.5");
    expect(formatLead(n, "percent")).toBe("White 61%");
    expect(formatLead(nodes[4], "points")).toBeNull();
    expect(shortLoss(1.44, 0.08, "points")).toBe("−1.4");
    expect(shortLoss(1.44, 0.08, "percent")).toBe("−8%");
    expect(shortLoss(0.01, 0.004, "points")).toBe("0");
    expect(shortLoss(0.01, 0.004, "percent")).toBe("0");
    const rating = { ...nodes[2].rating!, winrateDelta: -0.12 };
    expect(lossInWords(rating, "points")).toBe("1.0 points lost");
    expect(lossInWords(rating, "percent")).toBe("12% win chance lost");
    expect(lossInWords({ ...rating, pointLoss: 0 }, "percent")).toContain("No");
    const { points, scale } = graphPoints(
      [{ ...n, id: 0 }],
      [0],
      100,
      50,
      10,
      "percent",
    );
    expect(scale).toBe(50);
    expect(points[0].y).toBeCloseTo(30.5);
  });

  it("jumps to comments, variations and move numbers", () => {
    const list = nodes.map((n) =>
      n.id === 3 ? { ...n, comment: "Look", children: [4, 5] } : n,
    );
    expect(findStop(list, line, 0, 1, "comment", null)).toBe(3);
    expect(findStop(list, line, 4, -1, "variation", null)).toBe(3);
    const key = list.map((n) => ({ ...n, hotspot: n.id === 2 }));
    expect(findStop(key, line, 0, 1, "key", null)).toBe(2);
    expect(findStop(key, line, 2, 1, "key", null)).toBeNull();
    expect(findStop(list, line, 0, 1, "mistake", "black")).toBe(3);
    expect(findStop(list, line, 3, 1, "comment", null)).toBeNull();
    expect(atMove(list, line, 2)).toBe(2);
    expect(atMove(list, line, 9)).toBeNull();
  });

  it("knows which variation a move belongs to", () => {
    expect(branch(nodes, 0)).toBeNull();
    expect(branch(nodes, 3)).toEqual({ node: 1, index: 0 });
    const five = nodes.map((n) => (n.id === 5 ? { ...n, parent: 0 } : n));
    expect(branch(five, 5)).toEqual({ node: 5, index: 1 });
  });
});

describe("search", () => {
  const n = (
    id: number,
    parent: number | null,
    children: number[],
    comment: string | null = null,
    name: string | null = null,
  ) => ({ ...node(id, null, "black", 0, children), parent, comment, name });
  const nodes = [
    n(0, null, [1, 2]),
    n(1, 0, [3], "A good Ladder here"),
    n(2, 0, [], "ladder", "Joseki"),
    n(3, 1, [], "the ladder works"),
    n(4, null, [], "a deleted ladder"),
  ] as NodeView[];

  it("finds all words in names and comments, in reading order", () => {
    expect(search(nodes, "LADDER").map((f) => f.id)).toEqual([1, 3, 2]);
    expect(search(nodes, "ladder jos")).toEqual([
      { id: 2, moveNumber: 2, text: "Joseki: ladder" },
    ]);
    expect(search(nodes, "  ")).toEqual([]);
  });

  it("knows whether there are other variations", () => {
    expect(hasOthers(nodes, 3)).toBe(true);
    expect(hasOthers(nodes, 0)).toBe(false);
  });
});
