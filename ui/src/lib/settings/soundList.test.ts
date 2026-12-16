import { describe, expect, it } from "vitest";
import {
  familyLabel,
  isUserFile,
  resolveSound,
  soundFamily,
  soundGroups,
  soundLabel,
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
  it("puts Kiai's own sounds first, with readable labels", () => {
    const g = soundGroups(["chime", "rin", "glass_001"], { chime: "rin" }, [
      "rin",
    ]);
    expect(g.map((x) => x.label)).toEqual(["Kiai", "Short names", "Glass"]);
    expect(soundLabel("rin", {})).toBe("Rin bell");
    expect(soundLabel("chime", { chime: "rin" })).toBe("chime (Rin bell)");
    expect(soundLabel("glass_001", {})).toBe("glass_001");
  });
  it("lists the Kosmos set after Kiai's own and plays twins", () => {
    const g = soundGroups(
      ["chime", "rin", "cosmos_chime", "glass_001"],
      { chime: "rin" },
      ["rin"],
      ["cosmos_chime"],
    );
    expect(g.map((x) => x.label)).toEqual([
      "Kiai",
      "Kiai · Kosmos",
      "Short names",
      "Glass",
    ]);
    const twins = { from: ["rin"], to: ["cosmos_chime"] };
    expect(resolveSound("chime", { chime: "rin" }, twins)).toBe("cosmos_chime");
    expect(resolveSound("glass_001", {}, twins)).toBe("glass_001");
    expect(resolveSound("rin", {}, null)).toBe("rin");
  });
});
