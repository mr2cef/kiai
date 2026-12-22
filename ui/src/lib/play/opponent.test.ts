import { describe, expect, it } from "vitest";
import {
  atLevel,
  defaultOpponent,
  inWords,
  kindOf,
  levelIndex,
  levelLabel,
  needsHumanNet,
  withKind,
} from "./opponent";
import type { AiStrength } from "../types";

const LEVELS = ["20k", "10k", "1d"];
const human: AiStrength = { type: "human", rank: "10k", classic: true };

describe("opponent choices", () => {
  it("knows which kinds need the human net", () => {
    expect(needsHumanNet(human)).toBe(true);
    expect(needsHumanNet({ type: "pro", year: 1985 })).toBe(true);
    expect(needsHumanNet({ type: "rank", rank: "5k" })).toBe(false);
    expect(kindOf({ type: "full" })).toBe("katago");
  });
  it("keeps the rank when switching between human-like and KataGo", () => {
    expect(withKind(human, "katago")).toEqual({ type: "rank", rank: "10k" });
    expect(withKind({ type: "rank", rank: "1d" }, "human")).toEqual({
      type: "human",
      rank: "1d",
      classic: false,
    });
    expect(withKind(human, "human")).toBe(human);
    expect(withKind({ type: "pro", year: 1850 }, "katago")).toEqual({
      type: "full",
    });
  });
  it("maps the slider; only KataGo has full strength", () => {
    expect(levelIndex(LEVELS, human)).toBe(1);
    expect(levelIndex(LEVELS, { type: "full" })).toBe(3);
    expect(atLevel(LEVELS, human, 2)).toEqual({ ...human, rank: "1d" });
    expect(atLevel(LEVELS, { type: "full" }, 0)).toEqual({
      type: "rank",
      rank: "20k",
    });
    expect(atLevel(LEVELS, { type: "rank", rank: "20k" }, 3)).toEqual({
      type: "full",
    });
    expect(levelLabel({ type: "rank", rank: "5k" })).toBe("About 5k");
  });
  it("names an opponent in one line", () => {
    expect(inWords(human)).toBe("Human-like 10k, classic");
    expect(inWords({ type: "pro", year: 1985 })).toBe("Past pros, 1980s");
    expect(inWords({ type: "full" })).toBe("KataGo, full strength");
  });
  it("starts human-like once the net is there", () => {
    expect(defaultOpponent(true).type).toBe("human");
    expect(defaultOpponent(false).type).toBe("full");
  });
});
