import { describe, expect, it } from "vitest";
import { isUserFile, resolveSound, soundGroups, soundLabel } from "./soundList";

const sounds = [
  "stone",
  "excellent",
  "mistake",
  "heartbeat",
  "goban_stone",
  "temple_mistake",
  "heartbeat_low",
  "goban_capture",
];
const goban = {
  stone: "goban_stone",
  excellent: "goban_excellent",
  mistake: "goban_mistake",
  heartbeat: "heartbeat_natural",
};
const silence = { ...goban, excellent: null, mistake: null };

describe("sound list", () => {
  it("groups roles, sets and heartbeats", () => {
    const roles = ["stone", "excellent", "mistake", "heartbeat"];
    const g = soundGroups(sounds, roles);
    expect(g.map((x) => x.label)).toEqual([
      "Sound set",
      "Set · Goban",
      "Set · Temple",
      "Heartbeats",
      "Other",
    ]);
    expect(g[0].names).toEqual(roles);
  });
  it("labels roles, set files and heartbeats", () => {
    expect(soundLabel("mistake")).toBe("Mistake (from the set)");
    expect(soundLabel("temple_mistake")).toBe("Temple · Mistake");
    expect(soundLabel("heartbeat_low")).toBe("Heartbeat · Low");
  });
  it("plays roles in the active set", () => {
    expect(resolveSound("excellent", goban)).toBe("goban_excellent");
    expect(resolveSound("excellent", silence)).toBe(null);
    expect(resolveSound("temple_mistake", goban)).toBe("temple_mistake");
  });
  it("tells files apart", () => {
    expect(isUserFile("none", sounds)).toBe(false);
    expect(isUserFile("excellent", sounds)).toBe(false);
    expect(isUserFile("/home/a/b.ogg", sounds)).toBe(true);
  });
});
