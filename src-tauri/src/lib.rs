//! Kiai desktop app: Tauri commands and events around [`session::Session`].

mod diagnostics;
mod gpu_guard;
mod models;
mod online;
mod paths;
mod review;
mod session;
mod setup;
mod sound;

use coach::{Cue, FeedbackConfig, Grade, HeartbeatCue, Preset};
use engine::{EngineStatus, KataGo};
use go_core::Point;
use models::ModelsInfo;
use review::{Action, Reviewer, Source};
use serde::Serialize;
use session::{Event, EventSink, GameState, NewGame, Session, Timing};
use setup::{Backend, EngineSettings};
use sound::Sound;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};

/// Event name for game events (`session::Event`, tagged by `type`).
const GAME_EVENT: &str = "kiai://event";
/// Event name for engine status changes (`EngineInfo`).
const ENGINE_EVENT: &str = "kiai://engine";
/// Event name for model download progress (`DownloadProgress`).
const DOWNLOAD_EVENT: &str = "kiai://download";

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
    /// `starting` | `ready` | `error` | `setup` (no model: run the wizard)
    status: &'static str,
    message: Option<String>,
    backend: Backend,
    /// File name of the net KataGo runs with.
    model: Option<String>,
    /// Why Kiai changed the engine settings by itself.
    notice: Option<String>,
}

/// The running KataGo. Restarting bumps `generation`, so the old process's
/// status watcher stops reporting.
#[derive(Default)]
struct EngineSlot {
    generation: AtomicU64,
    current: Mutex<Option<Arc<KataGo>>>,
    /// KataGo also loads the human net: set by the first game that needs it.
    with_human: AtomicBool,
    /// See `EngineInfo::notice`; until the user applies new settings.
    notice: Mutex<Option<String>>,
    downloading: AtomicBool,
    /// Set by `cancel_download`; the running download stops.
    cancel: AtomicBool,
}

/// What the first-start wizard needs to know.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SetupInfo {
    /// No `engine.toml` yet.
    first_start: bool,
    model_installed: bool,
    backend: Backend,
    /// Backends whose KataGo build is installed.
    backends: Vec<Backend>,
    /// The computer may have frozen on the graphics card before.
    gpu_froze: bool,
    /// The nets: catalog, installed, chosen (ADR 0008).
    models: ModelsInfo,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DownloadProgress {
    received: u64,
    total: Option<u64>,
}

#[derive(Default)]
struct EngineInfoState(Mutex<Option<EngineInfo>>);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    board_sizes: [u8; 3],
    /// Selectable AI ranks, weakest first ("20k" … "9d").
    ai_levels: Vec<String>,
    /// Built-in sounds: set roles, then every library file.
    sounds: Vec<&'static str>,
    /// Roles of a sound set ("stone", "excellent" …), shown first in pickers.
    set_roles: &'static [&'static str],
    /// Per sound set: role → library file (`None`: the set is silent there).
    sound_sets: Vec<SoundSetInfo>,
    /// Problems with the user's feedback.toml (it fell back to defaults).
    feedback_errors: Vec<String>,
    feedback_warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
struct SoundSetInfo {
    id: coach::SoundSet,
    sounds: std::collections::BTreeMap<&'static str, Option<&'static str>>,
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
        sounds: coach::SET_ROLES
            .iter()
            .copied()
            .chain(coach::SOUND_LIBRARY.iter().copied())
            .collect(),
        set_roles: coach::SET_ROLES,
        sound_sets: coach::SoundSet::ALL
            .iter()
            .map(|&set| SoundSetInfo {
                id: set,
                sounds: coach::SET_ROLES
                    .iter()
                    .map(|r| (*r, set.sound(r)))
                    .collect(),
            })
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
async fn new_game(app: AppHandle, session: State<'_, Session>, options: NewGame) -> CmdResult<()> {
    if options.strength.human_profile().is_some() {
        if models::human_net(&dirs(&app)).is_none() {
            return Err("Human-like opponents need the human net. Download it first.".into());
        }
        // KataGo cannot load a net while it runs, so it restarts once. The
        // game starts right away; its queries wait for KataGo.
        let slot = app.state::<EngineSlot>();
        if !slot.with_human.swap(true, Ordering::SeqCst) {
            let _ = start_engine(app.clone(), session.inner().clone()).await;
        }
    }
    session.new_game(options).await.map(drop).map_err(err)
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

/// "Play now": ends the wait before the AI's reply.
#[tauri::command]
async fn hurry(session: State<'_, Session>) -> CmdResult<()> {
    session.hurry().await;
    Ok(())
}

/// How closely KataGo looks at every position (a preference of the UI).
#[tauri::command]
async fn set_visits(session: State<'_, Session>, visits: u32) -> CmdResult<()> {
    session.set_visits(visits).await;
    Ok(())
}

#[tauri::command]
async fn undo(session: State<'_, Session>) -> CmdResult<()> {
    session.undo().await.map(drop).map_err(err)
}

#[tauri::command]
async fn resign(session: State<'_, Session>) -> CmdResult<()> {
    session.resign().await.map(drop).map_err(err)
}

#[tauri::command]
async fn feedback_config(session: State<'_, Session>) -> CmdResult<FeedbackConfig> {
    Ok(session.feedback().await)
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
    // Sound set, volume and pacing are a taste, not part of a preset.
    let old = session.feedback().await;
    let config = FeedbackConfig {
        sound_set: old.sound_set,
        master_volume: old.master_volume,
        mute: old.mute,
        thinking: old.thinking,
        ..FeedbackConfig::preset(preset)
    };
    save_feedback_config(app, session, config).await
}

/// Plays a resolved cue. `vary` (0 to 1): random variation, for the stone.
#[tauri::command]
fn play_cue(sound: State<'_, Sound>, cue: Cue, vary: f32) {
    sound.play(cue, vary);
}

/// Starts, retunes or stops (`null`) the background heartbeat.
#[tauri::command]
fn set_heartbeat(sound: State<'_, Sound>, cue: Option<HeartbeatCue>) {
    sound.heartbeat(cue);
}

/// Resolved cue for the preview button (uses the unsaved config being edited).
#[tauri::command]
fn preview_cue(config: FeedbackConfig, grade: Grade) -> Cue {
    coach::resolve_preview(&config, grade)
}

// -------------------------------------------------------- diagnostics

/// Plays a sound whatever the settings are, or says why it cannot.
#[tauri::command]
async fn test_sound(app: AppHandle) -> CmdResult<()> {
    tauri::async_runtime::spawn_blocking(move || app.state::<Sound>().test())
        .await
        .map_err(err)?
}

/// The state of everything that depends on the computer, without private
/// data, for a bug report.
#[tauri::command]
async fn diagnostics(
    app: AppHandle,
    session: State<'_, Session>,
) -> CmdResult<diagnostics::Report> {
    let unknown = || "unknown".to_string();
    let kiai = vec![
        (
            "Version",
            format!("{} ({})", env!("CARGO_PKG_VERSION"), diagnostics::package()),
        ),
        ("System", diagnostics::system()),
        (
            "Web view",
            tauri::webview_version().unwrap_or_else(|_| unknown()),
        ),
    ];

    let feedback = session.feedback().await;
    let state = app.state::<Sound>().state();
    let mut sound = vec![
        (
            "Device",
            state.device.unwrap_or_else(|| "not used yet".into()),
        ),
        (
            "Volume",
            match feedback.mute {
                true => "muted".into(),
                false => format!("{:.0} %", feedback.master_volume * 100.0),
            },
        ),
    ];
    sound.extend(state.last_error.map(|e| ("Last problem", e)));

    let version = {
        let slot = app.state::<EngineSlot>();
        let kg = slot.current.lock().unwrap();
        kg.as_ref().and_then(|k| k.version().map(str::to_string))
    };
    let mut katago = vec![("Version", version.unwrap_or_else(unknown))];
    let info = app.state::<EngineInfoState>().0.lock().unwrap().clone();
    match info {
        Some(i) => {
            let backend = match i.backend {
                Backend::Gpu => "Graphics card",
                Backend::Cpu => "Processor",
            };
            katago.push(("Computes on", backend.into()));
            katago.push(("Net", i.model.unwrap_or_else(|| "none".into())));
            katago.push(("Status", i.status.into()));
            katago.extend(i.message.map(|m| ("Message", m)));
            katago.extend(i.notice.map(|n| ("Note", n)));
        }
        None => katago.push(("Status", "not started".into())),
    }

    let mut problems: Vec<_> = diagnostics::problems()
        .into_iter()
        .map(|p| ("", p))
        .collect();
    if problems.is_empty() {
        problems.push(("", "none".into()));
    }
    let private = diagnostics::Private::of_this_user(app.path().home_dir().ok());
    Ok(diagnostics::Report::new(
        &private,
        [
            ("Kiai", kiai),
            ("Sound", sound),
            ("KataGo", katago),
            ("Problems since the start", problems),
        ],
    ))
}

// ------------------------------------------------------------- review

/// What to review.
#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Record {
    /// The first game of an SGF file.
    File { path: String },
    /// SGF text, e.g. pasted from another program.
    Text { text: String },
    /// An empty board.
    New { size: u8, komi: f32 },
    /// A copy that starts with the position on the screen.
    Here,
}

// The new state always arrives as a `review` event.

#[tauri::command]
async fn review_open(reviewer: State<'_, Reviewer>, record: Record) -> CmdResult<()> {
    match record {
        Record::File { path } => reviewer.open_file(&path).await,
        Record::Text { text } => reviewer.open_text(&text).await,
        Record::New { size, komi } => reviewer.new_record(size, komi).await,
        Record::Here => reviewer.start_here().await,
    }
    .map_err(err)
}

/// Shows the review of the game on the play screen, or the opened record.
#[tauri::command]
async fn review_show(reviewer: State<'_, Reviewer>, source: Source) -> CmdResult<()> {
    reviewer.show(source).await.map_err(err)
}

/// Shows another game of the opened file.
#[tauri::command]
async fn review_show_game(reviewer: State<'_, Reviewer>, index: usize) -> CmdResult<()> {
    reviewer.show_game(index).await.map_err(err)
}

/// Everything the user does in a review: moving on, playing, editing, undo.
#[tauri::command]
async fn review_act(reviewer: State<'_, Reviewer>, action: Action) -> CmdResult<()> {
    reviewer.act(action).await.map_err(err)
}

/// The SGF text of a variation, for the clipboard.
#[tauri::command]
async fn review_copy(reviewer: State<'_, Reviewer>, node: usize) -> CmdResult<String> {
    reviewer.copy(node).await.map_err(err)
}

#[tauri::command]
async fn review_save(reviewer: State<'_, Reviewer>, path: String) -> CmdResult<()> {
    reviewer.save(&path).await.map_err(err)
}

/// Invites friends to the shown review and returns the code for them.
#[tauri::command]
async fn review_share(reviewer: State<'_, Reviewer>, name: String) -> CmdResult<String> {
    let network = net::Network::Internet;
    reviewer.share(&name, network).await.map_err(err)
}

/// Joins a friend's review.
#[tauri::command]
async fn review_join(reviewer: State<'_, Reviewer>, code: String, name: String) -> CmdResult<()> {
    let network = net::Network::Internet;
    reviewer.join(&code, &name, network).await.map_err(err)
}

/// Ends the shared review (host) or leaves it (guest).
#[tauri::command]
async fn review_leave(reviewer: State<'_, Reviewer>) -> CmdResult<()> {
    reviewer.leave().await.map_err(err)
}

/// Tries something alone, or comes back to the others.
#[tauri::command]
async fn review_alone(reviewer: State<'_, Reviewer>, on: bool, share_line: bool) -> CmdResult<()> {
    reviewer.alone(on, share_line).await.map_err(err)
}

/// The host shows or hides KataGo's opinion for everybody.
#[tauri::command]
async fn review_show_analysis(reviewer: State<'_, Reviewer>, on: bool) -> CmdResult<()> {
    reviewer.show_analysis(on).await.map_err(err)
}

fn dirs(app: &AppHandle) -> paths::Dirs {
    paths::Dirs {
        exe_dir: std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf())),
        resource_dir: app.path().resource_dir().ok(),
        data_dir: app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| std::env::temp_dir().join("kiai")),
    }
}

fn config_dir(app: &AppHandle) -> CmdResult<std::path::PathBuf> {
    app.path().app_config_dir().map_err(err)
}

/// Engine settings, or what the wizard offers on first start.
fn engine_settings(app: &AppHandle) -> (EngineSettings, bool) {
    match config_dir(app).ok().and_then(|d| setup::load_settings(&d)) {
        Some(s) => (s, false),
        None => (
            EngineSettings::first_start(&paths::available_backends(&dirs(app))),
            true,
        ),
    }
}

#[tauri::command]
fn setup_info(app: AppHandle) -> SetupInfo {
    let d = dirs(&app);
    let (settings, first_start) = engine_settings(&app);
    let models = models::info(&d, settings.model.as_deref());
    SetupInfo {
        first_start,
        model_installed: models.active.is_some(),
        backend: settings.backend,
        backends: paths::available_backends(&d),
        gpu_froze: settings.gpu_froze,
        models,
    }
}

fn models_info(app: &AppHandle) -> ModelsInfo {
    models::info(&dirs(app), engine_settings(app).0.model.as_deref())
}

/// Downloads catalog net `id` (default: the standard net), with progress
/// on `kiai://download`. Choosing it is a separate step
/// (`apply_engine_settings`). The human net is loaded by the first game that
/// needs it.
#[tauri::command]
async fn download_model(
    app: AppHandle,
    slot: State<'_, EngineSlot>,
    id: Option<String>,
) -> CmdResult<ModelsInfo> {
    let id = id.unwrap_or_else(|| models::DEFAULT_ID.to_string());
    let src = models::source(&id).ok_or_else(|| format!("unknown net {id}"))?;
    if slot.downloading.swap(true, Ordering::SeqCst) {
        return Err("a download is already running".into());
    }
    slot.cancel.store(false, Ordering::SeqCst);
    let dir = models::user_dir(&dirs(&app));
    let mut last = 0u64;
    let result = setup::download(&src, &dir, &slot.cancel, |received, total| {
        // About 200 updates for the whole file, not one per chunk.
        let step = total.map_or(1 << 20, |t| (t / 200).max(1));
        if received - last >= step || Some(received) == total {
            last = received;
            let _ = app.emit(DOWNLOAD_EVENT, DownloadProgress { received, total });
        }
    })
    .await;
    slot.downloading.store(false, Ordering::SeqCst);
    let path = result?;
    log::info!("downloaded model to {}", path.display());
    Ok(models_info(&app))
}

/// On first start KataGo waits for the choice in the wizard: starting it on
/// the graphics card can freeze the computer.
fn start_unless_first_start(app: &AppHandle, session: &Session) {
    if !engine_settings(app).1 {
        drop(start_engine(app.clone(), session.clone()));
    }
}

/// Stops a running download.
#[tauri::command]
fn cancel_download(slot: State<'_, EngineSlot>) {
    slot.cancel.store(true, Ordering::SeqCst);
}

/// Copies a net file the user picked into the app's nets.
#[tauri::command]
fn add_model(app: AppHandle, path: String) -> CmdResult<ModelsInfo> {
    let d = dirs(&app);
    let file = models::add(&d, std::path::Path::new(&path))?;
    log::info!("added net {file}");
    Ok(models_info(&app))
}

/// Deletes a downloaded or added net. If KataGo runs with it, the choice
/// goes back to the default and KataGo restarts.
#[tauri::command]
fn remove_model(
    app: AppHandle,
    session: State<'_, Session>,
    file: String,
) -> CmdResult<ModelsInfo> {
    let d = dirs(&app);
    let (mut settings, first_start) = engine_settings(&app);
    let was_active = models::info(&d, settings.model.as_deref())
        .active
        .as_deref()
        == Some(&file);
    models::remove(&d, &file)?;
    // KataGo runs with the human net and it is gone: restart without it.
    let human_gone = models::human_net(&d).is_none()
        && app
            .state::<EngineSlot>()
            .with_human
            .swap(false, Ordering::SeqCst);
    log::info!("removed net {file}");
    if settings.model.as_deref() == Some(file.as_str()) {
        settings.model = None;
        if !first_start {
            setup::save_settings(&config_dir(&app)?, &settings)?;
        }
    }
    if was_active || human_gone {
        start_unless_first_start(&app, session.inner());
    }
    Ok(models_info(&app))
}

/// Saves the backend choice (ends the first start) and restarts KataGo.
#[tauri::command]
fn apply_engine_settings(
    app: AppHandle,
    session: State<'_, Session>,
    mut settings: EngineSettings,
) -> CmdResult<()> {
    settings.gpu_froze = engine_settings(&app).0.gpu_froze;
    setup::save_settings(&config_dir(&app)?, &settings)?;
    // The user has decided, also if it is the graphics card again.
    gpu_guard::forget(&dirs(&app).data_dir);
    *app.state::<EngineSlot>().notice.lock().unwrap() = None;
    drop(start_engine(app, session.inner().clone()));
    Ok(())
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

/// The last start on the graphics card never came to an end, probably because
/// the computer froze: use the processor from now on (ADR 0014). An error if
/// that is not possible; KataGo then waits for the user.
fn leave_gpu(app: &AppHandle, settings: EngineSettings) -> Result<EngineSettings, String> {
    const WHAT: &str = "Last time, Kiai did not get past starting KataGo on the graphics card. \
         The computer may have frozen.";
    let d = dirs(app);
    let light = models::light(&d);
    let net = if light.is_some() {
        " with the Light net"
    } else {
        ""
    };
    let new = settings
        .after_freeze(&paths::available_backends(&d), light)
        .ok_or_else(|| {
            format!(
                "{WHAT} KataGo was not started. \
                 To try again, choose Restart in the engine settings."
            )
        })?;
    config_dir(app)
        .and_then(|c| setup::save_settings(&c, &new))
        .map_err(|e| format!("{WHAT} KataGo was not started. {e}"))?;
    gpu_guard::forget(&d.data_dir);
    *app.state::<EngineSlot>().notice.lock().unwrap() =
        Some(format!("{WHAT} KataGo now runs on the processor{net}."));
    Ok(new)
}

/// Kiai closes. KataGo ends first, so that a freeze until then still counts.
fn stop_engine(app: &AppHandle) {
    let slot = app.state::<EngineSlot>();
    slot.generation.fetch_add(1, Ordering::SeqCst);
    if let Some(kg) = slot.current.lock().unwrap().take() {
        kg.shutdown();
        let since = std::time::Instant::now();
        while !matches!(kg.status(), EngineStatus::Dead(_)) {
            if since.elapsed() > std::time::Duration::from_secs(3) {
                log::warn!("KataGo does not stop");
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    gpu_guard::remove_own(&dirs(app).data_dir);
}

/// (Re)starts KataGo with the saved backend and reports its status. The
/// receiver resolves once the session uses the new process, or fails if it
/// could not start.
fn start_engine(app: AppHandle, session: Session) -> tokio::sync::oneshot::Receiver<()> {
    let (installed, wait) = tokio::sync::oneshot::channel();
    let slot = app.state::<EngineSlot>();
    let generation = slot.generation.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(old) = slot.current.lock().unwrap().take() {
        old.shutdown();
    }
    tauri::async_runtime::spawn(async move {
        let data_dir = dirs(&app).data_dir;
        let mut settings = engine_settings(&app).0;
        let mut refused = None;
        if settings.backend == Backend::Gpu && gpu_guard::froze(&data_dir) {
            log::warn!("the last start on the graphics card did not end");
            match leave_gpu(&app, settings.clone()) {
                Ok(s) => settings = s,
                Err(e) => refused = Some(e),
            }
        }
        let backend = settings.backend;
        let with_human = app.state::<EngineSlot>().with_human.load(Ordering::SeqCst);
        let model = models::resolve(&dirs(&app), settings.model.as_deref())
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let current = |app: &AppHandle| {
            app.state::<EngineSlot>().generation.load(Ordering::SeqCst) == generation
        };
        let report = |app: &AppHandle, status: &'static str, message: Option<String>| {
            if current(app) {
                set_engine_info(
                    app,
                    EngineInfo {
                        status,
                        message,
                        backend,
                        model: model.clone(),
                        notice: app.state::<EngineSlot>().notice.lock().unwrap().clone(),
                    },
                );
            }
        };
        if refused.is_some() {
            report(&app, "error", refused);
            return;
        }
        let cfg =
            match paths::katago_config(&dirs(&app), backend, settings.model.as_deref(), with_human)
            {
                Ok(c) => c,
                Err(e @ paths::ConfigError::NoModel) => {
                    report(&app, "setup", Some(e.to_string()));
                    return;
                }
                Err(e) => {
                    report(&app, "error", Some(e.to_string()));
                    return;
                }
            };
        log::info!(
            "starting KataGo ({backend:?}): {} with {}",
            cfg.binary.display(),
            cfg.model.display()
        );
        let mut marker = None;
        if backend == Backend::Gpu {
            match gpu_guard::mark(&data_dir) {
                Ok(m) => marker = Some(m),
                Err(e) => log::warn!("a freeze would go unnoticed: {e}"),
            }
        }
        let kg = match KataGo::spawn(&cfg) {
            Ok(k) => Arc::new(k),
            Err(e) => {
                report(&app, "error", Some(e.to_string()));
                return;
            }
        };
        if !current(&app) {
            kg.shutdown(); // superseded while starting
            return;
        }
        *app.state::<EngineSlot>().current.lock().unwrap() = Some(kg.clone());
        let mut status = kg.subscribe_status();
        session.set_engine(kg.clone()).await;
        let _ = installed.send(());
        let starting = match backend {
            Backend::Gpu => {
                "Loading KataGo… (the first start tunes the GPU and can take a few minutes)"
            }
            Backend::Cpu => "Loading KataGo (CPU)…",
        };
        loop {
            let (state, message) = match &*status.borrow_and_update() {
                EngineStatus::Starting => ("starting", Some(starting.to_string())),
                EngineStatus::Ready => ("ready", None),
                EngineStatus::Dead(tail) => ("error", Some(format!("KataGo stopped.\n{tail}"))),
            };
            if state != "starting" {
                marker = None; // loaded or ended: no freeze
            }
            if !current(&app) && marker.is_none() {
                break;
            }
            report(&app, state, message);
            if status.changed().await.is_err() {
                break;
            }
        }
    });
    wait
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    diagnostics::start_log();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(EngineInfoState::default())
        .manage(EngineSlot::default())
        .manage(online::OnlineSlot::default())
        .setup(|app| {
            let handle = app.handle().clone();
            let sink = TauriSink(handle.clone());
            app.manage(Sound::start(move |message| {
                sink.emit(Event::Error { message });
            }));
            let (feedback, load) = load_feedback(&handle);
            app.manage(load);
            let session = Session::new(
                Arc::new(TauriSink(handle.clone())),
                feedback,
                Timing::default(),
            );
            app.manage(session.clone());
            app.manage(Reviewer::new(session.clone()));
            start_unless_first_start(&handle, &session);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app_info,
            engine_info,
            new_game,
            game_state,
            play,
            pass,
            hurry,
            set_visits,
            undo,
            resign,
            feedback_config,
            set_feedback_preset,
            save_feedback_config,
            preview_cue,
            diagnostics,
            test_sound,
            play_cue,
            set_heartbeat,
            setup_info,
            download_model,
            cancel_download,
            add_model,
            remove_model,
            apply_engine_settings,
            review_open,
            review_show,
            review_show_game,
            review_act,
            review_copy,
            review_save,
            review_share,
            review_join,
            review_leave,
            review_alone,
            review_show_analysis,
            online::online_invite,
            online::online_cancel,
            online::online_join,
            online::online_accept,
        ])
        .build(tauri::generate_context!())
        .expect("error while running Kiai")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                stop_engine(app);
            }
        });
}
