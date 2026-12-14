// Mirrors the Rust types sent over IPC (src-tauri/src/session.rs, crates/coach).

export type Color = "black" | "white";
export type Point = { x: number; y: number };
export type Grade =
  "brilliant" | "excellent" | "good" | "inaccuracy" | "mistake" | "blunder";
export type Visual = "none" | "dot" | "ring" | "flash";
export type Preset =
  "silent" | "minimal" | "coach" | "full" | "intuition" | "custom";
export type Mode = "off" | "instant" | "delayed" | "teaching";

export type Cue = {
  sound: string | null;
  pitch: number;
  volume: number;
  repeat: number;
  visual: Visual;
  color: string;
  badge: boolean;
};

export type MoveRating = {
  player: Color;
  move: string;
  grade: Grade;
  pointLoss: number;
  winrateDelta: number;
  winrateAfter: number;
  scoreLeadAfter: number;
  best: string | null;
  wasUrgent: boolean;
  confidence: "provisional" | "final";
};

export type RatedMove = {
  moveNumber: number;
  point: Point | null;
  rating: MoveRating;
  cue: Cue | null;
  undone: boolean;
};

export type GameResult =
  | { type: "score"; winner: Color | null; margin: number }
  | { type: "resign"; winner: Color };

export type GameState = {
  size: number;
  komi: number;
  stones: (Color | null)[][];
  toMove: Color;
  human: Color;
  moveNumber: number;
  lastMove: Point | null;
  lastWasPass: boolean;
  capturesBlack: number;
  capturesWhite: number;
  result: GameResult | null;
  thinking: boolean;
  ratings: RatedMove[];
  winrate: number | null;
  scoreLead: number | null;
};

export type GameEvent =
  | ({ type: "state" } & GameState)
  | ({ type: "moveRated" } & RatedMove)
  | { type: "error"; message: string };

export type EngineInfo = {
  status: "starting" | "ready" | "error";
  message: string | null;
};

export type AppInfo = {
  name: string;
  version: string;
  boardSizes: number[];
  feedbackErrors: string[];
  feedbackWarnings: string[];
};

export type NewGame = {
  size: number;
  komi: number;
  human: Color;
  visits: number;
};

export type FeedbackConfig = {
  preset: Preset;
  mode: Mode;
  min_grade: Grade;
  [key: string]: unknown;
};
