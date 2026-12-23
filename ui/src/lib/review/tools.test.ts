import { describe, expect, it } from "vitest";
import { clicked, hint } from "./tools";

const p = (x: number, y: number) => ({ x, y });
const review = {
  cursor: 7,
  stones: [
    ["black" as const, null],
    [null, null],
  ],
  markup: {
    marks: [],
    labels: [{ point: p(1, 1), text: "A" }],
    links: [],
    blackTerritory: [],
    whiteTerritory: [],
  },
};

describe("review tools", () => {
  it("places, replaces and removes stones", () => {
    const at = (tool: "black" | "white", x: number) =>
      clicked(tool, review, p(x, 0), "", null);
    expect(at("black", 0)).toMatchObject({ type: "stone", color: null });
    expect(at("white", 0)).toMatchObject({ color: "white", node: 7 });
    expect(at("black", 1)).toMatchObject({ color: "black" });
  });

  it("writes text, and removes a label that is there", () => {
    expect(clicked("text", review, p(0, 1), " ", null)).toBeNull();
    expect(clicked("text", review, p(0, 1), "ko", null)).toMatchObject({
      text: "ko",
    });
    expect(clicked("text", review, p(1, 1), "ko", null)).toMatchObject({
      text: "",
    });
  });

  it("needs two points for a line", () => {
    expect(clicked("arrow", review, p(0, 0), "", null)).toBeNull();
    expect(clicked("arrow", review, p(0, 0), "", p(0, 0))).toBeNull();
    expect(clicked("line", review, p(1, 0), "", p(0, 0))).toMatchObject({
      type: "link",
      arrow: false,
    });
    expect(hint("line", null)).not.toBe(hint("line", p(0, 0)));
  });

  it("draws signs, also on stones", () => {
    expect(clicked("triangle", review, p(0, 0), "", null)).toMatchObject({
      type: "mark",
      mark: "triangle",
    });
  });
});
