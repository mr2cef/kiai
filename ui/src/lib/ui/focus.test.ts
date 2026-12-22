import { describe, expect, it } from "vitest";
import { nextFocus } from "./focus";

describe("focus in a dialog", () => {
  it("wraps at both ends and leaves the middle to the browser", () => {
    expect(nextFocus(3, 2, false)).toBe(0);
    expect(nextFocus(3, 0, true)).toBe(2);
    expect(nextFocus(3, 1, false)).toBeNull();
    expect(nextFocus(3, 1, true)).toBeNull();
  });
  it("starts at the first or last control", () => {
    expect(nextFocus(3, -1, false)).toBe(0);
    expect(nextFocus(3, -1, true)).toBe(2);
    expect(nextFocus(0, -1, false)).toBe(-1);
  });
});
