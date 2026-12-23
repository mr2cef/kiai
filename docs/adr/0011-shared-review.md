# ADR 0011: Shared review, ordered by the host

## Status

Accepted, 2026-12-23. ADR 0012 uses the same `Room` for games.

## Context

Friends want to review a game together: everybody controls at the same time and always sees the same position. Whoever wants to try something alone can step aside. There is no chat, and no server we run.

Options looked at:

- **One person has control at a time** (OGS, KGS). Simple, but not what is wanted.
- **CRDT** (e.g. Automerge, Loro). Works without a host and offline, but brings a second model of the SGF tree and a large dependency.
- **One app puts all actions in order.** Little code; needs the host to stay.

## Decision

The host orders. `crates/net` gets a `Room` (ALPN `kiai/review/1`, codes start with `kiaireview`): everybody is connected to the host, with up to 7 guests. Unlike a code for a game, this one works for several friends, and again after a lost connection. The host can end the review at any time, and then the code is worthless.

- **Guests send actions** (go to a node, play, change, undo). The host applies them in the order they arrive and sends everybody the resulting `Edit` and the position to show. A guest changes its copy only when the host says so, so nothing has to be merged or rolled back. The price is one round trip before one's own move appears.
- **`Edit`s are deterministic**: the same edits in the same order give the same tree, including node ids. Nodes are detached, never freed. A new guest gets the tree as nodes, not as SGF text, because the ids would differ.
- **Every action names its node.** Someone else may have moved on in the meantime.
- **Undo is personal.** It takes back one's own last change, if nobody built on it.
- **A comment is locked** while somebody writes it. Everything else is small enough for "the last one wins".
- **KataGo runs at the host only**, and guests get a compact analysis (five best moves). Grades use the host's thresholds, so everybody sees the same. The host can hide the analysis for everybody.
- **Trying something alone** is a private copy, analysed by one's own KataGo. On the way back it is dropped, or its line is pasted into the shared review.
- **When the host leaves, the review ends.** Everybody keeps a complete copy and can save it.

## Consequences

- No new dependency.
- Whoever has the code can join and change the record. The host can undo only its own changes, and there is no way to remove a single guest yet.
- The host's connection carries everything. A record with its analyses is sent once per guest (at most 32 MB); after that, messages are small.
- Not tested yet between two real networks.
