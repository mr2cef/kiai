import { describe, expect, it } from "vitest";
import { shortTime, thinkingIndex, thinkingLabel } from "./thinking";

const STEPS = [0, 2, 5, 10, 20, 30, 60, 120, 180];

describe("thinking time", () => {
  it("is shown in words", () => {
    expect(thinkingLabel(0)).toBe("Instant");
    expect(thinkingLabel(30)).toBe("up to 30 s");
    expect(thinkingLabel(60)).toBe("up to 1 min");
    expect(shortTime(90)).toBe("1.5 min");
  });
  it("finds the slider position", () => {
    expect(thinkingIndex(STEPS, 0)).toBe(0);
    expect(thinkingIndex(STEPS, 30)).toBe(5);
    expect(thinkingIndex(STEPS, 180)).toBe(8);
  });
  it("uses the closest step when the steps changed", () => {
    expect(thinkingIndex(STEPS, 28)).toBe(5);
    expect(thinkingIndex([0, 15], 180)).toBe(1);
  });
});
