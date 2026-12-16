// Grouping and naming of the built-in sound library for pickers.

/** "impact_wood_light_002" → "impact_wood_light"; aliases stay as they are. */
export function soundFamily(name: string): string {
  return name.replace(/_\d+$/, "");
}

/** Readable group label: "impact_wood_light" → "Impact wood light". */
export function familyLabel(family: string): string {
  const s = family.replace(/_/g, " ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}

/** Readable names for Kiai's own sounds. */
const KIAI_LABELS: Record<string, string> = {
  stone_kaya: "Stone on kaya",
  kaya_tick: "Kaya tick",
  rin: "Rin bell",
  bowl_bright: "Singing bowl, bright",
  koto: "Koto string",
  mokugyo: "Mokugyo (wood)",
  taiko: "Taiko drum",
  temple_bell: "Temple bell",
  bowl_low: "Singing bowl, low",
  heartbeat_soft: "Heartbeat, soft",
  cosmos_stone: "Kosmos · drop",
  cosmos_tick: "Kosmos · spark",
  cosmos_chime: "Kosmos · glass bell",
  cosmos_bloom: "Kosmos · bloom",
  cosmos_harp: "Kosmos · echo harp",
  cosmos_drift: "Kosmos · drift",
  cosmos_pulse: "Kosmos · pulse",
  cosmos_void: "Kosmos · void",
  cosmos_swell: "Kosmos · swell",
  cosmos_heartbeat: "Kosmos · distant heartbeat",
};

/** The two sound sets, for pickers. */
export const SOUND_SETS = [
  { id: "kaya", label: "Kaya", hint: "Wood, stone and bells" },
  { id: "cosmos", label: "Kosmos", hint: "Glass, space and deep pulses" },
] as const;

/** Label for a sound in a picker. */
export function soundLabel(
  name: string,
  aliases: Record<string, string>,
): string {
  if (name in aliases) {
    const target = aliases[name];
    return `${name} (${KIAI_LABELS[target] ?? target})`;
  }
  return KIAI_LABELS[name] ?? name;
}

/**
 * Picker groups: Kiai's own sounds first, then the Kosmos set, then the
 * short names, then the other library sounds by family, in the order given.
 */
export function soundGroups(
  sounds: string[],
  aliases: Record<string, string>,
  featured: string[] = [],
  cosmos: string[] = [],
): { label: string; names: string[] }[] {
  const short = sounds.filter((s) => s in aliases);
  const own = sounds.filter((s) => featured.includes(s));
  const space = sounds.filter((s) => cosmos.includes(s));
  const groups: { label: string; names: string[] }[] = [];
  if (own.length) groups.push({ label: "Kiai", names: own });
  if (space.length) groups.push({ label: "Kiai · Kosmos", names: space });
  if (short.length) groups.push({ label: "Short names", names: short });
  for (const s of sounds) {
    if (s in aliases || featured.includes(s) || cosmos.includes(s)) continue;
    const label = familyLabel(soundFamily(s));
    const g = groups.find((x) => x.label === label);
    if (g) g.names.push(s);
    else groups.push({ label, names: [s] });
  }
  return groups;
}

/**
 * Library file a built-in name plays (aliases resolved). With `twins`
 * (the Kosmos set is active), a Kiai sound plays as its twin, the same
 * mapping Rust uses for cues (`coach::sound_in_set`).
 */
export function resolveSound(
  name: string,
  aliases: Record<string, string>,
  twins: { from: string[]; to: string[] } | null = null,
): string {
  const file = aliases[name] ?? name;
  const i = twins ? twins.from.indexOf(file) : -1;
  return i >= 0 && twins ? (twins.to[i] ?? file) : file;
}

/** True for a user file path (not "none" and not a built-in name). */
export function isUserFile(name: string, sounds: string[]): boolean {
  return name !== "none" && !sounds.includes(name);
}
