import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open } from "@tauri-apps/plugin-dialog";
import type {
  AppInfo,
  Cue,
  DownloadProgress,
  EngineSettings,
  SetupInfo,
  Grade,
  EngineInfo,
  FeedbackConfig,
  GameEvent,
  GameState,
  NewGame,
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
  downloadModel: () => invoke<void>("download_model"),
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

/** Opens a file picker for a custom cue sound. */
export async function pickSoundFile(): Promise<string | null> {
  const r = await open({
    multiple: false,
    directory: false,
    filters: [{ name: "Sound", extensions: ["ogg", "wav"] }],
  });
  return typeof r === "string" ? r : null;
}
