# Feedback model

How one player move becomes feedback. All thresholds and signals are **configuration** (`feedback.toml`, editable in the settings UI). Nothing here is hard-coded.

## 1. Inputs (from KataGo)

- `before`: analysis of the position before the move (candidates with scoreLead, winrate, visits, prior)
- `after`: analysis after the move (scoreLead and winrate from the player's perspective)

## 2. Metrics

- **Point loss** = `before.rootInfo.scoreLead − after.rootInfo.scoreLead` (player's perspective, clamped to ≥ 0). This is the primary metric, the same approach KaTrain uses. If the player chose KataGo's top move, the loss is 0, because any difference is search noise.
- **Winrate delta** = `after.winrate − before.winrate`.
- **Urgency** = gap between the best and second-best candidate ≥ `urgent_gap` points. Only candidates with ≥ 3 visits count. It is known *before* the player moves.
- **Confidence** = `provisional` while either analysis is a partial result or has < 20 root visits, then `final`.

## 3. Grades

The grades come from configurable point-loss thresholds. Defaults are for 19×19. Smaller boards multiply the thresholds by `board_scale[size]`.

| Grade | id | Default point loss |
|---|---|---|
| Brilliant | `brilliant` | best move **and** the position was urgent |
| Excellent | `excellent` | < 0.5 |
| Good | `good` | 0.5 – 1.5 |
| Inaccuracy | `inaccuracy` | 1.5 – 3 |
| Mistake | `mistake` | 3 – 6 |
| Blunder | `blunder` | ≥ 6 |

Optional adjustment: when the game is decided (|winrate − 0.5| > `decided_margin`), grades move one step toward "good" (`soften_when_decided = true`).

## 4. Move signal (per grade)

**Every grade can trigger its own signal.** The signal is not limited to urgent moves. Each grade has its own *cue*, made of channels that can be switched on and off separately:

| Channel | Options |
|---|---|
| `sound` | `none`, a built-in sound, or a path to a custom `.ogg/.wav` (see "Sounds" below) |
| `volume` | 0.0 – 1.0 |
| `pitch` | semitone offset, so one sample can sound "brighter" or "darker" per grade |
| `repeat` | number of beats (e.g. 2 for a mistake: the taiko strikes twice) |
| `visual` | `none`, `dot` (small colored marker on the stone), `ring`, `flash` (short board-edge glow) |
| `color` | hex color |
| `badge` | show a text badge in the side panel (`true/false`) |

Global switches:

- `mode`: `off` | `instant` | `delayed` (signal after the AI has replied) | `teaching` (instant + undo on grades ≥ `teaching_undo_from`)
- `min_grade`: signals fire only for grades at or worse than this one. For example, `inaccuracy` means good moves stay silent. Set it to `brilliant` to hear everything.
- `fire_on`: `final` (default, waits for the final analysis) or `provisional` (fires fast and does not fire again when the result is refined)
- `max_wait_ms`: if the analysis is not final in time, fire with the provisional grade (0 = always wait)

The signal fires **at most once per move**. When it fired on a provisional result, the final result only updates the stored rating (history, graph) silently and keeps the cue that was played. `fire_on` and `max_wait_ms` only apply in `instant` mode: `delayed` fires after the AI's reply anyway, and `teaching` waits for the final result before deciding whether to take the move back.
- `master_volume`, `mute`

**Sounds.** Kiai has its own sound set, synthesized by `scripts/synth-sounds.py` (ADR 0004): `stone_kaya`, `kaya_tick`, `rin`, `bowl_bright`, `koto`, `mokugyo`, `taiko`, `temple_bell`, `bowl_low`, `heartbeat_soft`. The library in `ui/static/sounds/` also holds 58 CC0 recordings (Kenney Interface and Impact Sounds, two heartbeats; credits in `CREDITS.md` there). A config can name any of them without `.ogg` (e.g. `rin`, `glass_003`) or use a short name: `chime` → `rin`, `click` → `mokugyo`, `thud` → `taiko`, `buzz` → `temple_bell`, `heartbeat` → `heartbeat_soft`, `stone` → `stone_kaya`. A saved config keeps the name as written. `pitch` changes the playback rate.

**Sound sets.** `sound_set` picks Kiai's set: `kaya` (default; wood, stone, bells) or `cosmos` (stereo glass bells, gliding tones, sub pulses, long space). With `cosmos`, every Kiai sound a cue names plays as its twin: `stone_kaya` → `cosmos_stone`, `kaya_tick` → `cosmos_tick`, `rin` → `cosmos_chime`, `bowl_bright` → `cosmos_bloom`, `koto` → `cosmos_harp`, `mokugyo` → `cosmos_drift`, `taiko` → `cosmos_pulse`, `temple_bell` → `cosmos_void`, `bowl_low` → `cosmos_swell`, `heartbeat_soft` → `cosmos_heartbeat`. Other library sounds and own files play unchanged. Rust does the swap when it resolves a cue, so every preset works with both sets. Switching the preset keeps the sound set. The settings screen lists every sound with a listen button.

**Stone sound (optional).** `[stone]` plays a sound each time a stone is placed, by either player. It ignores `mode`, so the click can stay on with feedback off; `mute` and the Silent preset turn it off.

**Separate cue (optional): urgent position.** This one plays *before* the player moves when the position has one clearly best move (the SensAI idea). Toggle: `urgent_cue.enabled`.

**Separate background (optional): heartbeat.** This is a continuous heartbeat whose bpm follows the winrate (`bpm = base_bpm × f(winrate)`). Toggle: `heartbeat.enabled`. It plays independently of the per-move cues, and the per-move cues play on top of it. The bpm glides toward a new target over a few beats instead of jumping.

## 5. Presets

These are shipped in the app. The user can copy one and edit it.

- **Silent**: mode `off`
- **Minimal**: only `mistake` and `blunder`, sound only
- **Coach** (default): all grades ≥ `inaccuracy`, dot + sound, rising intensity
- **Full**: every grade incl. positive cues for `brilliant`/`excellent`
- **Intuition**: no visuals, only sounds + heartbeat + urgent cue

## 6. Example `feedback.toml`

```toml
preset = "custom"
sound_set = "kaya"    # or "cosmos"
mode = "instant"
min_grade = "inaccuracy"
fire_on = "final"
max_wait_ms = 1500
master_volume = 0.8
soften_when_decided = true
decided_margin = 0.45
urgent_gap = 3.0
teaching_undo_from = "blunder"

[thresholds]          # point loss, upper bounds, 19x19
excellent  = 0.5
good       = 1.5
inaccuracy = 3.0
mistake    = 6.0      # >= mistake upper bound => blunder

[board_scale]
9 = 0.5
13 = 0.75
19 = 1.0

[cues]
brilliant  = { sound = "bowl_bright", volume = 0.6,  repeat = 1, visual = "ring",  color = "#7cc0e8", badge = true }
excellent  = { sound = "rin",         volume = 0.4,  repeat = 1, visual = "dot",   color = "#86c79a", badge = false }
good       = { sound = "none",                                   visual = "dot",   color = "#bccb8f", badge = false }
inaccuracy = { sound = "mokugyo",     volume = 0.5,  repeat = 1, visual = "dot",   color = "#e3b55a", badge = true }
mistake    = { sound = "taiko",       volume = 0.7,  repeat = 2, visual = "dot",   color = "#de8a4f", badge = true }
blunder    = { sound = "temple_bell", volume = 0.85, repeat = 1, visual = "flash", color = "#d0503f", badge = true }

[urgent_cue]
enabled = false
sound = "bowl_low"
repeat = 1
volume = 0.5

[heartbeat]
enabled = false
sound = "heartbeat_soft"
base_bpm = 60
min_bpm = 45
max_bpm = 120
volume = 0.3

[stone]
enabled = true
sound = "stone_kaya"
volume = 0.6
```

Validation: thresholds must increase, volumes must be in [0, 1], and unknown keys produce a warning (not a crash). An invalid file falls back to the default preset and shows a notice in the UI.

## 7. Game summary (review)

The review rates **both** players' moves with the same grades. The summary covers the main line:

- **Accuracy** per move = `100 × 0.75^(point loss / board_scale[size])`. A perfect move scores 100. Each 19×19-equivalent point lost costs a quarter of what is left (1 point → 75, 3 → 42, 6 → 18). The game's accuracy is the mean over a player's moves.
- **Moves per grade**, the **average point loss**, and the **three biggest mistakes** (inaccuracy or worse).
- `soften_when_decided` applies here too: in a decided game a big loss can show as a mistake instead of a blunder.

Ratings in the review are computed from the stored analyses with the current `feedback.toml`, so changed thresholds apply at once.

Saved SGF files carry the ratings for other programs: a KaTrain-style `C` comment (e.g. `[Kiai] W Q16: Mistake, 4.2 points lost. KataGo preferred R14. Score: B+3.1`), `V` (Black's score lead), and the private properties `KG` (grade) and `KL` (point loss). A comment already in the file is kept, and the Kiai part is replaced on the next save.

## 8. Output event (Rust → UI)

```json
{ "type": "MoveRated", "moveNo": 42, "move": "Q16", "grade": "mistake",
  "pointLoss": 4.2, "winrateDelta": -0.11, "best": "R14", "wasUrgent": false,
  "confidence": "final", "cue": { "sound": "taiko", "pitch": 0, "volume": 0.56,
  "repeat": 2, "visual": "dot", "color": "#de8a4f", "badge": true } }
```

The Rust side resolves the cue (config + preset + master volume), and the UI only plays it. This keeps the logic testable without audio.
