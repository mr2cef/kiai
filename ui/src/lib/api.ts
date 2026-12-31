import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  Action,
  AppInfo,
  Cue,
  Diagnostics,
  DownloadProgress,
  EngineSettings,
  ModelsInfo,
  SetupInfo,
  Grade,
  EngineInfo,
  FeedbackConfig,
  GameEvent,
  GameState,
  NewGame,
  Point,
  Preset,
  GameRecord,
  GameSetup,
  ReviewSource,
} from "./types";

// A game or a review that changes arrives as an event, never as an answer.
export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  engineInfo: () => invoke<EngineInfo | null>("engine_info"),
  newGame: (options: NewGame) => invoke<void>("new_game", { options }),
  gameState: () => invoke<GameState | null>("game_state"),
  play: (p: Point) => invoke<void>("play", { x: p.x, y: p.y }),
  pass: () => invoke<void>("pass"),
  /** How closely KataGo looks at every position. */
  setVisits: (visits: number) => invoke<void>("set_visits", { visits }),
  /** "Play now": ends the wait before the AI's reply. */
  hurry: () => invoke<void>("hurry"),
  undo: () => invoke<void>("undo"),
  resign: () => invoke<void>("resign"),
  feedbackConfig: () => invoke<FeedbackConfig>("feedback_config"),
  setFeedbackPreset: (preset: Preset) =>
    invoke<FeedbackConfig>("set_feedback_preset", { preset }),
  saveFeedbackConfig: (config: FeedbackConfig) =>
    invoke<FeedbackConfig>("save_feedback_config", { config }),
  previewCue: (config: FeedbackConfig, grade: Grade) =>
    invoke<Cue>("preview_cue", { config, grade }),
  diagnostics: () => invoke<Diagnostics>("diagnostics"),
  /** Sounds even if Kiai is muted; fails with the reason. */
  testSound: () => invoke<void>("test_sound"),
  setupInfo: () => invoke<SetupInfo>("setup_info"),
  reviewOpen: (record: GameRecord) => invoke<void>("review_open", { record }),
  /** The game on the play screen, or the opened record. */
  reviewShow: (source: ReviewSource) => invoke<void>("review_show", { source }),
  /** Another game of the opened file. */
  reviewShowGame: (index: number) =>
    invoke<void>("review_show_game", { index }),
  reviewAct: (action: Action) => invoke<void>("review_act", { action }),
  /** SGF text of a variation. */
  reviewCopy: (node: number) => invoke<string>("review_copy", { node }),
  reviewSave: (path: string) => invoke<void>("review_save", { path }),
  /** Returns the code for the friends. */
  reviewShare: (name: string) => invoke<string>("review_share", { name }),
  reviewJoin: (code: string, name: string) =>
    invoke<void>("review_join", { code, name }),
  reviewLeave: () => invoke<void>("review_leave"),
  reviewAlone: (on: boolean, shareLine: boolean) =>
    invoke<void>("review_alone", { on, shareLine }),
  reviewShowAnalysis: (on: boolean) =>
    invoke<void>("review_show_analysis", { on }),
  onlineInvite: (setup: GameSetup) =>
    invoke<string>("online_invite", { setup }),
  onlineCancel: () => invoke<void>("online_cancel"),
  onlineJoin: (code: string) => invoke<GameSetup>("online_join", { code }),
  onlineAccept: () => invoke<void>("online_accept"),
  downloadModel: (id: string) => invoke<ModelsInfo>("download_model", { id }),
  cancelDownload: () => invoke<void>("cancel_download"),
  addModel: (path: string) => invoke<ModelsInfo>("add_model", { path }),
  removeModel: (file: string) => invoke<ModelsInfo>("remove_model", { file }),
  applyEngineSettings: (settings: EngineSettings) =>
    invoke<void>("apply_engine_settings", { settings }),
};

export function onDownloadProgress(
  cb: (p: DownloadProgress) => void,
): Promise<UnlistenFn> {
  return listen<DownloadProgress>("kiai://download", (e) => cb(e.payload));
}

export function onGameEvent(cb: (e: GameEvent) => void): Promise<UnlistenFn> {
  return listen<GameEvent>("kiai://event", (e) => cb(e.payload));
}

export function onEngineInfo(cb: (e: EngineInfo) => void): Promise<UnlistenFn> {
  return listen<EngineInfo>("kiai://engine", (e) => cb(e.payload));
}

const SGF_FILTER = [{ name: "SGF game", extensions: ["sgf"] }];

/** Picks an SGF file to open. */
export async function pickSgfToOpen(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: SGF_FILTER,
  });
  return typeof r === "string" ? r : null;
}

/** Picks where to save an SGF file. */
export async function pickSgfToSave(suggested: string): Promise<string | null> {
  const r = await save({ defaultPath: suggested, filters: SGF_FILTER });
  if (!r) return null;
  return r.toLowerCase().endsWith(".sgf") ? r : `${r}.sgf`;
}

/** Asks for a KataGo net file (`.bin.gz` / `.txt.gz`). */
export async function pickNetFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "KataGo net", extensions: ["gz"] }],
  });
  return typeof r === "string" ? r : null;
}

/** Opens a file picker for a custom cue sound. */
export async function pickSoundFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Sound", extensions: ["ogg", "wav"] }],
  });
  return typeof r === "string" ? r : null;
}
