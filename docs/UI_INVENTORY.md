# UI inventory (WP 4.1)

Every visible element of v0.2.0, with a proposal: **keep**, **move** (behind a
menu, a toggle or "Advanced") or **drop**. Rule: the default view shows what is
needed to play. Status: **implemented** on `m4/frontend-rewrite` (ADR 0006). The win-chance
bar is a switch in Settings → Appearance (off by default); the move list is gone
from the play screen; prisoners show in the end-of-game card.

Counted elements on the play screen during a game: about **20** now, **7**
after the proposal (board aside).

## Play screen, side panel

| Element | Now | Proposal | Why |
|---|---|---|---|
| Brand header: logo + "Kiai" | always | **drop** | The window title already says it |
| Engine status dot ("ready") | always | **move**: only shown when KataGo is *not* ready | Nobody needs "ready" while playing |
| Engine / feedback.toml notices | on problems | **keep** | Needed when something is wrong |
| Players: stone, "You" / "KataGo 1d" | always | **keep**, one line each; the player to move is highlighted, a soft pulse while KataGo thinks | Answers "whose turn?" |
| Prisoners ("3 captured") | always | **drop** (shown in the end-of-game card) | Area scoring: prisoners do not count |
| Win-chance bar, "You 54 %", "lead +2.5" | always | **move**: off by default, switch in the menu | Distracts; the heartbeat carries this feeling |
| Status line ("Your move", "KataGo is thinking") | always | **drop**; merged into the player lines. Counting and the result go to the end-of-game card (4.7) | Same information twice |
| Move number | always | **drop** | Visible in review |
| Verdict card: eyebrow "Last move · Q16" | always | **drop** | The stone marker on the board shows which move |
| Verdict card: grade word in its color | always | **keep** | The core of the app |
| Verdict card: "2.4 points", "KataGo: R14" | always | **keep**, one small line | Useful, short |
| Verdict card: "refining" | provisional | **drop** | Internal state |
| Verdict card: "Urgent position…" note | on urgent moves | **keep**, only for *Brilliant* | Explains the grade |
| Verdict card: "Taken back. Try again." | teaching mode | **keep** | Needed in teaching mode |
| Verdict empty state "Each of your moves is rated here." | before move 1 | **drop** | Self-explanatory after one move |
| Pass / Undo / Resign | always | **keep** (Resign asks first, 4.7) | Needed to play |
| Move list with grades | always | **drop** from play; it lives in review | Long, rarely read during play |
| Button "New game" | always | **keep**, the only prominent button | |
| Buttons Review, Open, Sound, Settings, Engine | always | **move** into one menu (☰): New game…, Open SGF…, Review this game, Settings… | Five buttons → one |
| Feedback preset select + version | always | **move** into settings (front page); version into settings "About" | Set once, not every game |
| Sound set button ("Temple · muted") | always | **move** into settings; a mute icon stays next to ☰ | Mute is the only sound control needed during a game |

## Start (no game yet)

| Element | Now | Proposal | Why |
|---|---|---|---|
| Dimmed board + big logo + "Kiai" + "Feel every move." | always | **drop** the overlay; a plain empty board | Decoration |
| New-game form in the panel | always | **keep** | |

## New-game form

| Element | Now | Proposal | Why |
|---|---|---|---|
| Board size 9 / 13 / 19 | yes | **keep** | |
| You play Black / White | yes | **keep** | |
| Opponent strength (20k … 9d, Full) | yes | **keep** | |
| Handicap | yes | **move** under "More" (collapsed) | Most games are even |
| Analysis depth | yes | **move** into settings → Advanced | Not a per-game choice |

## Review

| Element | Now | Proposal | Why |
|---|---|---|---|
| Back button + game title | yes | **keep** | |
| Meta line "19×19 · komi 6.5 · B+R · date" | yes | **drop** (tooltip on the title) | Rarely needed |
| Analysis progress | while running | **keep** | |
| Score graph, click to jump | yes | **keep**; it is the main navigation | |
| Navigation ⏮ ◀ Move 42 ▶ ⏭ | yes | **keep** ◀ Move ▶; **drop** ⏮ ⏭ (Home/End keys) | |
| Mistake navigation: ◀, grade select, "of", player select, ▶ | yes | **keep** "◀ Mistake ▶" for *your* mistakes and worse; **move** both selects to Advanced | Two selects for one jump |
| Card: move, grade, points lost, KataGo's move | yes | **keep** | |
| Card: "Score B+3.1 · Black wins 62 %" | yes | **drop**; the graph shows it | |
| Card: "Next, KataGo plays R14 · PV" | yes | **move**: only with "Best move" on | |
| Card: SGF comment | if present | **keep** | |
| Variations block (chips, make main line, delete) | when present | **keep** (already only when needed) | |
| Toggles Territory / Best move | yes | **keep** as two icon toggles | |
| Pass button | yes | **move** into the menu / key `P` | Rare in review |
| Hint "Click the board to try your own move…" | always | **drop** (shown once, the first time) | |
| Summary: accuracy per player | yes | **keep** | |
| Summary: points lost per move | yes | **drop** | Accuracy says it |
| Summary: table of moves per grade | yes | **move** under "Details" (collapsed) | 12 numbers nobody reads first |
| Summary: biggest mistakes chips | yes | **keep** | Best way into the review |
| Save SGF + file name | yes | **keep** Save; **drop** the file name (title shows it) | |

## Settings, sound menu, engine dialog

Today there are three dialogs, and the feedback settings repeat the sound menu
(set, master volume, mute, stone sound). Proposal (4.4): **one settings dialog**.

**Front page**

| Element | From | Proposal |
|---|---|---|
| Preset as 5 cards, one line each (Silent, Minimal, Coach, Full, Intuition) | footer select | **keep** |
| Sound set with ▶ demo | sound menu | **keep** |
| Volume + mute | sound menu, settings | **keep** (once) |
| Stone sound on/off | sound menu, settings | **keep** |
| Heartbeat on/off | sound menu, settings | **keep** |

**Advanced** (collapsed)

| Element | From | Proposal |
|---|---|---|
| Mode, "Signal from grade", timing (`fire_on`, `max_wait_ms`), teaching undo | settings "When" | **move** |
| Signal per grade: 6 rows × sound, volume, pitch, beats, marker, badge, ▶ | settings | **move** |
| Thresholds (points lost) | settings | **move** |
| Urgent cue: on, sound, gap | settings "Intuition" | **move** (on/off could join the front page if Intuition is used a lot) |
| Heartbeat sound, volume, bpm min/base/max | settings, sound menu | **move** |
| Stone sound choice | sound menu | **move** |
| Analysis depth | new-game form | **move** |
| Mistake navigation filters | review | **move** |
| Win-chance bar during play | play panel | **move** (switch) |

**Engine** (own section at the bottom): backend OpenCL/CPU, network, version.

## Open questions

1. Is the win-chance bar off by default acceptable, or should it stay visible?
2. Prisoners only in the end-of-game card: fine?
3. Move list gone from the play screen: fine, or keep it collapsed?
