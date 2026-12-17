// Sound sets, roles and the grouping of the sound library for pickers.

import type { SoundSet } from "../types";

/** Role → library file in one sound set (`null`: the set is silent there). */
export type SetSounds = Record<string, string | null>;

/** The sound sets, for the sound menu. Mirrors `coach::SoundSet`. */
export const SOUND_SETS: { id: SoundSet; label: string; hint: string }[] = [
  {
    id: "goban",
    label: "Goban",
    hint: "Close and dry: real stones, crotales, woodblock, tamtam",
  },
  {
    id: "temple",
    label: "Temple",
    hint: "Granite, bronze and tamtam in a long stone hall",
  },
  {
    id: "crystal",
    label: "Crystal",
    hint: "Crotales tuned to chords; mistakes turn dissonant and deeper",
  },
  {
    id: "mist",
    label: "Mist",
    hint: "Bronze and gongs, slowed and deepened, in a wide space",
  },
  {
    id: "silence",
    label: "Silence",
    hint: "Only the stone, a bronze for brilliant, a low gong for blunders",
  },
];

/** The four heartbeats, for the sound menu. */
export const HEARTBEATS: { id: string; label: string; hint: string }[] = [
  { id: "heartbeat_natural", label: "Natural", hint: "A real heartbeat" },
  { id: "heartbeat_low", label: "Low", hint: "Deeper and darker" },
  { id: "heartbeat_body", label: "Body", hint: "Felt more than heard" },
  { id: "heartbeat_far", label: "Far", hint: "Distant, in a large room" },
];

const ROLE_LABELS: Record<string, string> = {
  stone: "Stone",
  excellent: "Excellent",
  brilliant: "Brilliant",
  inaccuracy: "Inaccuracy",
  mistake: "Mistake",
  blunder: "Blunder",
  urgent: "Urgent",
  heartbeat: "Heartbeat",
};

/** "impact_wood_light_002" → "impact_wood_light"; aliases stay as they are. */
export function soundFamily(name: string): string {
  return name.replace(/_\d+$/, "");
}

/** Readable group label: "impact_wood_light" → "Impact wood light". */
export function familyLabel(family: string): string {
  const s = family.replace(/_/g, " ");
  return s.charAt(0).toUpperCase() + s.slice(1);
}

const SET_IDS: string[] = SOUND_SETS.map((s) => s.id);

/** "temple_mistake" → "Temple · Mistake"; `null` for other names. */
function setFileLabel(name: string): string | null {
  const i = name.indexOf("_");
  const set = SOUND_SETS.find((s) => s.id === name.slice(0, i));
  const role = ROLE_LABELS[name.slice(i + 1)];
  return set && role ? `${set.label} · ${role}` : null;
}

/** Label for a sound in a picker. */
export function soundLabel(
  name: string,
  aliases: Record<string, string>,
): string {
  if (name in ROLE_LABELS) return `${ROLE_LABELS[name]} (from the set)`;
  if (name in aliases)
    return `${name} (${ROLE_LABELS[aliases[name]] ?? aliases[name]})`;
  const hb = HEARTBEATS.find((h) => h.id === name);
  if (hb) return `Heartbeat · ${hb.label}`;
  return setFileLabel(name) ?? name;
}

/**
 * Picker groups: the set roles first, then the heartbeats, each set's own
 * sounds, the short names, then the other library sounds by family.
 */
export function soundGroups(
  sounds: string[],
  aliases: Record<string, string>,
  roles: string[] = [],
): { label: string; names: string[] }[] {
  const groups: { label: string; names: string[] }[] = [];
  const add = (label: string, name: string) => {
    const g = groups.find((x) => x.label === label);
    if (g) g.names.push(name);
    else groups.push({ label, names: [name] });
  };
  for (const s of sounds) {
    if (roles.includes(s)) add("Sound set", s);
    else if (HEARTBEATS.some((h) => h.id === s)) add("Heartbeats", s);
    else if (SET_IDS.includes(s.slice(0, s.indexOf("_"))) && setFileLabel(s))
      add(`Set · ${setFileLabel(s)!.split(" · ")[0]}`, s);
    else if (s in aliases) add("Short names", s);
    else add(familyLabel(soundFamily(s)), s);
  }
  return groups;
}

/**
 * Library file a built-in name plays (aliases resolved, roles taken from
 * `set`), or `null` where the set is silent. The same mapping Rust uses
 * for cues (`coach::sound_in_set`).
 */
export function resolveSound(
  name: string,
  aliases: Record<string, string>,
  set: SetSounds | null = null,
): string | null {
  const n = aliases[name] ?? name;
  if (set && n in set) return set[n];
  return n;
}

/** True for a user file path (not "none" and not a built-in name). */
export function isUserFile(name: string, sounds: string[]): boolean {
  return name !== "none" && !sounds.includes(name);
}
