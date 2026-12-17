import { describe, expect, it } from "vitest";
import {
  familyLabel,
  isUserFile,
  resolveSound,
  soundFamily,
  soundGroups,
  soundLabel,
} from "./soundList";

const aliases = { chime: "excellent", thud: "mistake" };
const sounds = [
  "stone",
  "excellent",
  "mistake",
  "heartbeat",
  "chime",
  "thud",
  "goban_stone",
  "temple_mistake",
  "heartbeat_low",
  "confirmation_001",
  "confirmation_002",
  "heartbeat_deep",
];
const goban = {
  stone: "goban_stone",
  excellent: "goban_excellent",
  mistake: "goban_mistake",
  heartbeat: "heartbeat_natural",
};
const silence = { ...goban, excellent: null, mistake: null };

describe("sound list", () => {
  it("groups roles, heartbeats, sets, short names, then families", () => {
    const roles = ["stone", "excellent", "mistake", "heartbeat"];
    const g = soundGroups(sounds, aliases, roles);
    expect(g.map((x) => x.label)).toEqual([
      "Sound set",
      "Short names",
      "Set · Goban",
      "Set · Temple",
      "Heartbeats",
      "Confirmation",
      "Heartbeat deep",
    ]);
    expect(g[0].names).toEqual(roles);
  });
  it("names families", () => {
    expect(soundFamily("impact_wood_light_002")).toBe("impact_wood_light");
    expect(soundFamily("heartbeat_deep")).toBe("heartbeat_deep");
    expect(familyLabel("error")).toBe("Error");
  });
  it("labels roles, aliases, set files and heartbeats", () => {
    expect(soundLabel("mistake", aliases)).toBe("Mistake (from the set)");
    expect(soundLabel("chime", aliases)).toBe("chime (Excellent)");
    expect(soundLabel("temple_mistake", aliases)).toBe("Temple · Mistake");
    expect(soundLabel("heartbeat_low", aliases)).toBe("Heartbeat · Low");
    expect(soundLabel("glass_001", aliases)).toBe("glass_001");
  });
  it("plays roles in the active set", () => {
    expect(resolveSound("chime", aliases, goban)).toBe("goban_excellent");
    expect(resolveSound("chime", aliases, silence)).toBe(null);
    expect(resolveSound("temple_mistake", aliases, goban)).toBe(
      "temple_mistake",
    );
    expect(resolveSound("glass_001", aliases)).toBe("glass_001");
  });
  it("tells files apart", () => {
    expect(isUserFile("none", sounds)).toBe(false);
    expect(isUserFile("chime", sounds)).toBe(false);
    expect(isUserFile("/home/a/b.ogg", sounds)).toBe(true);
  });
});
