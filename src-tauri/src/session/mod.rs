//! A game against KataGo with live per-move feedback.
//!
//! Framework-independent: events go to an [`EventSink`] (Tauri in the app,
//! a Vec in tests). Locks are never held across engine awaits; every engine
//! result is checked against a generation counter so results that arrive
//! after an undo or a new game are dropped.
//!
//! In an online game (ADR 0007) a friend plays the other color over a
//! [`net::Link`]; KataGo then only rates the human's moves and counts.

use coach::ai_styles::{self, AiStrength};
use coach::{Cue, FeedbackConfig, FireOn, HeartbeatCue, Mode, MoveRating};
use engine::{Engine, Query, Response};
use go_core::{Board, Color, Game, GameResult, IllegalMove, Move, Point, from_gtp, to_gtp};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, oneshot};

mod background;
mod online;
mod snapshot;
#[cfg(test)]
mod tests;
mod turn;

use online::Online;
use snapshot::snapshot;

/// Options for a new game.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewGame {
    pub size: u8,
    pub komi: f32,
    /// Color the human plays.
    pub human: Color,
    /// KataGo visits per analysis = analysis quality (and the strength of
    /// the full-strength AI).
    pub visits: u32,
    /// How the AI chooses its moves.
    pub strength: AiStrength,
    /// Fixed handicap stones for Black (0 or 2–9); White then moves first.
    pub handicap: u8,
    /// Longest time the AI waits before a difficult move, in seconds
    /// (0 = it answers at once).
    pub thinking_secs: u32,
}

impl Default for NewGame {
    fn default() -> Self {
        NewGame {
            size: 9,
            komi: 7.0,
            human: Color::Black,
            visits: 200,
            strength: AiStrength::Full,
            handicap: 0,
            thinking_secs: 0,
        }
    }
}

/// A rated human move, as shown in the UI.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RatedMove {
    /// 1-based move number.
    pub move_number: usize,
    pub point: Option<Point>,
    pub rating: MoveRating,
    /// `None` when the grade is below `min_grade` or feedback is off.
    pub cue: Option<Cue>,
    /// Teaching mode took the move back.
    pub undone: bool,
}

/// Full game state for rendering.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    pub size: u8,
    pub komi: f32,
    /// `stones[y][x]`
    pub stones: Vec<Vec<Option<Color>>>,
    pub to_move: Color,
    pub human: Color,
    /// Name of the AI opponent, e.g. "Human-like 5k".
    pub opponent: String,
    pub move_number: usize,
    pub last_move: Option<Point>,
    pub last_was_pass: bool,
    pub captures_black: usize,
    pub captures_white: usize,
    pub result: Option<GameResult>,
    /// KataGo is thinking (rating and/or AI move).
    pub thinking: bool,
    /// The AI takes its time and can be told to play now.
    pub can_hurry: bool,
    /// Ratings of the human's last moves whose stones are still on the board,
    /// oldest first: at most one per point.
    pub ratings: Vec<RatedMove>,
    /// Human's winrate after the last rated move.
    pub winrate: Option<f64>,
    /// Human's score lead after the last rated move.
    pub score_lead: Option<f64>,
    /// The human's current position has one clearly best move (known once
    /// the background analysis is done).
    pub urgent: bool,
    /// Background heartbeat loop; `None` = off.
    pub heartbeat: Option<HeartbeatCue>,
    /// Played by the UI when `move_number` grows and the move was not a pass.
    pub stone_sound: Option<Cue>,
    /// Played after the stone when the last move captured.
    pub capture_sound: Option<Cue>,
    /// Empty points the human may not play because of ko.
    pub ko: Vec<Point>,
    /// KataGo is counting a game that ended by two passes.
    pub counting: bool,
    /// After the count: ownership per point (row-major, +1 = Black).
    pub ownership: Option<Vec<f64>>,
    /// After the count: stones KataGo judged dead (removed for the score).
    pub dead: Vec<Point>,
    /// Set in a game against a friend over the internet.
    pub online: Option<OnlineInfo>,
}

/// An online game as the UI sees it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineInfo {
    /// This app created the invitation (and counts the game).
    pub host: bool,
    /// Both players agreed to live feedback.
    pub feedback: bool,
    /// The connection to the friend is up.
    pub connected: bool,
}

/// Events sent to the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Event {
    State(Box<GameState>),
    /// A human move was rated: play the cue.
    MoveRated(Box<RatedMove>),
    /// The human's position is urgent: play the cue before they move.
    #[serde(rename_all = "camelCase")]
    Urgent {
        move_number: usize,
        cue: Cue,
    },
    /// The review changed (navigation, new analysis, new variation).
    Review(Box<crate::review::ReviewState>),
    /// Something went wrong that the user should see.
    Error {
        message: String,
    },
}

pub trait EventSink: Send + Sync + 'static {
    fn emit(&self, event: Event);
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SessionError {
    #[error("no game in progress")]
    NoGame,
    #[error("it is not your turn")]
    NotYourTurn,
    #[error("KataGo is still thinking")]
    Busy,
    #[error("not possible in an online game")]
    Online,
    #[error("the connection to your friend is lost")]
    Disconnected,
    #[error(transparent)]
    Game(#[from] go_core::GameError),
    #[error("{0}")]
    Engine(String),
}

/// See [`Session::current_game`].
pub(crate) struct CurrentGame {
    pub id: u64,
    pub game: Game,
    pub human: Color,
    pub opponent: String,
}

struct Inner {
    game: Option<Game>,
    /// Counts the games played, so a review knows whether it is still about
    /// this one.
    game_id: u64,
    opts: NewGame,
    feedback: FeedbackConfig,
    /// Bumped by every action that invalidates running analyses.
    generation: u64,
    thinking: bool,
    query_seq: u64,
    running_query: Option<String>,
    /// Ends the wait before the AI's reply. Sending = play now; dropping it
    /// (undo, resign, new game) wakes the turn, which then sees that it is
    /// superseded.
    hurry: Option<oneshot::Sender<()>>,
    ratings: Vec<RatedMove>,
    /// Background analysis of the position the human has to move in.
    ponder: Option<Ponder>,
    /// Seeds the weakened AI's move sampling.
    rng: ai_styles::Rng,
    /// Final count of a game that ended by two passes.
    count: Option<Count>,
    /// The game is against a friend over the internet.
    online: Option<Online>,
    online_seq: u64,
}

/// KataGo's count of a finished game.
enum Count {
    Running,
    Done {
        ownership: Vec<f64>,
        dead: Vec<Point>,
    },
}

/// Background analysis of the human's position. Its result drives the
/// urgent cue and is reused as the "before" analysis of the next rating.
struct Ponder {
    query_id: String,
    /// Final result, once KataGo is done.
    result: Option<Response>,
}

/// Timing knobs (shortened in tests).
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Minimum pause before the AI's stone appears, so the move feels deliberate.
    pub ai_delay: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            ai_delay: Duration::from_millis(350),
        }
    }
}

#[derive(Clone)]
pub struct Session {
    inner: Arc<Mutex<Inner>>,
    engine: Arc<Mutex<Option<Arc<dyn Engine>>>>,
    sink: Arc<dyn EventSink>,
    timing: Timing,
}

impl Session {
    pub fn new(sink: Arc<dyn EventSink>, feedback: FeedbackConfig, timing: Timing) -> Self {
        Session {
            inner: Arc::new(Mutex::new(Inner {
                game: None,
                game_id: 0,
                opts: NewGame::default(),
                feedback,
                generation: 0,
                thinking: false,
                query_seq: 0,
                running_query: None,
                hurry: None,
                ratings: Vec::new(),
                ponder: None,
                count: None,
                online: None,
                online_seq: 0,
                rng: ai_styles::Rng::new(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos() as u64),
                ),
            })),
            engine: Arc::new(Mutex::new(None)),
            sink,
            timing,
        }
    }

    /// Installs (or replaces) the analysis engine.
    pub async fn set_engine(&self, engine: Arc<dyn Engine>) {
        *self.engine.lock().await = Some(engine);
    }

    pub async fn feedback(&self) -> FeedbackConfig {
        self.inner.lock().await.feedback.clone()
    }

    /// Replaces the feedback config and re-emits the state, so the
    /// heartbeat and urgency follow the new settings at once.
    pub async fn set_feedback(&self, cfg: FeedbackConfig) {
        let mut inner = self.inner.lock().await;
        inner.feedback = cfg;
        let state = snapshot(&inner);
        drop(inner);
        if let Some(s) = state {
            self.sink.emit(Event::State(Box::new(s)));
        }
    }

    pub(crate) async fn game_id(&self) -> u64 {
        self.inner.lock().await.game_id
    }

    /// The game with what a review needs to know about it.
    pub(crate) async fn current_game(&self) -> Option<CurrentGame> {
        let inner = self.inner.lock().await;
        Some(CurrentGame {
            id: inner.game_id,
            game: inner.game.clone()?,
            human: inner.opts.human,
            opponent: match inner.online {
                Some(_) => "Friend".into(),
                None => inner.opts.strength.to_string(),
            },
        })
    }

    pub(crate) fn sink(&self) -> Arc<dyn EventSink> {
        self.sink.clone()
    }

    pub(crate) async fn engine(&self) -> Result<Arc<dyn Engine>, SessionError> {
        self.engine
            .lock()
            .await
            .clone()
            .ok_or_else(|| SessionError::Engine("KataGo is not available".into()))
    }

    /// Current state (also emitted after every change).
    pub async fn state(&self) -> Result<GameState, SessionError> {
        let inner = self.inner.lock().await;
        snapshot(&inner).ok_or(SessionError::NoGame)
    }

    pub async fn new_game(&self, opts: NewGame) -> Result<GameState, SessionError> {
        let game = Game::with_handicap(opts.size, opts.komi, usize::from(opts.handicap))?;
        let ai_first;
        let generation;
        let state = {
            let mut inner = self.inner.lock().await;
            self.cancel_running(&mut inner).await;
            inner.generation += 1;
            generation = inner.generation;
            inner.game = Some(game);
            inner.game_id += 1;
            inner.opts = opts.clone();
            inner.ratings.clear();
            inner.count = None;
            inner.online = None;
            ai_first = game_to_move(&inner) != opts.human;
            inner.thinking = ai_first;
            snapshot(&inner).expect("game set")
        };
        self.sink.emit(Event::State(Box::new(state.clone())));
        if ai_first {
            self.spawn_ai_turn(generation, None);
        } else {
            self.spawn_ponder(generation);
        }
        Ok(state)
    }

    /// The human plays a stone.
    pub async fn play(&self, p: Point) -> Result<(), SessionError> {
        self.human_move(Move::Play { point: p }).await
    }

    /// The human passes.
    pub async fn pass(&self) -> Result<(), SessionError> {
        self.human_move(Move::Pass).await
    }

    async fn human_move(&self, mv: Move) -> Result<(), SessionError> {
        let generation;
        let before;
        {
            let mut inner = self.inner.lock().await;
            let human = inner.opts.human;
            let thinking = inner.thinking;
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            if game.is_over() {
                return Err(go_core::GameError::GameOver.into());
            }
            if game.to_move() != human {
                return Err(SessionError::NotYourTurn);
            }
            if thinking {
                return Err(SessionError::Busy);
            }
            if inner.online.as_ref().is_some_and(|o| !o.connected) {
                return Err(SessionError::Disconnected);
            }
            let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
            match mv {
                Move::Play { point } => {
                    game.play(point)?;
                }
                Move::Pass => game.pass()?,
            }
            let over = game.is_over();
            let n = game.move_count();
            Self::send_online(&inner, net::Msg::Move { number: n, mv });
            before = match inner.ponder.take() {
                Some(Ponder {
                    result: Some(r), ..
                }) if r.turn_number + 1 == n => Some(r),
                Some(p) => {
                    self.terminate(&p.query_id).await;
                    None
                }
                None => None,
            };
            inner.generation += 1;
            let online = inner.online.as_ref().map(|o| (o.host, o.feedback));
            inner.thinking = !over && online.is_none();
            if over {
                inner.count = Some(Count::Running);
            }
            let state = snapshot(&inner).expect("game");
            self.sink.emit(Event::State(Box::new(state)));
            generation = inner.generation;
            match online {
                // The friend replies; KataGo only rates (if agreed) and the
                // host counts.
                Some((host, feedback)) => {
                    if over && host {
                        self.spawn_count(generation);
                    }
                    if feedback {
                        self.spawn_ai_turn(generation, Some((mv, before, n)));
                    }
                    return Ok(());
                }
                None if over => {
                    self.spawn_count(generation);
                    return Ok(());
                }
                None => {}
            }
            self.spawn_ai_turn(generation, Some((mv, before, n)));
        }
        Ok(())
    }

    /// Takes back the human's last move and the AI's reply to it. Undoes
    /// only the resignation if the game ended by resignation.
    pub async fn undo(&self) -> Result<GameState, SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.online.is_some() {
            return Err(SessionError::Online);
        }
        self.cancel_running(&mut inner).await;
        inner.generation += 1;
        let generation = inner.generation;
        let human = inner.opts.human;
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        if matches!(game.result(), Some(GameResult::Resign { .. })) {
            game.undo();
        } else {
            while matches!(game.last_move(), Some((c, _)) if c != human) {
                game.undo();
            }
            game.undo();
        }
        let n = game.move_count();
        let ai_to_move = !game.is_over() && game.to_move() != human;
        inner.thinking = ai_to_move;
        inner.count = None;
        inner.ratings.retain(|r| r.move_number <= n);
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state.clone())));
        if ai_to_move {
            self.spawn_ai_turn(generation, None);
        } else if state.result.is_none() {
            self.spawn_ponder(generation);
        }
        Ok(state)
    }

    pub async fn resign(&self) -> Result<GameState, SessionError> {
        let mut inner = self.inner.lock().await;
        self.cancel_running(&mut inner).await;
        inner.generation += 1;
        inner.thinking = false;
        let human = inner.opts.human;
        inner
            .game
            .as_mut()
            .ok_or(SessionError::NoGame)?
            .resign(human)?;
        Self::send_online(&inner, net::Msg::Resign { color: human });
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state.clone())));
        Ok(state)
    }

    /// "Play now": the AI answers as soon as KataGo is done.
    pub async fn hurry(&self) {
        let mut inner = self.inner.lock().await;
        let Some(tx) = inner.hurry.take() else {
            return;
        };
        let _ = tx.send(());
        let state = snapshot(&inner);
        drop(inner);
        if let Some(s) = state {
            self.sink.emit(Event::State(Box::new(s)));
        }
    }

    async fn cancel_running(&self, inner: &mut Inner) {
        inner.hurry = None;
        if let Some(id) = inner.running_query.take() {
            self.terminate(&id).await;
        }
        if let Some(p) = inner.ponder.take()
            && p.result.is_none()
        {
            self.terminate(&p.query_id).await;
        }
    }

    async fn terminate(&self, id: &str) {
        if let Ok(e) = self.engine().await {
            e.terminate(id);
        }
    }

    /// Stores `r` (replacing an earlier rating of the same move) and emits
    /// the new state, preceded by `MoveRated` when `announce` is set.
    /// Returns `false` if the turn was superseded.
    async fn publish_rating(&self, generation: u64, r: &RatedMove, announce: bool) -> bool {
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return false;
        }
        match inner
            .ratings
            .iter_mut()
            .find(|old| old.move_number == r.move_number)
        {
            Some(old) => {
                let cue = old.cue.take();
                *old = r.clone();
                old.cue = cue; // keep the cue that was played
            }
            None => inner.ratings.push(r.clone()),
        }
        let state = snapshot(&inner).expect("game");
        drop(inner);
        if announce {
            self.sink.emit(Event::MoveRated(Box::new(r.clone())));
        }
        self.sink.emit(Event::State(Box::new(state)));
        true
    }
}

fn game_to_move(inner: &Inner) -> Color {
    inner.game.as_ref().map_or(Color::Black, Game::to_move)
}
