import { describe, expect, it } from "vitest";
import { formatLoss, formatPercent } from "./grades";

describe("grades", () => {
  it("formats point loss", () => {
    expect(formatLoss(0)).toBe("0");
    expect(formatLoss(0.04)).toBe("0");
    expect(formatLoss(4.21)).toBe("−4.2");
  });
  it("formats percent", () => {
    expect(formatPercent(0.523)).toBe("52%");
  });
});
