// Keyboard shortcuts (WP 4.7). The `?` overlay lists them from here, so
// the list and the handlers in the play and review screens stay together.

export type Shortcut = { keys: string[]; label: string };
export type ShortcutGroup = { title: string; items: Shortcut[] };

export const SHORTCUTS: ShortcutGroup[] = [
  {
    title: "Everywhere",
    items: [
      { keys: ["?"], label: "Show or hide this overview" },
      { keys: ["Ctrl", ","], label: "Settings" },
      { keys: ["Esc"], label: "Close a dialog" },
    ],
  },
  {
    title: "Playing",
    items: [
      { keys: ["Ctrl", "Z"], label: "Take back your last move" },
      { keys: ["Ctrl", "N"], label: "New game" },
      { keys: ["Ctrl", "O"], label: "Open an SGF file" },
    ],
  },
  {
    title: "Review",
    items: [
      { keys: ["←", "→"], label: "Previous or next move" },
      { keys: ["PgUp", "PgDn"], label: "10 moves back or ahead" },
      { keys: ["Home", "End"], label: "Start or end of the line" },
      { keys: ["↑", "↓"], label: "Previous or next mistake" },
      { keys: ["P"], label: "Pass" },
      { keys: ["Esc"], label: "Back to the game" },
    ],
  },
];

/** True while the user types in a form field: shortcuts stay quiet. */
export function isTyping(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null;
  return !!t?.closest?.("input, select, textarea, [contenteditable]");
}

/** The `?` key (Shift + / on most layouts, its own key on others). */
export function isHelpKey(e: KeyboardEvent): boolean {
  return e.key === "?" && !e.ctrlKey && !e.metaKey && !e.altKey;
}
