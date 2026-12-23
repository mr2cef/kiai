// The tools of the review: what a click on the board does.

import type { Change, Color, Mark, Point, ReviewState } from "../types";
import type { Name } from "../ui/Icon.svelte";

export type Tool =
  | "play"
  | "black"
  | "white"
  | "letters"
  | "numbers"
  | "text"
  | "triangle"
  | "square"
  | "circle"
  | "cross"
  | "arrow"
  | "line";

export type ToolInfo = {
  id: Tool;
  title: string;
  /** Shown on the button: a word, an icon or a stone. */
  text?: string;
  icon?: Name;
  stone?: Color;
};

export const TOOLS: ToolInfo[] = [
  { id: "play", title: "Play moves", text: "Play" },
  { id: "black", title: "Place black stones", stone: "black" },
  { id: "white", title: "Place white stones", stone: "white" },
  { id: "letters", title: "Letters: A, B, C …", text: "A" },
  { id: "numbers", title: "Numbers: 1, 2, 3 …", text: "1" },
  { id: "text", title: "Your own text", text: "Text" },
  { id: "triangle", title: "Triangle", icon: "triangle" },
  { id: "square", title: "Square", icon: "square" },
  { id: "circle", title: "Circle", icon: "circle" },
  { id: "cross", title: "Cross", icon: "cross" },
  { id: "arrow", title: "Arrow", icon: "arrow" },
  { id: "line", title: "Line", icon: "line" },
];

export const isLine = (t: Tool) => t === "arrow" || t === "line";

/** One line of help under the tools. */
export function hint(tool: Tool, from: Point | null): string {
  if (tool === "play") return "A new move starts a variation.";
  if (tool === "black" || tool === "white")
    return "Click a stone of this colour to remove it.";
  if (isLine(tool)) return from ? "Now the end." : "Click start and end.";
  return "Click again to remove.";
}

/**
 * The change a click makes; null if there is nothing to do yet. `from` is
 * the start of a line.
 */
export function clicked(
  tool: Tool,
  r: Pick<ReviewState, "cursor" | "stones" | "markup">,
  point: Point,
  text: string,
  from: Point | null,
): Change | null {
  const node = r.cursor;
  switch (tool) {
    case "play":
      return null;
    case "black":
    case "white": {
      const there = r.stones[point.y][point.x];
      const color = there === tool ? null : tool;
      return { type: "stone", node, point, color };
    }
    case "letters":
    case "numbers":
      return { type: "sequence", node, point, kind: tool };
    case "text": {
      const labelled = r.markup.labels.some(
        (l) => l.point.x === point.x && l.point.y === point.y,
      );
      if (labelled) return { type: "label", node, point, text: "" };
      return text.trim() ? { type: "label", node, point, text } : null;
    }
    case "arrow":
    case "line":
      if (!from || (from.x === point.x && from.y === point.y)) return null;
      return { type: "link", node, from, to: point, arrow: tool === "arrow" };
    default:
      return { type: "mark", node, point, mark: tool satisfies Mark };
  }
}
