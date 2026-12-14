import { describe, expect, it } from "vitest";
import {
  familyLabel,
  isUserFile,
  resolveSound,
  soundFamily,
  soundGroups,
} from "./soundList";

const aliases = { chime: "confirmation_001", stone: "impact_wood_light_002" };
const sounds = [
  "chime",
  "stone",
  "confirmation_001",
  "confirmation_002",
  "impact_wood_light_002",
  "heartbeat_deep",
];

describe("sound list", () => {
  it("groups short names first, then families", () => {
    const g = soundGroups(sounds, aliases);
    expect(g.map((x) => x.label)).toEqual([
      "Short names",
      "Confirmation",
      "Impact wood light",
      "Heartbeat deep",
    ]);
    expect(g[1].names).toEqual(["confirmation_001", "confirmation_002"]);
  });
  it("names families", () => {
    expect(soundFamily("impact_wood_light_002")).toBe("impact_wood_light");
    expect(soundFamily("heartbeat_deep")).toBe("heartbeat_deep");
    expect(familyLabel("error")).toBe("Error");
  });
  it("resolves aliases and tells files apart", () => {
    expect(resolveSound("chime", aliases)).toBe("confirmation_001");
    expect(resolveSound("glass_001", aliases)).toBe("glass_001");
    expect(isUserFile("none", sounds)).toBe(false);
    expect(isUserFile("chime", sounds)).toBe(false);
    expect(isUserFile("/home/a/b.ogg", sounds)).toBe(true);
  });
});
