//! A game with live per-move feedback, against KataGo or a friend.
//!
//! Framework-independent: events go to an [`EventSink`] (Tauri in the app,
//! a Vec in tests). Every change of the position ends in [`Session::go_on`],
//! and every position is analysed once (`analysis.rs`). Locks are never held
//! across engine awaits; results are checked against a generation counter,
//! so those that arrive after an undo or a new game are dropped.

use coach::ai_styles::{self, AiStrength};
use coach::{Cue, FeedbackConfig, HeartbeatCue, Mode, MoveRating};
use engine::{Engine, Query, Response};
use go_core::{Board, Color, Game, GameResult, IllegalMove, Move, Point, from_gtp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{Mutex, Notify, oneshot};
use tokio::time::Instant;

mod analysis;
mod online;
mod snapshot;
#[cfg(test)]
mod tests;
mod turn;

use online::Online;
pub use online::{GameSetup, Invite, Msg, Offer};
use snapshot::snapshot;

/// Options for a new game.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewGame {
    pub size: u8,
    pub komi: f32,
    /// Color the human plays.
    pub human: Color,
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
    /// Finished analyses by number of moves.
    pub analyses: BTreeMap<usize, Analysis>,
    /// Positions whose analysis is under way.
    pub pending: BTreeSet<usize>,
}

/// KataGo's opinion of a position, and how closely it was asked to look.
#[derive(Debug, Clone)]
pub(crate) struct Analysis {
    pub result: Response,
    pub visits: u32,
}

struct Inner {
    game: Option<Game>,
    /// Counts the games played, so that a review or a friend's message
    /// still about an earlier one can be told apart.
    game_id: u64,
    opts: NewGame,
    /// KataGo visits per position = analysis quality (and the strength of
    /// the full-strength AI).
    visits: u32,
    feedback: FeedbackConfig,
    /// Bumped when the game does not simply go on (undo, resignation, new
    /// game): whatever is still running is about something else then.
    generation: u64,
    /// The AI is about to reply.
    thinking: bool,
    query_seq: u64,
    /// Running queries, with the position each is about.
    running: BTreeMap<String, Option<usize>>,
    /// By number of moves. May be partial results.
    analyses: BTreeMap<usize, Analysis>,
    /// Why the last analysis did not work.
    failed: Option<SessionError>,
    /// Ends the wait before the AI's reply. Sending = play now; dropping it
    /// (undo, resign, new game) wakes the turn, which then sees that it is
    /// superseded.
    hurry: Option<oneshot::Sender<()>>,
    /// Seeds the weakened AI's move sampling.
    rng: ai_styles::Rng,
    /// Final count of a game that ended by two passes.
    count: Option<Count>,
    /// The game is against a friend over the internet.
    online: Option<Online>,
}

/// KataGo's count of a finished game.
enum Count {
    Running,
    Done {
        ownership: Vec<f64>,
        dead: Vec<Point>,
    },
}

/// Timing knobs (shortened in tests).
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// Minimum pause before the AI's stone appears, so the move feels deliberate.
    pub ai_delay: Duration,
    /// How long the feedback waits for KataGo's final word before it goes
    /// with a first guess.
    pub first_guess: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Timing {
            ai_delay: Duration::from_millis(350),
            first_guess: Duration::from_millis(1500),
        }
    }
}

#[derive(Clone)]
pub struct Session {
    inner: Arc<Mutex<Inner>>,
    engine: Arc<Mutex<Option<Arc<dyn Engine>>>>,
    /// Rings when an analysis has made progress.
    news: Arc<Notify>,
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
                visits: 200,
                feedback,
                generation: 0,
                thinking: false,
                query_seq: 0,
                running: BTreeMap::new(),
                analyses: BTreeMap::new(),
                failed: None,
                hurry: None,
                count: None,
                online: None,
                rng: ai_styles::Rng::new(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_nanos() as u64),
                ),
            })),
            engine: Arc::new(Mutex::new(None)),
            news: Arc::default(),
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
    /// ratings, the heartbeat and urgency follow the new settings at once.
    pub async fn set_feedback(&self, cfg: FeedbackConfig) {
        let mut inner = self.inner.lock().await;
        inner.feedback = cfg;
        self.show(&inner);
    }

    /// How closely KataGo looks at a position, in games and reviews.
    pub async fn set_visits(&self, visits: u32) {
        self.inner.lock().await.visits = visits.max(1);
    }

    pub(crate) async fn visits(&self) -> u32 {
        self.inner.lock().await.visits
    }

    /// Tells the UI about the game as it is now.
    fn show(&self, inner: &Inner) {
        if let Some(s) = snapshot(inner) {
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
            opponent: inner.opponent(),
            analyses: inner
                .analyses
                .iter()
                .filter(|(_, a)| !a.result.is_during_search)
                .map(|(turn, a)| (*turn, a.clone()))
                .collect(),
            pending: inner.pending(),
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
        self.start(opts, None).await.map(|(state, _)| state)
    }

    /// Starts a game against KataGo, or a friend. Returns its id, too.
    async fn start(
        &self,
        opts: NewGame,
        online: Option<Online>,
    ) -> Result<(GameState, u64), SessionError> {
        let game = Game::with_handicap(opts.size, opts.komi, usize::from(opts.handicap))?;
        let mut inner = self.inner.lock().await;
        self.supersede(&mut inner).await;
        inner.game = Some(game);
        inner.game_id += 1;
        inner.opts = opts;
        inner.analyses.clear();
        inner.online = online;
        self.go_on(&mut inner, false);
        let state = snapshot(&inner).ok_or(SessionError::NoGame)?;
        Ok((state, inner.game_id))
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
        let mut inner = self.inner.lock().await;
        let human = inner.opts.human;
        let (thinking, lost) = (
            inner.thinking,
            inner.online.as_ref().is_some_and(|o| !o.connected),
        );
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        if game.is_over() {
            return Err(go_core::GameError::GameOver.into());
        }
        if game.to_move() != human {
            return Err(SessionError::NotYourTurn);
        }
        if thinking {
            return Err(SessionError::Busy);
        }
        if lost {
            return Err(SessionError::Disconnected);
        }
        game.apply(human, mv)?;
        let number = game.move_count();
        inner.tell(Msg::Move { number, mv });
        self.go_on(&mut inner, true);
        Ok(())
    }

    /// Takes back the human's last move and the AI's reply to it. Undoes
    /// only the resignation if the game ended by resignation.
    pub async fn undo(&self) -> Result<GameState, SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.online.is_some() {
            return Err(SessionError::Online);
        }
        self.supersede(&mut inner).await;
        let human = inner.opts.human;
        let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
        if !matches!(game.result(), Some(GameResult::Resign { .. })) {
            while matches!(inner.game.as_ref().and_then(Game::last_move), Some((c, _)) if c != human)
            {
                inner.take_back();
            }
        }
        inner.take_back();
        self.go_on(&mut inner, false);
        snapshot(&inner).ok_or(SessionError::NoGame)
    }

    pub async fn resign(&self) -> Result<GameState, SessionError> {
        let mut inner = self.inner.lock().await;
        let human = inner.opts.human;
        inner
            .game
            .as_mut()
            .ok_or(SessionError::NoGame)?
            .resign(human)?;
        self.supersede(&mut inner).await;
        inner.tell(Msg::Resign { color: human });
        self.go_on(&mut inner, false);
        snapshot(&inner).ok_or(SessionError::NoGame)
    }

    /// "Play now": the AI answers as soon as KataGo is done.
    pub async fn hurry(&self) {
        let mut inner = self.inner.lock().await;
        if let Some(tx) = inner.hurry.take() {
            let _ = tx.send(());
            self.show(&inner);
        }
    }

    /// Stops whatever is still running for the position so far.
    async fn supersede(&self, inner: &mut Inner) {
        inner.generation += 1;
        inner.hurry = None;
        let engine = self.engine().await;
        for id in std::mem::take(&mut inner.running).into_keys() {
            if let Ok(e) = &engine {
                e.terminate(&id);
            }
        }
        self.news.notify_waiters();
    }
}

impl Inner {
    fn move_count(&self) -> usize {
        self.game.as_ref().map_or(0, Game::move_count)
    }

    fn human_to_move(&self) -> bool {
        self.game
            .as_ref()
            .is_some_and(|g| !g.is_over() && g.to_move() == self.opts.human)
    }

    fn opponent(&self) -> String {
        match self.online {
            Some(_) => "Friend".into(),
            None => self.opts.strength.to_string(),
        }
    }

    /// Positions whose analysis is still to come.
    fn pending(&self) -> BTreeSet<usize> {
        let resigned = matches!(
            self.game.as_ref().and_then(Game::result),
            Some(GameResult::Resign { .. })
        );
        match &self.online {
            // The host sends them, but stops when somebody resigns.
            Some(o) if !o.host && o.feedback && o.connected && !resigned => (0..=self.move_count())
                .filter(|turn| self.done(*turn).is_none())
                .collect(),
            _ => self.running.values().copied().flatten().collect(),
        }
    }

    fn next_query(&mut self, kind: char) -> String {
        self.query_seq += 1;
        format!("{kind}{}", self.query_seq)
    }

    /// Undoes one move (or the resignation).
    fn take_back(&mut self) {
        if let Some(game) = &mut self.game {
            game.undo();
        }
        let next = self.move_count() + 1;
        self.analyses.split_off(&next);
    }
}
