# ADR 0007: Online games over iroh, with an invitation code

## Status

Accepted, 2026-12-18. The protocol and where KataGo runs changed with ADR 0012.

## Context

The user wants to play a friend over the internet, with live feedback, and without a server we run. Public Go servers are out: Fox has no public API, and OGS, Fox and KGS forbid AI help in games against people, so live feedback would be cheating there. A lobby for strangers, clocks, block lists and LAN discovery are not wanted for now; an invitation code is enough.

Options looked at (WP 5.1):

- **iroh** (Rust): QUIC connections dialed by public key, with hole punching; n0's public relays carry the traffic when no direct path works. A "ticket" (address + key) works as an invitation code.
- **Nostr + iroh**: Nostr relays to find each other. Only needed for a lobby.
- **iroh-gossip over the BitTorrent Mainline DHT** (`distributed-topic-tracker`): a lobby without any company's servers. Only needed for a lobby.
- **WebRTC in the webview** (Trystero style): signalling over trackers or Nostr. JavaScript, game logic would leave Rust, and WebRTC support in WebKitGTK is uncertain.

## Decision

Use **iroh 1.x** in a new crate `crates/net`.

- The host binds an endpoint (`presets::N0`: n0 relays and address lookup), waits up to 8 s for its home relay, and shows a code: `kiai` + base32 of a 16-byte one-time token and the iroh endpoint ticket (≈ 190 characters).
- The guest connects to the address in the code (ALPN `kiai/game/1`) and opens one bidirectional stream. Messages are JSON lines: `hello` (token, protocol version) → `setup` (size, komi, handicap, host colour, feedback on/off) → `accept` | `decline`, then `move` (with its move number), `resign`, and `count`.
- Connections with a wrong token are dropped; the host keeps waiting. A different protocol version is refused with a message to update.
- **Feedback is part of the invitation.** The host chooses "live feedback" or not; the guest sees it before accepting. With feedback, each side rates its own moves with its own KataGo and its own `feedback.toml`. Without, no rating, heartbeat or urgent cue runs; the review works afterwards.
- **Both apps check every move with `go_core`.** A move out of turn or an illegal move ends the online game with an error.
- **The host counts.** After two passes the host's KataGo finds the dead stones and sends them with the ownership; the guest scores with them, so both see the same result.
- Undo is not available online, and teaching mode never takes a move back.
- A lost connection ends the online part: the game stays on the board, and the user can start a new game or invite again. There is no reconnect yet.

Checked: a game over n0's relays on the real internet, also relay-only (`PING_RELAY_ONLY=1 cargo run -p net --example ping host|join`): the friend is connected about 2 s after pasting the code; a move round trip took 56 ms over the relay and under 2 ms direct. Two real networks behind home routers have not been tested yet.

## Consequences

- New dependencies: `iroh`, `iroh-tickets`. The minimum Rust version rises to 1.91 (iroh's).
- We depend on n0's public relays and DNS for address lookup. They are free, and nothing guarantees they stay that way. If needed, iroh's relay server (`iroh-relay`) can be self-hosted and configured with `RelayMode::Custom`.
- The relays see encrypted traffic only, plus both IP addresses. The code itself is the secret: whoever has it can join, once.
- A lobby for strangers can be added later on top of this crate (Nostr or iroh-gossip), without changing the game protocol.
