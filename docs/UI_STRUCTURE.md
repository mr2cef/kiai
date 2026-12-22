# UI structure

Where every control belongs (issue #22, variant A of the prototype). Check it before adding one.

## One question decides

| Question | Place |
|---|---|
| Do I need it for the current move or position? | **On the screen**, at most 5 controls |
| Is it about the game being played? | **Play** |
| Is it about analysing or about files? | **Review** |
| Does it apply to one game? | **New game dialog**, which remembers the last choice |
| Does it stay the same across games? | **Settings** |

Everything has exactly one home. The only exception is mute, which is also in the top bar.

## Navigation

`TopBar.svelte` is the same in both places: `[ Play | Review ]`, mute, settings. There is no ☰ menu.

- **Play:** the game, Pass / Undo / Resign, "New game…".
- **Review:** "Open SGF…", "Save SGF…", the analysis. The game and one SGF file are reviewed side by side ("This game | file.sgf"). Switching places or reviews loses nothing. The review of a running game follows it.

## New game dialog

`Computer | Friend online`. For the computer, three sections: **Opponent**, **Board** (size, colour, handicap) and **Response time**. The body scrolls; "Start game" stays in view.

## Settings

| Section | Answers |
|---|---|
| Feedback | What does Kiai show me, and when? |
| Sound | What do I hear? |
| Appearance | What does the app look like? |
| Engine | What does KataGo run on? |
| Help | How do I use it? (keyboard shortcuts, version) |

## Rules

1. "…" means: this opens a dialog or a file picker.
2. The same thing has the same name everywhere.
3. Settings apply at once. If a restart is needed, a bar appears only after a change ("Restart KataGo to use this.").
4. A disabled control says why.
5. Common choices on top, one collapsed "Advanced" at the bottom.
6. Every dialog uses `Dialog.svelte`: it closes with ✕, `Esc` and a click outside, keeps the focus inside and returns it, and scrolls when it is too tall. Only the first-start wizard cannot be dismissed.
7. Leaving something that would be lost (running game, unsaved variations) asks first; nothing else does. Not done yet: closing the window does not ask.
