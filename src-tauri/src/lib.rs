//! Kiai desktop app: Tauri commands and events around [`session::Session`].

mod paths;
mod session;

use coach::{Cue, FeedbackConfig, Grade, Preset};
use engine::{EngineStatus, KataGo};
use go_core::Point;
use serde::Serialize;
use session::{Event, EventSink, GameState, NewGame, Session, Timing};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

/// Event name for game events (`session::Event`, tagged by `type`).
const GAME_EVENT: &str = "kiai://event";
/// Event name for engine status changes (`EngineInfo`).
const ENGINE_EVENT: &str = "kiai://engine";

struct TauriSink(AppHandle);

impl EventSink for TauriSink {
    fn emit(&self, event: Event) {
        if let Err(e) = self.0.emit(GAME_EVENT, &event) {
            log::warn!("could not emit event: {e}");
        }
    }
}

/// Engine status as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInfo {
    /// `starting` | `ready` | `error`
    status: &'static str,
    message: Option<String>,
}

#[derive(Default)]
struct EngineInfoState(Mutex<Option<EngineInfo>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    board_sizes: [u8; 3],
    /// Selectable AI ranks, weakest first ("20k" … "4d").
    ai_levels: Vec<String>,
    /// Problems with the user's feedback.toml (it fell back to defaults).
    feedback_errors: Vec<String>,
    feedback_warnings: Vec<String>,
}

struct FeedbackLoad {
    errors: Vec<String>,
    warnings: Vec<String>,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl ToString) -> String {
    e.to_string()
}

#[tauri::command]
fn app_info(load: State<'_, FeedbackLoad>) -> AppInfo {
    AppInfo {
        name: "Kiai",
        version: env!("CARGO_PKG_VERSION"),
        board_sizes: go_core::SUPPORTED_SIZES,
        ai_levels: coach::ai_styles::levels()
            .into_iter()
            .map(String::from)
            .collect(),
        feedback_errors: load.errors.clone(),
        feedback_warnings: load.warnings.clone(),
    }
}

#[tauri::command]
fn engine_info(state: State<'_, EngineInfoState>) -> Option<EngineInfo> {
    state.0.lock().unwrap().clone()
}

#[tauri::command]
async fn new_game(session: State<'_, Session>, options: NewGame) -> CmdResult<GameState> {
    session.new_game(options).await.map_err(err)
}

#[tauri::command]
async fn game_state(session: State<'_, Session>) -> CmdResult<Option<GameState>> {
    Ok(session.state().await.ok())
}

#[tauri::command]
async fn play(session: State<'_, Session>, x: u8, y: u8) -> CmdResult<()> {
    session.play(Point::new(x, y)).await.map_err(err)
}

#[tauri::command]
async fn pass(session: State<'_, Session>) -> CmdResult<()> {
    session.pass().await.map_err(err)
}

#[tauri::command]
async fn undo(session: State<'_, Session>) -> CmdResult<GameState> {
    session.undo().await.map_err(err)
}

#[tauri::command]
async fn resign(session: State<'_, Session>) -> CmdResult<GameState> {
    session.resign().await.map_err(err)
}

#[tauri::command]
async fn feedback_config(session: State<'_, Session>) -> CmdResult<FeedbackConfig> {
    Ok(session.feedback().await)
}

/// A shipped preset (not applied; the settings screen loads it for editing).
#[tauri::command]
fn feedback_preset(preset: Preset) -> FeedbackConfig {
    FeedbackConfig::preset(preset)
}

/// Validates, applies and saves the feedback config to `feedback.toml`.
#[tauri::command]
async fn save_feedback_config(
    app: AppHandle,
    session: State<'_, Session>,
    config: FeedbackConfig,
) -> CmdResult<FeedbackConfig> {
    let errors = config.validate();
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    let dir = app.path().app_config_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    std::fs::write(dir.join("feedback.toml"), config.to_toml()).map_err(err)?;
    session.set_feedback(config.clone()).await;
    Ok(config)
}

/// Switches to a shipped preset and saves it.
#[tauri::command]
async fn set_feedback_preset(
    app: AppHandle,
    session: State<'_, Session>,
    preset: Preset,
) -> CmdResult<FeedbackConfig> {
    save_feedback_config(app, session, FeedbackConfig::preset(preset)).await
}

/// Reads a custom cue sound (`.ogg`/`.wav`, at most 5 MB) for the UI to decode.
#[tauri::command]
fn read_sound(path: String) -> CmdResult<tauri::ipc::Response> {
    const MAX: u64 = 5 * 1024 * 1024;
    let lower = path.to_ascii_lowercase();
    if !(lower.ends_with(".ogg") || lower.ends_with(".wav")) {
        return Err("only .ogg and .wav files are supported".into());
    }
    let meta = std::fs::metadata(&path).map_err(|e| format!("{path}: {e}"))?;
    if meta.len() > MAX {
        return Err(format!("{path} is larger than 5 MB"));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(tauri::ipc::Response::new(bytes))
}

/// Resolved cue for the preview button (uses the unsaved config being edited).
#[tauri::command]
fn preview_cue(config: FeedbackConfig, grade: Grade) -> Cue {
    coach::resolve_preview(&config, grade)
}

fn load_feedback(app: &AppHandle) -> (FeedbackConfig, FeedbackLoad) {
    let path = app.path().app_config_dir().map(|d| d.join("feedback.toml"));
    let text = path
        .as_ref()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    let loaded = FeedbackConfig::load(&text);
    for w in &loaded.warnings {
        log::warn!("feedback.toml: {w}");
    }
    for e in &loaded.errors {
        log::error!("feedback.toml: {e}");
    }
    (
        loaded.config,
        FeedbackLoad {
            errors: loaded.errors,
            warnings: loaded.warnings,
        },
    )
}

fn set_engine_info(app: &AppHandle, info: EngineInfo) {
    log::info!(
        "engine status: {} {}",
        info.status,
        info.message.as_deref().unwrap_or("")
    );
    *app.state::<EngineInfoState>().0.lock().unwrap() = Some(info.clone());
    let _ = app.emit(ENGINE_EVENT, info);
}

/// Starts KataGo in the background and reports its status to the UI.
fn start_engine(app: AppHandle, session: Session) {
    tauri::async_runtime::spawn(async move {
        let dirs = paths::Dirs {
            exe_dir: std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf())),
            resource_dir: app.path().resource_dir().ok(),
            data_dir: app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| std::env::temp_dir().join("kiai")),
        };
        let cfg = match paths::katago_config(&dirs) {
            Ok(c) => c,
            Err(message) => {
                set_engine_info(
                    &app,
                    EngineInfo {
                        status: "error",
                        message: Some(message),
                    },
                );
                return;
            }
        };
        log::info!(
            "starting KataGo: {} with {}",
            cfg.binary.display(),
            cfg.model.display()
        );
        let kg = match KataGo::spawn(&cfg) {
            Ok(k) => Arc::new(k),
            Err(e) => {
                set_engine_info(
                    &app,
                    EngineInfo {
                        status: "error",
                        message: Some(e.to_string()),
                    },
                );
                return;
            }
        };
        let mut status = kg.subscribe_status();
        session.set_engine(kg.clone()).await;
        loop {
            let info = match &*status.borrow_and_update() {
                EngineStatus::Starting => EngineInfo {
                    status: "starting",
                    message: Some(
                        "Loading KataGo… (the first start tunes the GPU and can take a few minutes)"
                            .into(),
                    ),
                },
                EngineStatus::Ready => EngineInfo {
                    status: "ready",
                    message: None,
                },
                EngineStatus::Dead(tail) => EngineInfo {
                    status: "error",
                    message: Some(format!("KataGo stopped.\n{tail}")),
                },
            };
            set_engine_info(&app, info);
            if status.changed().await.is_err() {
                break;
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(EngineInfoState::default())
        .setup(|app| {
            let handle = app.handle().clone();
            let (feedback, load) = load_feedback(&handle);
            app.manage(load);
            let session = Session::new(
                Arc::new(TauriSink(handle.clone())),
                feedback,
                Timing::default(),
            );
            app.manage(session.clone());
            start_engine(handle, session);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            engine_info,
            new_game,
            game_state,
            play,
            pass,
            undo,
            resign,
            feedback_config,
            set_feedback_preset,
            feedback_preset,
            save_feedback_config,
            preview_cue,
            read_sound,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Kiai");
}
