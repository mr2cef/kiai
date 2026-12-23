import { describe, expect, it } from "vitest";
import type { NodeView, SharedView } from "../types";
import { doing, lastAction, writer } from "./together";

const person = (id: number, name: string, writing: number | null = null) => ({
  id,
  name,
  away: false,
  writing,
});
const shared: SharedView = {
  host: true,
  me: 0,
  people: [person(0, "Ann"), person(1, "Ben", 5)],
  connected: true,
  alone: false,
  showAnalysis: true,
  did: { id: 1, name: "Ben", what: "played" },
  code: null,
};
const node = { moveNumber: 12, gtp: "Q3" } as NodeView;

describe("shared review", () => {
  it("says who did what", () => {
    expect(lastAction(shared, node)).toBe("Ben played Q3.");
    const did = { id: 0, name: "Ann", what: "moved" as const };
    expect(lastAction({ ...shared, did }, node)).toBe("You went to move 12.");
    expect(lastAction({ ...shared, alone: true }, node)).toContain("Only you");
    expect(lastAction({ ...shared, connected: false }, node)).toContain(
      "keep this copy",
    );
  });

  it("locks a comment for everybody but its writer", () => {
    expect(writer(shared, 5)).toBe("Ben");
    expect(writer(shared, 4)).toBeNull();
    expect(writer({ ...shared, me: 1 }, 5)).toBeNull();
    expect(writer({ ...shared, alone: true }, 5)).toBeNull();
    expect(writer(null, 5)).toBeNull();
  });

  it("describes people", () => {
    expect(doing(shared, 0)).toBe("host");
    expect(doing(shared, 1)).toBe("writing a comment");
  });
});
