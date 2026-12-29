import { describe, expect, it } from "vitest";
import { initialNet, modelChoice, netRows } from "./nets";
import type { ModelsInfo } from "../types";

const models = (over: Partial<ModelsInfo> = {}): ModelsInfo => ({
  catalog: [
    {
      id: "b10",
      label: "Light",
      hint: "small",
      sizeMb: 11,
      file: "b10.bin.gz",
      recommendedFor: "cpu",
      installed: false,
    },
    {
      id: "b18",
      label: "Standard",
      hint: "default",
      sizeMb: 98,
      file: "b18.bin.gz",
      recommendedFor: "gpu",
      installed: true,
    },
  ],
  others: [],
  removable: [],
  active: "b18.bin.gz",
  envOverride: false,
  human: {
    id: "human",
    file: "human.bin.gz",
    sizeMb: 99,
    installed: false,
    removable: false,
  },
  ...over,
});

describe("net list", () => {
  it("marks the net suggested for the backend", () => {
    const gpu = netRows(models(), "gpu");
    expect(gpu.map((r) => [r.label, r.recommended])).toEqual([
      ["Light", false],
      ["Standard", true],
    ]);
    expect(netRows(models(), "cpu")[0].recommended).toBe(true);
  });

  it("lists the user's own nets after the catalog", () => {
    const m = models({
      others: [
        {
          file: "mine.bin.gz",
          path: "/data/models/mine.bin.gz",
          catalog: null,
          label: "mine",
          origin: "user",
          bytes: 40_000_000,
        },
      ],
      removable: ["mine.bin.gz"],
    });
    const rows = netRows(m, "gpu");
    expect(rows[2]).toMatchObject({
      file: "mine.bin.gz",
      installed: true,
      removable: true,
      catalogId: null,
      hint: "Your own net · 40 MB",
    });
  });

  it("shows a net once when it is in the catalog and set from outside", () => {
    const m = models({
      others: [
        {
          file: "b10.bin.gz",
          path: "/nets/b10.bin.gz",
          catalog: "b10",
          label: "Light",
          origin: "external",
          bytes: 1,
        },
      ],
    });
    const rows = netRows(m, "cpu");
    expect(rows.map((r) => r.file)).toEqual(["b10.bin.gz", "b18.bin.gz"]);
    expect(rows[0].installed).toBe(true);
  });

  it("starts on the running net, or the suggested download", () => {
    expect(initialNet(models(), "cpu")).toBe("b18.bin.gz");
    const none = models({ active: null });
    expect(initialNet(none, "cpu")).toBe("b10.bin.gz");
    expect(initialNet(none, "gpu")).toBe("b18.bin.gz");
  });

  it("starts on the suggested net on first start, if it is installed", () => {
    const m = models();
    expect(initialNet(m, "cpu", true)).toBe("b18.bin.gz");
    m.catalog[0].installed = true;
    expect(initialNet(m, "cpu", true)).toBe("b10.bin.gz");
    expect(initialNet(m, "gpu", true)).toBe("b18.bin.gz");
    expect(initialNet(m, "cpu")).toBe("b18.bin.gz");
    m.envOverride = true;
    expect(initialNet(m, "cpu", true)).toBe("b18.bin.gz");
  });

  it("saves a path for nets outside Kiai's folders", () => {
    const m = models({
      others: [
        {
          file: "x.bin.gz",
          path: "/nets/x.bin.gz",
          catalog: null,
          label: "x",
          origin: "external",
          bytes: 1,
        },
      ],
    });
    expect(modelChoice(m, "x.bin.gz")).toBe("/nets/x.bin.gz");
    expect(modelChoice(m, "b10.bin.gz")).toBe("b10.bin.gz");
    expect(modelChoice(m, null)).toBe(null);
  });
});
