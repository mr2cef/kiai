import { describe, expect, it } from "vitest";
import {
  MAX_JITTER,
  columnLabels,
  gtpName,
  starPoints,
  stoneAngle,
  stoneJitter,
} from "./geometry";

describe("geometry", () => {
  it("has 5 star points on 9x9 and 13x13, 9 on 19x19", () => {
    expect(starPoints(9)).toHaveLength(5);
    expect(starPoints(13)).toHaveLength(5);
    expect(starPoints(19)).toHaveLength(9);
    expect(starPoints(19)).toContainEqual({ x: 3, y: 3 });
    expect(starPoints(9)).toContainEqual({ x: 2, y: 6 });
  });
  it("skips I in column labels", () => {
    expect(columnLabels(9).join("")).toBe("ABCDEFGHJ");
  });
  it("names points like GTP", () => {
    expect(gtpName({ x: 3, y: 15 }, 19)).toBe("D4");
    expect(gtpName({ x: 0, y: 0 }, 9)).toBe("A9");
  });
  it("gives each white stone a stable grain angle", () => {
    expect(stoneAngle(3, 4)).toBe(stoneAngle(3, 4));
    for (let i = 0; i < 50; i++) {
      const a = stoneAngle(i, 2 * i);
      expect(a).toBeGreaterThanOrEqual(0);
      expect(a).toBeLessThanOrEqual(180);
    }
  });
  it("offsets each stone a little, the same way every time", () => {
    expect(stoneJitter(5, 7)).toEqual(stoneJitter(5, 7));
    for (let i = 0; i < 50; i++) {
      const { dx, dy } = stoneJitter(i, 3 * i + 1);
      expect(Math.abs(dx)).toBeLessThanOrEqual(MAX_JITTER);
      expect(Math.abs(dy)).toBeLessThanOrEqual(MAX_JITTER);
    }
  });
});
