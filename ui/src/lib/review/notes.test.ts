import { describe, expect, it } from "vitest";
import type { NodeView } from "../types";
import { inWords, signOf } from "./notes";

const node = (n: Partial<NodeView>) =>
  ({
    moveNote: null,
    positionNote: null,
    hotspot: false,
    ...n,
  }) as NodeView;

describe("notes on a move", () => {
  it("has a sign only for a judged move", () => {
    expect(signOf(node({ moveNote: "doubtful" }))?.sign).toBe("?!");
    expect(signOf(node({ hotspot: true }))).toBeNull();
  });

  it("says in words what was chosen", () => {
    expect(inWords(node({}))).toBe("");
    expect(
      inWords(node({ moveNote: "bad", hotspot: true, positionNote: "white" })),
    ).toBe("Bad move · Key position · Good for White");
  });
});
