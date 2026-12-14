import { describe, expect, it } from "vitest";
import { formatBoardSizes } from "./format";

describe("formatBoardSizes", () => {
  it("formats sizes", () => {
    expect(formatBoardSizes([9, 19])).toBe("9×9, 19×19");
  });
  it("handles empty list", () => {
    expect(formatBoardSizes([])).toBe("");
  });
});
