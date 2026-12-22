import { describe, expect, it } from "vitest";
import { shortTime, responseIndex, responseLabel } from "./response";

const STEPS = [0, 2, 5, 10, 20, 30, 60, 120, 180];

describe("response time", () => {
  it("is shown in words", () => {
    expect(responseLabel(0)).toBe("Instant");
    expect(responseLabel(30)).toBe("up to 30 s");
    expect(responseLabel(60)).toBe("up to 1 min");
    expect(shortTime(90)).toBe("1.5 min");
  });
  it("finds the slider position", () => {
    expect(responseIndex(STEPS, 0)).toBe(0);
    expect(responseIndex(STEPS, 30)).toBe(5);
    expect(responseIndex(STEPS, 180)).toBe(8);
  });
  it("uses the closest step when the steps changed", () => {
    expect(responseIndex(STEPS, 28)).toBe(5);
    expect(responseIndex([0, 15], 180)).toBe(1);
  });
});
