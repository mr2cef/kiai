// Words for a shared review.

import type { NodeView, SharedView, What } from "../types";

const WHAT: Record<What, string> = {
  joined: "joined",
  left: "left",
  moved: "went to",
  played: "played",
  stone: "placed a stone",
  drew: "drew on the board",
  wrote: "wrote something",
  judged: "judged this position",
  added: "added a variation",
  deleted: "deleted something",
  changed: "changed the record",
  undid: "undid a change",
  redid: "redid a change",
};

/** The line under the names: who did what last. `at`: the position shown. */
export function lastAction(s: SharedView, at: NodeView): string {
  if (!s.connected) return "The shared review has ended. You keep this copy.";
  if (s.alone) return "Only you see this. The others go on without you.";
  if (!s.did)
    return s.people.length > 1
      ? "Everybody sees the same position."
      : "Waiting for your friends…";
  const who = s.did.id === s.me ? "You" : s.did.name;
  const { what } = s.did;
  const where =
    what === "moved"
      ? ` move ${at.moveNumber}`
      : what === "played" && at.gtp
        ? ` ${at.gtp}`
        : "";
  return `${who} ${WHAT[what]}${where}.`;
}

/** Who else is writing the comment of a node. */
export function writer(s: SharedView | null, node: number): string | null {
  if (!s || !s.connected || s.alone) return null;
  return (
    s.people.find((p) => p.id !== s.me && p.writing === node)?.name ?? null
  );
}

/** What somebody is doing, for the list of people. */
export function doing(s: SharedView, id: number): string {
  const p = s.people.find((q) => q.id === id);
  if (p?.away) return "trying something alone";
  if (p && p.writing !== null) return "writing a comment";
  return id === 0 ? "host" : "";
}
