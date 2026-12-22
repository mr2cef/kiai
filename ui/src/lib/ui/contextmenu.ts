// The web view's right-click menu offers "Reload", "Back" and the like,
// which make no sense in an app (issue #25). It stays only where it helps:
// in text fields, for copy and paste.

const TEXT_INPUTS = new Set(["text", "search", "url", "email", "number", ""]);

/** True if the right-click menu should open on this element. */
export function wantsContextMenu(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null;
  if (!el || typeof el.closest !== "function") return false;
  if (el.closest("textarea, [contenteditable]:not([contenteditable='false'])"))
    return true;
  const input = el.closest("input");
  return !!input && TEXT_INPUTS.has(input.getAttribute("type") ?? "");
}

/** Blocks the right-click menu outside text fields. Returns the remover. */
export function limitContextMenu(win: Window = window): () => void {
  const block = (e: MouseEvent) => {
    if (!wantsContextMenu(e.target)) e.preventDefault();
  };
  win.addEventListener("contextmenu", block);
  return () => win.removeEventListener("contextmenu", block);
}
