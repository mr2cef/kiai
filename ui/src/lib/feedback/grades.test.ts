import { describe, expect, it } from "vitest";
import { formatLead, formatLoss, formatPercent } from "./grades";

describe("grades", () => {
  it("formats point loss", () => {
    expect(formatLoss(0)).toBe("0");
    expect(formatLoss(0.04)).toBe("0");
    expect(formatLoss(4.21)).toBe("−4.2");
  });
  it("formats the lead in points", () => {
    expect(formatLead(3.46)).toBe("+3.5 points");
    expect(formatLead(-1)).toBe("−1.0 points");
    expect(formatLead(0.01)).toBe("even");
  });
  it("formats percent", () => {
    expect(formatPercent(0.523)).toBe("52%");
  });
});
