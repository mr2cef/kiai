import { describe, expect, it } from "vitest";
import { SHORTCUTS, isHelpKey, isTyping } from "./shortcuts";

const key = (k: string, mods: Partial<KeyboardEvent> = {}, target?: unknown) =>
  ({
    key: k,
    ctrlKey: false,
    metaKey: false,
    altKey: false,
    target,
    ...mods,
  }) as unknown as KeyboardEvent;

describe("shortcuts", () => {
  it("knows the help key, but not with modifiers", () => {
    expect(isHelpKey(key("?"))).toBe(true);
    expect(isHelpKey(key("/"))).toBe(false);
    expect(isHelpKey(key("?", { ctrlKey: true }))).toBe(false);
  });

  it("stays quiet while typing in a field", () => {
    const field = { closest: (s: string) => (s.includes("input") ? {} : null) };
    const board = { closest: () => null };
    expect(isTyping(key("p", {}, field))).toBe(true);
    expect(isTyping(key("p", {}, board))).toBe(false);
    expect(isTyping(key("p"))).toBe(false);
  });

  it("lists every shortcut once per group", () => {
    for (const g of SHORTCUTS) {
      const labels = g.items.map((s) => s.label);
      expect(new Set(labels).size).toBe(labels.length);
    }
    expect(
      SHORTCUTS.flatMap((g) => g.items).some((s) => s.keys[0] === "?"),
    ).toBe(true);
  });
});
