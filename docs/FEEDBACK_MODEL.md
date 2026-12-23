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
| `repeat` | number of beats (e.g. 2: the sound plays twice) |
| `visual` | `none`, `dot` (small colored marker on the stone), `ring`, `flash` (short board-edge glow). Only the last three rated moves are marked |
| `color` | `auto` (the theme's color for the grade, ADR 0006) or a hex color |
| `badge` | show a text badge in the side panel (`true/false`) |

Global switches:

- `mode`: `off` | `instant` | `delayed` (signal after the AI has replied) | `teaching` (instant + undo on grades ≥ `teaching_undo_from`)
- `min_grade`: signals fire only for grades at or worse than this one. For example, `inaccuracy` means good moves stay silent. Set it to `brilliant` to hear everything.
- `fire_on`: `final` (default, waits for the final analysis) or `provisional` (fires fast and does not fire again when the result is refined)
- `max_wait_ms`: if the analysis is not final in time, fire with the provisional grade (0 = always wait)

The signal fires **at most once per move**. When it fired on a provisional result, the final result only updates the stored rating (history, graph) silently and keeps the cue that was played. `fire_on` and `max_wait_ms` only apply in `instant` mode: `delayed` fires after the AI's reply anyway, and `teaching` waits for the final result before deciding whether to take the move back.
- `master_volume`, `mute`

**Sounds.** A sound is `none`, a **role** of the sound set, a library file, or a path to a custom `.ogg/.wav`. The roles are `stone`, `excellent`, `brilliant`, `inaccuracy`, `mistake`, `blunder`, `urgent`, `heartbeat`; a role plays as the active set's sound for it. The library in `ui/static/sounds/` holds every set's files (`goban_mistake`, `temple_urgent` …), four heartbeats (`heartbeat_natural`, `heartbeat_low`, `heartbeat_body`, `heartbeat_far`) and 58 CC0 recordings from Kenney (credits in `CREDITS.md` there). A config names a file without `.ogg`. Short names: `chime` → `excellent`, `click` → `inaccuracy`, `thud` → `mistake`, `buzz` → `blunder`. Names of the retired synthesized sounds (`rin`, `taiko` …) still load and play their role. A saved config keeps the name as written. `pitch` changes the playback rate.

**Sound sets** (ADR 0005). `sound_set` picks the set: `goban` (default; close and dry: real stones, crotales, woodblock, tamtam), `temple` (granite, bronze and tamtam in a stone hall), `crystal` (tuned crotales; mistakes turn dissonant), `mist` (slowed bronze and gongs in a wide space) or `silence` (only stone, brilliant and blunder; other roles are silent, visuals stay). Each set's `heartbeat` is one of the four heartbeats. Every set plays Goban's stone (`goban_stone`), so the click on each move stays the same when the set changes; older configs that name `temple_stone`, `mist_stone` … play it too. The files are loudness-balanced per role, so the presets play every cue at volume 1.0. Rust resolves the role, so every preset works with every set. Switching the preset keeps the sound set, the volume and mute. **Settings → Sound** holds everything you hear: volume, mute, the set (with a demo per set), and on/off for the stone, each grade's sound, the urgent cue and the heartbeat; the sound, volume, pitch and beats per grade are under its "Advanced". **Settings → Feedback** holds what Kiai shows and when: the preset, KataGo's estimate on the play screen (win chance and lead in points), mode, `min_grade`, timing, the marks per grade and the thresholds. A grade below `min_grade` stays silent; the Sound tab says so instead of hiding the switch.

**Stone sound (optional).** `[stone]` plays a sound each time a stone is placed, by either player. It ignores `mode`, so the click can stay on with feedback off; `mute` and the Silent preset turn it off. Kiai's own stone comes in five takes (`goban_stone`, `goban_stone_2` … `_5`); move `n` plays take `coach::stone_take(n)`, a fixed pseudo-random walk that never repeats a take, so a game sounds natural and the same on replay. When a move captures, `goban_capture` follows the stone (only with Kiai's own stone; a custom stone file plays alone).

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
sound_set = "goban"   # temple, crystal, mist, silence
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
brilliant  = { sound = "brilliant",   volume = 1.0,  repeat = 1, visual = "ring",  color = "auto", badge = true }
excellent  = { sound = "excellent",   volume = 1.0,  repeat = 1, visual = "dot",   color = "auto", badge = false }
good       = { sound = "none",                                   visual = "dot",   color = "auto", badge = false }
inaccuracy = { sound = "inaccuracy",  volume = 1.0,  repeat = 1, visual = "dot",   color = "auto", badge = true }
mistake    = { sound = "mistake",     volume = 1.0,  repeat = 1, visual = "dot",   color = "auto", badge = true }
blunder    = { sound = "blunder",     volume = 1.0,  repeat = 1, visual = "flash", color = "auto", badge = true }

[urgent_cue]
enabled = false
sound = "urgent"
repeat = 1
volume = 1.0

[heartbeat]
enabled = false
sound = "heartbeat"     # or heartbeat_natural, _low, _body, _far
base_bpm = 60
min_bpm = 45
max_bpm = 120
volume = 1.0

[stone]
enabled = true
sound = "stone"
volume = 1.0

[thinking]              # wait before the AI's reply, see ARCHITECTURE.md
steps = [0, 2, 5, 10, 20, 30, 60, 120, 180]   # seconds
exponent = 3.0
opening_moves = 20
variation = 0.3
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
  "confidence": "final", "cue": { "sound": "goban_mistake", "pitch": 0, "volume": 0.8,
  "repeat": 1, "visual": "dot", "color": "auto", "badge": true } }
```

The Rust side resolves the cue (config + preset + master volume), and the UI only plays it. This keeps the logic testable without audio.
