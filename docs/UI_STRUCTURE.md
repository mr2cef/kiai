# UI structure

Where every control belongs (issue #22, variant A of the prototype). Check it before adding one.

## One question decides

| Question | Place |
|---|---|
| Do I need it for the current move or position? | **On the screen**: at most 5 controls in Play, all tools in Review (see below) |
| Is it about the game being played? | **Play** |
| Is it about analysing or about files? | **Review** |
| Does it apply to one game? | **New game dialog**, which remembers the last choice |
| Does it stay the same across games? | **Settings** |

Everything has exactly one home. The only exception is mute, which is also in the top bar.

## Navigation

`TopBar.svelte` is the same in both places: `[ Play | Review ]`, mute, settings. There is no ☰ menu.

- **Play:** the game, Pass / Undo / Resign, "New game…".
- **Review:** the tools for a game record. The game and one SGF file are kept side by side ("This game | file.sgf"; shown only if there are both). A friend's review takes the place of the file ("With friends"). Switching places or reviews loses nothing. The review of a running game follows it.

## Review panel

Play stays calm because you are playing. In Review the tools are the point, so all of them are visible at once, without an edit mode. From top to bottom, most needed first:

1. **The record:** title, "Game info…", `Open… | Save… | Together…`; with friends, who is here and what happened last.
2. **Board:** 12 tools that say what a click does, one line of help, undo and redo. Below them what concerns the whole board: who plays next, and turning or mirroring the record.
3. **Moves and variations:** steps, jumps to the next mistake, comment or variation, playing the moves on their own, the tree, its order, "Start here" and "Find…".
4. **This move:** the player's own judgement, in words below the signs, and a comment. Name and "Who is better?" are under "More". The sign also stands on the stone and in the tree, where ★ marks key positions.
5. **KataGo:** one collapsed line, as it is the least important here. KataGo's moves are on the board, only while the Play tool is active: every move it searched, coloured by grade; those with 25 visits or more show their loss, the others are small dots.

A new tool goes into one of these parts; there is no sixth.

## New game dialog

`Computer | Friend online`. For the computer, three sections: **Opponent**, **Board** (size, colour, handicap) and **Response time**. The body scrolls; "Start game" stays in view.

## Settings

| Section | Answers |
|---|---|
| Feedback | What does Kiai show me, and when? |
| Sound | What do I hear? |
| Appearance | What does the app look like? |
| Engine | What does KataGo run on? |
| Help | How do I use it, and what if something does not work? (test sound, text for a bug report, keyboard shortcuts) |

## Rules

1. "…" means: this opens a dialog or a file picker.
2. The same thing has the same name everywhere.
3. Settings apply at once. If a restart is needed, a bar appears only after a change ("Restart KataGo to use this.").
4. A disabled control says why (as a tooltip in the Review panel).
5. Common choices on top, one collapsed "Advanced" at the bottom.
6. Every dialog uses `Dialog.svelte`: it closes with ✕, `Esc` and a click outside, keeps the focus inside and returns it, and scrolls when it is too tall. Only the first-start wizard cannot be dismissed.
7. Leaving something that would be lost (running game, unsaved changes in Review, also when joining friends or closing the window) asks first; nothing else does.
