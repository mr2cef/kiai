import { describe, expect, it } from "vitest";
import {
  builtinUrl,
  fileSpacing,
  glideBpm,
  humanize,
  isBuiltin,
  semitoneRatio,
} from "./sounds";

describe("sounds", () => {
  it("converts semitones to ratios", () => {
    expect(semitoneRatio(0)).toBe(1);
    expect(semitoneRatio(12)).toBeCloseTo(2);
    expect(semitoneRatio(-12)).toBeCloseTo(0.5);
    expect(semitoneRatio(7)).toBeCloseTo(1.4983, 3);
  });
  it("tells library sounds from user files", () => {
    expect(isBuiltin("impact_wood_light_002")).toBe(true);
    expect(isBuiltin("sounds/x.ogg")).toBe(false);
    expect(isBuiltin("C:\\x\\y.wav")).toBe(false);
    expect(builtinUrl("tick_001")).toBe("/sounds/tick_001.ogg");
  });
  it("clamps custom sound spacing", () => {
    expect(fileSpacing(0.05)).toBe(0.15);
    expect(fileSpacing(0.4)).toBe(0.4);
    expect(fileSpacing(3)).toBe(0.8);
  });
});

describe("glideBpm", () => {
  it("moves toward the target in steps and lands on it", () => {
    let bpm = 60;
    const seen: number[] = [];
    for (let i = 0; i < 30 && bpm !== 120; i++) {
      bpm = glideBpm(bpm, 120);
      seen.push(bpm);
    }
    expect(bpm).toBe(120);
    expect(seen[0]).toBeGreaterThan(60);
    expect(seen[0]).toBeLessThan(90); // no jump
    for (let i = 1; i < seen.length; i++)
      expect(seen[i]).toBeGreaterThan(seen[i - 1]);
  });

  it("also glides down", () => {
    expect(glideBpm(120, 45)).toBeLessThan(120);
    expect(glideBpm(45.2, 45)).toBe(45);
  });
  it("humanizes within small bounds, and not at all for 0", () => {
    expect(humanize(0, () => 0.9)).toEqual({ rate: 1, gain: 1 });
    const lo = humanize(1, () => 0);
    const hi = humanize(1, () => 1);
    expect(lo.rate).toBeCloseTo(0.97);
    expect(hi.rate).toBeCloseTo(1.03);
    expect(lo.gain).toBeCloseTo(0.88);
    expect(hi.gain).toBeCloseTo(1.12);
  });
});
