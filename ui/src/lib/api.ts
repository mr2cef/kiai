import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import type {
  AppInfo,
  Change,
  Cue,
  DownloadProgress,
  EngineSettings,
  ModelsInfo,
  SetupInfo,
  ReviewState,
  Grade,
  EngineInfo,
  FeedbackConfig,
  GameEvent,
  GameState,
  InviteOptions,
  NewGame,
  OfferInfo,
  Point,
  Preset,
} from "./types";

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  engineInfo: () => invoke<EngineInfo | null>("engine_info"),
  newGame: (options: NewGame) => invoke<GameState>("new_game", { options }),
  gameState: () => invoke<GameState | null>("game_state"),
  play: (p: Point) => invoke<void>("play", { x: p.x, y: p.y }),
  pass: () => invoke<void>("pass"),
  /** "Play now": ends the wait before the AI's reply. */
  hurry: () => invoke<void>("hurry"),
  undo: () => invoke<GameState>("undo"),
  resign: () => invoke<GameState>("resign"),
  feedbackConfig: () => invoke<FeedbackConfig>("feedback_config"),
  setFeedbackPreset: (preset: Preset) =>
    invoke<FeedbackConfig>("set_feedback_preset", { preset }),
  feedbackPreset: (preset: Preset) =>
    invoke<FeedbackConfig>("feedback_preset", { preset }),
  saveFeedbackConfig: (config: FeedbackConfig) =>
    invoke<FeedbackConfig>("save_feedback_config", { config }),
  readSound: (path: string) => invoke<ArrayBuffer>("read_sound", { path }),
  previewCue: (config: FeedbackConfig, grade: Grade) =>
    invoke<Cue>("preview_cue", { config, grade }),
  setupInfo: () => invoke<SetupInfo>("setup_info"),
  reviewCurrentGame: (visits: number) =>
    invoke<ReviewState>("review_current_game", { visits }),
  reviewOpen: (path: string, visits: number) =>
    invoke<{ review: ReviewState; games: number }>("review_open", {
      path,
      visits,
    }),
  /** SGF text, e.g. pasted from another program. */
  reviewOpenText: (text: string, visits: number) =>
    invoke<{ review: ReviewState; games: number }>("review_open_text", {
      text,
      visits,
    }),
  reviewNew: (size: number, komi: number, visits: number) =>
    invoke<ReviewState>("review_new", { size, komi, visits }),
  reviewShowGame: (index: number) =>
    invoke<ReviewState>("review_show_game", { index }),
  reviewChange: (change: Change) =>
    invoke<ReviewState>("review_change", { change }),
  reviewUndo: () => invoke<ReviewState>("review_undo"),
  reviewRedo: () => invoke<ReviewState>("review_redo"),
  /** SGF text of a variation. */
  reviewCopy: (node: number) => invoke<string>("review_copy", { node }),
  reviewShare: (name: string) => invoke<string>("review_share", { name }),
  reviewJoin: (code: string, name: string) =>
    invoke<ReviewState>("review_join", { code, name }),
  reviewLeave: () => invoke<ReviewState>("review_leave"),
  reviewAlone: (on: boolean, shareLine: boolean) =>
    invoke<ReviewState>("review_alone", { on, shareLine }),
  reviewShowAnalysis: (on: boolean) =>
    invoke<ReviewState>("review_show_analysis", { on }),
  reviewWriting: (node: number | null) =>
    invoke<void>("review_writing", { node }),
  /** Back to the friends' review, after a look at another one. */
  reviewShowShared: () => invoke<ReviewState>("review_show_shared"),
  reviewState: () => invoke<ReviewState | null>("review_state"),
  reviewGoto: (node: number) => invoke<ReviewState>("review_goto", { node }),
  reviewPlay: (p: Point) =>
    invoke<ReviewState>("review_play", { x: p.x, y: p.y }),
  reviewPass: () => invoke<ReviewState>("review_pass"),
  reviewSave: (path: string) => invoke<ReviewState>("review_save", { path }),
  /** Shows the opened SGF file again, after a look at the game. */
  reviewShowFile: () => invoke<ReviewState>("review_show_file"),
  onlineInvite: (options: InviteOptions) =>
    invoke<string>("online_invite", { options }),
  onlineCancel: () => invoke<void>("online_cancel"),
  onlineJoin: (code: string) => invoke<OfferInfo>("online_join", { code }),
  onlineAccept: (visits: number) =>
    invoke<GameState>("online_accept", { visits }),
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

/** Opens a file picker for a custom cue sound. */
/** Asks for a KataGo net file (`.bin.gz` / `.txt.gz`). */
export async function pickNetFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "KataGo net", extensions: ["gz"] }],
  });
  return typeof r === "string" ? r : null;
}

export async function pickSoundFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Sound", extensions: ["ogg", "wav"] }],
  });
  return typeof r === "string" ? r : null;
}
