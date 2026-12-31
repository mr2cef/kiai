// Mirrors the Rust types sent over IPC (src-tauri/src/session.rs, crates/coach).

export type Color = "black" | "white";
export type Point = { x: number; y: number };
export type Grade =
  "brilliant" | "excellent" | "good" | "inaccuracy" | "mistake" | "blunder";
export type Visual = "none" | "dot" | "ring" | "flash";
export type Preset =
  "silent" | "minimal" | "coach" | "full" | "intuition" | "custom";
export type Mode = "off" | "instant" | "teaching";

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
  /** Name of the AI opponent, e.g. "Human-like 5k". */
  opponent: string;
  moveNumber: number;
  lastMove: Point | null;
  lastWasPass: boolean;
  capturesBlack: number;
  capturesWhite: number;
  result: GameResult | null;
  thinking: boolean;
  /** The AI takes its time and can be told to play now. */
  canHurry: boolean;
  ratings: RatedMove[];
  winrate: number | null;
  scoreLead: number | null;
  /** The human's position has one clearly best move. */
  urgent: boolean;
  heartbeat: HeartbeatCue | null;
  /** Played when moveNumber grows (not on a pass). */
  stoneSound: Cue | null;
  /** Played after the stone when the last move captured. */
  captureSound: Cue | null;
  /** Empty points the human may not play because of ko. */
  ko: Point[];
  /** KataGo is counting a game that ended by two passes. */
  counting: boolean;
  /** After the count: row-major, +1 = Black owns, −1 = White owns. */
  ownership: number[] | null;
  /** After the count: stones judged dead. */
  dead: Point[];
  /** Set in a game against a friend over the internet. */
  online: OnlineInfo | null;
};

export type OnlineInfo = {
  /** This app made the invitation. */
  host: boolean;
  /** Both players agreed to live feedback. */
  feedback: boolean;
  connected: boolean;
};

/** A game offered to a friend, who plays the other colour. */
export type GameSetup = {
  size: number;
  komi: number;
  handicap: number;
  /** The host's colour. */
  host: Color;
  feedback: boolean;
};

export type HeartbeatCue = { sound: string; bpm: number; volume: number };

export type GameEvent =
  | ({ type: "state" } & GameState)
  | ({ type: "moveRated" } & RatedMove)
  | { type: "urgent"; moveNumber: number; cue: Cue }
  | ({ type: "review" } & ReviewState)
  | { type: "error"; message: string };

// ---------------------------------------------------------------- review

export type NodeView = {
  id: number;
  parent: number | null;
  children: number[];
  /** Moves played up to and including this node. */
  moveNumber: number;
  color: Color | null;
  point: Point | null;
  /** GTP vertex, "pass", or null for a node without a move. */
  gtp: string | null;
  rating: MoveRating | null;
  /** Black's score lead / win rate after this node, once analysed. */
  scoreLead: number | null;
  winrate: number | null;
  comment: string | null;
  name: string | null;
  moveNote: MoveNote | null;
  positionNote: PositionNote | null;
  hotspot: boolean;
};

export type MoveNote =
  "veryGood" | "good" | "interesting" | "doubtful" | "bad" | "veryBad";
export type PositionNote = "black" | "white" | "even" | "unclear";
export type Mark = "triangle" | "square" | "circle" | "cross" | "selected";

/** What is drawn on the board of a position. */
export type Markup = {
  marks: { point: Point; mark: Mark }[];
  labels: { point: Point; text: string }[];
  links: { from: Point; to: Point; arrow: boolean }[];
  blackTerritory: Point[];
  whiteTerritory: Point[];
};

/** A move KataGo looked at. */
export type Candidate = {
  point: Point;
  visits: number;
  /** Compared with KataGo's best move, for the player to move. */
  pointLoss: number;
  winrateLoss: number;
  grade: Grade;
  best: boolean;
  /** Searched too little: shown small, without numbers. */
  uncertain: boolean;
};

/** A change to the record; the logic is in Rust (`review/change.rs`). */
export type Change =
  | { type: "mark"; node: number; point: Point; mark: Mark }
  | {
      type: "sequence";
      node: number;
      point: Point;
      kind: "letters" | "numbers";
    }
  | { type: "label"; node: number; point: Point; text: string }
  | { type: "link"; node: number; from: Point; to: Point; arrow: boolean }
  | { type: "clearMarkup"; node: number }
  | { type: "comment"; node: number; text: string }
  | { type: "name"; node: number; text: string }
  | { type: "moveNote"; node: number; note: MoveNote | null }
  | { type: "positionNote"; node: number; note: PositionNote | null }
  | { type: "hotspot"; node: number; on: boolean }
  | { type: "stone"; node: number; point: Point; color: Color | null }
  | { type: "info"; values: Record<string, string> }
  | { type: "toMove"; node: number; color: Color }
  | { type: "transform"; how: Transform }
  | { type: "paste"; node: number; text: string }
  | { type: "delete"; node: number }
  /** Deletes every variation that does not lead to the node. */
  | { type: "deleteOthers"; node: number }
  | { type: "makeMain"; node: number }
  | { type: "reorder"; node: number; index: number };

/** Changes the whole record. */
export type Transform =
  "turnRight" | "turnLeft" | "mirrorSides" | "mirrorTop" | "swapColors";

export type Move = { type: "play"; point: Point } | { type: "pass" };

/** What the user does in a review; the logic is in Rust. */
export type Action =
  | { type: "goto"; node: number }
  | { type: "play"; node: number; move: Move }
  | { type: "change"; change: Change }
  | { type: "undo" }
  | { type: "redo" }
  /** The comment being written; nobody else can meanwhile. */
  | { type: "writing"; node: number | null };

/** A record to open. */
export type GameRecord =
  | { type: "file"; path: string }
  /** SGF text, e.g. pasted from another program. */
  | { type: "text"; text: string }
  | { type: "new"; size: number; komi: number }
  /** A copy that starts with the position on the screen. */
  | { type: "here" };

export type ReviewSource = "game" | "file";

export type Person = {
  /** 0 is the host. */
  id: number;
  name: string;
  /** Trying something alone. */
  away: boolean;
  /** The comment they are writing. */
  writing: number | null;
};

export type What =
  | "joined"
  | "left"
  | "moved"
  | "played"
  | "stone"
  | "drew"
  | "wrote"
  | "judged"
  | "added"
  | "deleted"
  | "changed"
  | "undid"
  | "redid";

/** A review shared with friends. */
export type SharedView = {
  host: boolean;
  me: number;
  people: Person[];
  connected: boolean;
  alone: boolean;
  showAnalysis: boolean;
  did: { id: number; name: string; what: What } | null;
  code: string | null;
};

export type Mistake = {
  moveNumber: number;
  move: string;
  grade: Grade;
  pointLoss: number;
  best: string | null;
};

export type PlayerSummary = {
  player: Color;
  moves: number;
  accuracy: number | null;
  averagePointLoss: number | null;
  grades: Record<Grade, number>;
  biggestMistakes: Mistake[];
};

export type ReviewState = {
  /** The game on the play screen, or an SGF file or a friend's review. */
  source: ReviewSource;
  /** The open SGF file, also while the game is shown. */
  openFile: string | null;
  /** Variations that are not in a file yet. */
  unsaved: { game: boolean; file: boolean };
  hasFile: boolean;
  info: {
    size: number;
    komi: number;
    black: string | null;
    white: string | null;
    blackRank: string | null;
    whiteRank: string | null;
    result: string | null;
    date: string | null;
    /** Game info properties by SGF name. */
    details: Record<string, string>;
  };
  file: string | null;
  human: Color | null;
  nodes: NodeView[];
  mainLine: number[];
  cursor: number;
  /** Root → cursor → first children: the line the graph shows. */
  line: number[];
  stones: (Color | null)[][];
  toMove: Color;
  lastMove: Point | null;
  /** Row-major, +1 = Black owns, −1 = White owns. */
  ownership: number[] | null;
  suggestion: {
    gtp: string;
    point: Point | null;
    pv: string[];
    scoreLead: number;
  } | null;
  candidates: Candidate[];
  /** [Black, White] over the main line. */
  summary: [PlayerSummary, PlayerSummary];
  progress: { done: number; total: number; running: boolean };
  markup: Markup;
  canUndo: boolean;
  canRedo: boolean;
  /** Titles of all games in the file, and which one this is. */
  games: string[];
  gameIndex: number;
  /** Which review friends see, also while another one is shown. */
  sharing: ReviewSource | null;
  shared: SharedView | null;
};

export type Backend = "gpu" | "cpu";

export type EngineInfo = {
  /** `setup`: no neural net installed, run the setup wizard. */
  status: "starting" | "ready" | "error" | "setup";
  message: string | null;
  backend: Backend;
  /** File name of the net KataGo runs with. */
  model: string | null;
  /** Why Kiai changed the engine settings by itself. */
  notice: string | null;
};

/** What Settings → Help shows for a bug report. */
export type Diagnostics = {
  /** Rows of label (may be empty) and value. */
  sections: { title: string; rows: [string, string][] }[];
  text: string;
};

export type SetupInfo = {
  /** No engine settings saved yet. */
  firstStart: boolean;
  modelInstalled: boolean;
  backend: Backend;
  /** Backends whose KataGo build is installed. */
  backends: Backend[];
  /** The computer may have frozen on the graphics card before. */
  gpuFroze: boolean;
  models: ModelsInfo;
};

/** `model`: file name of the chosen net; null = the default net. */
export type EngineSettings = { backend: Backend; model?: string | null };

/** A net Kiai offers to download (pinned in `katago.lock`, ADR 0008). */
export type CatalogNet = {
  id: string;
  label: string;
  hint: string;
  sizeMb: number;
  file: string;
  recommendedFor: Backend | null;
  installed: boolean;
};

/** A net file on this computer that is not in the catalog. */
export type InstalledNet = {
  file: string;
  path: string;
  catalog: string | null;
  label: string;
  origin: "bundled" | "user" | "dev" | "external";
  bytes: number;
};

export type ModelsInfo = {
  catalog: CatalogNet[];
  others: InstalledNet[];
  /** File names the user may remove. */
  removable: string[];
  /** File name of the net that runs with the saved choice. */
  active: string | null;
  /** KIAI_KATAGO_MODEL is set and wins over the choice. */
  envOverride: boolean;
  human: HumanNet;
};

/** The extra net for human-like opponents (ADR 0009). */
export type HumanNet = {
  id: string;
  file: string;
  sizeMb: number;
  installed: boolean;
  removable: boolean;
};

export type DownloadProgress = { received: number; total: number | null };

export type AppInfo = {
  name: string;
  version: string;
  boardSizes: number[];
  aiLevels: string[];
  /** Built-in sounds: set roles, then all files. */
  sounds: string[];
  /** Roles of a sound set ("stone", "excellent" …). */
  setRoles: string[];
  /** Per sound set: role → library file (`null`: silent in that set). */
  soundSets: { id: SoundSet; sounds: Record<string, string | null> }[];
  feedbackErrors: string[];
  feedbackWarnings: string[];
};

export type NewGame = {
  size: number;
  komi: number;
  human: Color;
  strength: AiStrength;
  /** 0 or 2–9 handicap stones for Black. */
  handicap: number;
  /** Longest wait before a difficult move, in seconds (0 = instant). */
  thinkingSecs: number;
};

/** `rank` is e.g. "15k" or "2d". */
export type AiStrength =
  | { type: "full" }
  | { type: "rank"; rank: string }
  /** Like a person of this rank; `classic`: openings before AlphaZero. */
  | { type: "human"; rank: string; classic: boolean }
  /** Like professionals around this year. */
  | { type: "pro"; year: number };

export type CueSpec = {
  sound: string;
  pitch: number;
  volume: number;
  repeat: number;
  visual: Visual;
  color: string;
  badge: boolean;
};

export const GRADES: Grade[] = [
  "brilliant",
  "excellent",
  "good",
  "inaccuracy",
  "mistake",
  "blunder",
];

/** Mirrors coach::FeedbackConfig (snake_case like feedback.toml). */
export type SoundSet = "goban" | "temple" | "crystal" | "mist" | "silence";

export type FeedbackConfig = {
  preset: Preset;
  /** Sound set: a cue that names a role plays the set's sound for it. */
  sound_set: SoundSet;
  mode: Mode;
  min_grade: Grade;
  master_volume: number;
  mute: boolean;
  soften_when_decided: boolean;
  decided_margin: number;
  urgent_gap: number;
  teaching_undo_from: Grade;
  thresholds: {
    excellent: number;
    good: number;
    inaccuracy: number;
    mistake: number;
  };
  board_scale: Record<string, number>;
  cues: Record<Grade, CueSpec>;
  urgent_cue: {
    enabled: boolean;
    sound: string;
    pitch: number;
    repeat: number;
    volume: number;
  };
  heartbeat: {
    enabled: boolean;
    sound: string;
    base_bpm: number;
    min_bpm: number;
    max_bpm: number;
    volume: number;
  };
  stone: { enabled: boolean; sound: string; volume: number };
  /** How long the AI waits before it answers. */
  thinking: {
    steps: number[];
    exponent: number;
    opening_moves: number;
    variation: number;
  };
};
