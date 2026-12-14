import { describe, expect, it } from "vitest";
import { beatTimes, isBuiltin, semitoneRatio } from "./sounds";

describe("sounds", () => {
  it("converts semitones to ratios", () => {
    expect(semitoneRatio(0)).toBe(1);
    expect(semitoneRatio(12)).toBeCloseTo(2);
    expect(semitoneRatio(-12)).toBeCloseTo(0.5);
    expect(semitoneRatio(7)).toBeCloseTo(1.4983, 3);
  });
  it("spaces repeated beats", () => {
    expect(beatTimes("buzz", 3)).toEqual([0, 0.28, 0.56]);
    expect(beatTimes("click", 0)).toEqual([]);
  });
  it("knows built-in sounds", () => {
    expect(isBuiltin("chime")).toBe(true);
    expect(isBuiltin("sounds/x.ogg")).toBe(false);
  });
});
