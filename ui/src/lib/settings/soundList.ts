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
};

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
 * Picker groups: Kiai's own sounds first, then the short names, then the
 * other library sounds by family, in the order given.
 */
export function soundGroups(
  sounds: string[],
  aliases: Record<string, string>,
  featured: string[] = [],
): { label: string; names: string[] }[] {
  const short = sounds.filter((s) => s in aliases);
  const own = sounds.filter((s) => featured.includes(s));
  const groups: { label: string; names: string[] }[] = [];
  if (own.length) groups.push({ label: "Kiai", names: own });
  if (short.length) groups.push({ label: "Short names", names: short });
  for (const s of sounds) {
    if (s in aliases || featured.includes(s)) continue;
    const label = familyLabel(soundFamily(s));
    const g = groups.find((x) => x.label === label);
    if (g) g.names.push(s);
    else groups.push({ label, names: [s] });
  }
  return groups;
}

/** Library file a built-in name plays (aliases resolved). */
export function resolveSound(
  name: string,
  aliases: Record<string, string>,
): string {
  return aliases[name] ?? name;
}

/** True for a user file path (not "none" and not a built-in name). */
export function isUserFile(name: string, sounds: string[]): boolean {
  return name !== "none" && !sounds.includes(name);
}
