import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppInfo,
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
};

export function onGameEvent(cb: (e: GameEvent) => void): Promise<UnlistenFn> {
  return listen<GameEvent>("kiai://event", (e) => cb(e.payload));
}

export function onEngineInfo(cb: (e: EngineInfo) => void): Promise<UnlistenFn> {
  return listen<EngineInfo>("kiai://engine", (e) => cb(e.payload));
}
