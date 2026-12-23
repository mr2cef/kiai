// The signs people give to moves, and what they mean.

import type { Grade, MoveNote, NodeView, PositionNote } from "../types";

/** From best to worst. `like`: the grade whose colour the sign has. */
export const MOVE_NOTES: {
  note: MoveNote;
  sign: string;
  words: string;
  like: Grade;
}[] = [
  { note: "veryGood", sign: "!!", words: "Very good move", like: "brilliant" },
  { note: "good", sign: "!", words: "Good move", like: "excellent" },
  {
    note: "interesting",
    sign: "!?",
    words: "Interesting move",
    like: "good",
  },
  {
    note: "doubtful",
    sign: "?!",
    words: "Doubtful move",
    like: "inaccuracy",
  },
  { note: "bad", sign: "?", words: "Bad move", like: "mistake" },
  { note: "veryBad", sign: "??", words: "Very bad move", like: "blunder" },
];

export const KEY_POSITION = "Key position, to find it again";

export const POSITION_NOTES: { note: PositionNote; words: string }[] = [
  { note: "even", words: "Even" },
  { note: "black", words: "Good for Black" },
  { note: "white", words: "Good for White" },
  { note: "unclear", words: "Unclear" },
];

/** The sign of a judged move. */
export function signOf(n: NodeView) {
  return MOVE_NOTES.find((m) => m.note === n.moveNote) ?? null;
}

/** Everything chosen for a position: "Bad move · Key position". */
export function inWords(n: NodeView): string {
  return [
    signOf(n)?.words,
    n.hotspot && "Key position",
    POSITION_NOTES.find((p) => p.note === n.positionNote)?.words,
  ]
    .filter(Boolean)
    .join(" · ");
}
