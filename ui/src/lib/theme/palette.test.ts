import { describe, expect, it } from "vitest";
import { contrast, palette, random, toHex } from "./palette";

const SEEDS = Array.from({ length: 400 }, (_, i) => i * 7919 + 1);

describe("palette", () => {
  it("is deterministic per seed", () => {
    expect(palette(42, "dark")).toEqual(palette(42, "dark"));
    expect(palette(42, "dark").tokens.accent).not.toEqual(
      palette(43, "dark").tokens.accent,
    );
  });

  it("random() stays in [0, 1)", () => {
    const r = random(9);
    for (let i = 0; i < 1000; i++) {
      const x = r();
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThan(1);
    }
  });

  it("toHex gives white and black at the ends", () => {
    expect(toHex({ l: 1, c: 0, h: 0 })).toBe("#ffffff");
    expect(toHex({ l: 0, c: 0, h: 0 })).toBe("#000000");
  });

  for (const mode of ["dark", "light"] as const) {
    it(`every ${mode} theme is readable`, () => {
      for (const seed of SEEDS) {
        const { tokens: t, grades } = palette(seed, mode);
        for (const k of ["text", "text-2", "text-3", "accent"]) {
          expect(contrast(t[k], t.bg), `${seed} ${k}`).toBeGreaterThanOrEqual(
            4.5,
          );
          expect(
            contrast(t[k], t.surface),
            `${seed} ${k}`,
          ).toBeGreaterThanOrEqual(4);
        }
        expect(
          contrast(t["on-accent"], t["accent-fill"]),
          `${seed}`,
        ).toBeGreaterThanOrEqual(4.5);
        for (const [g, c] of Object.entries(grades)) {
          expect(contrast(c, t.bg), `${seed} ${g}`).toBeGreaterThanOrEqual(3);
        }
        expect(new Set(Object.values(grades)).size).toBe(6);
      }
    });
  }
});
