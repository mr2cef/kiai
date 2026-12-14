import { describe, expect, it } from "vitest";
import { formatMb, percent } from "./progress";

describe("download progress", () => {
  it("formats megabytes", () => {
    expect(formatMb(97_600_000)).toBe("97.6 MB");
    expect(formatMb(0)).toBe("0.0 MB");
  });

  it("computes whole, clamped percent", () => {
    expect(percent(50, 200)).toBe(25);
    expect(percent(199, 200)).toBe(99);
    expect(percent(300, 200)).toBe(100);
    expect(percent(5, 0)).toBe(0);
  });
});
