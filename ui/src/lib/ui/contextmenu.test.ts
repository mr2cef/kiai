import { describe, expect, it } from "vitest";
import { wantsContextMenu } from "./contextmenu";

/** A stand-in for an element: `matches` lists the selectors it is inside. */
function fake(matches: string[], type?: string) {
  const input = { getAttribute: () => type ?? null };
  return {
    closest: (sel: string) => {
      if (sel === "input") return matches.includes("input") ? input : null;
      return sel
        .split(",")
        .some((s) => matches.includes(s.trim().split(":")[0]))
        ? {}
        : null;
    },
  } as unknown as EventTarget;
}

describe("wantsContextMenu", () => {
  it("allows text fields", () => {
    expect(wantsContextMenu(fake(["input"], "text"))).toBe(true);
    expect(wantsContextMenu(fake(["input"]))).toBe(true);
    expect(wantsContextMenu(fake(["textarea"]))).toBe(true);
    expect(wantsContextMenu(fake(["[contenteditable]"]))).toBe(true);
  });
  it("blocks everything else", () => {
    expect(wantsContextMenu(fake([]))).toBe(false);
    expect(wantsContextMenu(fake(["input"], "checkbox"))).toBe(false);
    expect(wantsContextMenu(fake(["input"], "range"))).toBe(false);
    expect(wantsContextMenu(null)).toBe(false);
    expect(wantsContextMenu({} as EventTarget)).toBe(false);
  });
});
