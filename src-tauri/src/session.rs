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
    /// Ratings of the human's moves still on the board, oldest first.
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

struct Online {
    /// Tells messages of an earlier online game apart.
    id: u64,
    tx: net::Sender,
    host: bool,
    feedback: bool,
    connected: bool,
    /// Feedback mode `delayed`: the rating waits for the friend's reply.
    delayed: Option<RatedMove>,
    /// Dropping it closes the link.
    _stop: oneshot::Sender<()>,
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

/// AI resigns when its winrate drops below this after `RESIGN_MIN_MOVES`.
const RESIGN_WINRATE: f64 = 0.02;
const RESIGN_MIN_MOVES: usize = 30;

/// A stone counts as dead when KataGo gives its point to the opponent with
/// at least this ownership.
const DEAD_OWNERSHIP: f64 = 0.5;
/// Visits for the final count (at least; the game's setting if higher).
const COUNT_VISITS: u32 = 400;

/// Seconds between partial results when the cue may fire early.
const PARTIAL_REPORT_SECS: f64 = 0.1;

#[derive(Clone)]
pub struct Session {
    inner: Arc<Mutex<Inner>>,
    engine: Arc<Mutex<Option<Arc<dyn Engine>>>>,
    /// KataGo with the human net, only while an opponent needs it.
    human_engine: Arc<Mutex<Option<Arc<dyn Engine>>>>,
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
            human_engine: Arc::new(Mutex::new(None)),
            sink,
            timing,
        }
    }

    /// Installs (or replaces) the analysis engine.
    pub async fn set_engine(&self, engine: Arc<dyn Engine>) {
        *self.engine.lock().await = Some(engine);
    }

    /// Installs the KataGo that runs the human net, or removes it.
    pub async fn set_human_engine(&self, engine: Option<Arc<dyn Engine>>) {
        *self.human_engine.lock().await = engine;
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

    /// Starts a game against a friend on `link`. `host` is the side that
    /// made the invitation; it plays `setup.host`.
    pub async fn start_online(
        &self,
        link: net::Link,
        setup: &net::GameSetup,
        host: bool,
        visits: u32,
    ) -> Result<GameState, SessionError> {
        let opts = NewGame {
            size: setup.size,
            komi: setup.komi,
            human: if host {
                setup.host
            } else {
                setup.host.opponent()
            },
            visits,
            strength: AiStrength::Full,
            handicap: setup.handicap,
            thinking_secs: 0,
        };
        let game = Game::with_handicap(opts.size, opts.komi, usize::from(opts.handicap))?;
        let (stop_tx, stop_rx) = oneshot::channel();
        let (state, generation, id, my_turn) = {
            let mut inner = self.inner.lock().await;
            self.cancel_running(&mut inner).await;
            inner.generation += 1;
            inner.online_seq += 1;
            let id = inner.online_seq;
            inner.game = Some(game);
            inner.game_id += 1;
            inner.opts = opts.clone();
            inner.ratings.clear();
            inner.count = None;
            inner.thinking = false;
            inner.online = Some(Online {
                id,
                tx: link.sender(),
                host,
                feedback: setup.feedback,
                connected: true,
                delayed: None,
                _stop: stop_tx,
            });
            let my_turn = game_to_move(&inner) == opts.human;
            (
                snapshot(&inner).expect("game set"),
                inner.generation,
                id,
                my_turn,
            )
        };
        self.spawn_reader(id, link, stop_rx);
        self.sink.emit(Event::State(Box::new(state.clone())));
        if my_turn && setup.feedback {
            self.spawn_ponder(generation);
        }
        Ok(state)
    }

    /// Feeds the friend's messages into the game until the link closes or
    /// the game is replaced.
    fn spawn_reader(&self, id: u64, mut link: net::Link, mut stop: oneshot::Receiver<()>) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop => break,
                    msg = link.recv() => match msg {
                        Some(msg) => {
                            if let Err(e) = this.remote(id, msg).await {
                                log::warn!("bad message from the friend: {e}");
                                this.remote_gone(id, Some(e.to_string())).await;
                                break;
                            }
                        }
                        None => {
                            this.remote_gone(id, None).await;
                            break;
                        }
                    }
                }
            }
            link.close().await;
        });
    }

    /// Applies one message from the friend.
    async fn remote(&self, id: u64, msg: net::Msg) -> Result<(), SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.online.as_ref().is_none_or(|o| o.id != id) {
            return Ok(());
        }
        let human = inner.opts.human;
        let generation = inner.generation;
        let host = inner.online.as_ref().is_some_and(|o| o.host);
        let feedback = inner.online.as_ref().is_some_and(|o| o.feedback);
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        let mut after_move = None;
        match msg {
            net::Msg::Move { number, mv } => {
                if game.is_over() || game.to_move() == human || number != game.move_count() + 1 {
                    return Err(SessionError::Engine(format!("move {number} out of turn")));
                }
                match mv {
                    Move::Play { point } => {
                        game.play(point)?;
                    }
                    Move::Pass => game.pass()?,
                }
                let over = game.is_over();
                if over {
                    inner.count = Some(Count::Running);
                }
                after_move = Some(over);
            }
            net::Msg::Resign { color } if color != human => {
                if !game.is_over() {
                    game.resign(color)?;
                }
            }
            net::Msg::Count { dead, ownership } if !host => {
                if matches!(inner.count, Some(Count::Running)) {
                    let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
                    if ownership.is_empty() {
                        inner.count = None;
                    } else {
                        game.rescore(&dead);
                        inner.count = Some(Count::Done { ownership, dead });
                    }
                }
            }
            other => {
                return Err(SessionError::Engine(format!(
                    "unexpected message {other:?}"
                )));
            }
        }
        let delayed = match after_move {
            Some(_) => inner.online.as_mut().and_then(|o| o.delayed.take()),
            None => None,
        };
        let state = snapshot(&inner).expect("game");
        drop(inner);
        if let Some(r) = delayed {
            self.sink.emit(Event::MoveRated(Box::new(r)));
        }
        self.sink.emit(Event::State(Box::new(state)));
        match after_move {
            Some(true) if host => self.spawn_count(generation),
            Some(false) if feedback => self.spawn_ponder(generation),
            _ => {}
        }
        Ok(())
    }

    /// The link closed (`error`: because of a bad message).
    async fn remote_gone(&self, id: u64, error: Option<String>) {
        let mut inner = self.inner.lock().await;
        let Some(online) = inner.online.as_mut().filter(|o| o.id == id) else {
            return;
        };
        online.connected = false;
        let over = inner.game.as_ref().is_none_or(Game::is_over);
        let counting = matches!(inner.count, Some(Count::Running));
        if counting {
            inner.count = None; // the host's count will not come
        }
        let state = snapshot(&inner);
        drop(inner);
        if !over || counting || error.is_some() {
            self.sink.emit(Event::Error {
                message: match error {
                    Some(e) => format!("The game with your friend was stopped: {e}"),
                    None => "The connection to your friend is lost.".into(),
                },
            });
        }
        if let Some(s) = state {
            self.sink.emit(Event::State(Box::new(s)));
        }
    }

    /// Sends `msg` to the friend if this is an online game.
    fn send_online(inner: &Inner, msg: net::Msg) {
        if let Some(o) = &inner.online {
            o.tx.send(msg);
        }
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
        if let Some(e) = self.human_engine.lock().await.as_ref() {
            e.terminate(id);
        }
    }

    /// Counts a game that ended by two passes: KataGo's ownership decides
    /// which stones are dead, and `go_core` scores without them.
    fn spawn_count(&self, generation: u64) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.count(generation).await {
                let mut inner = this.inner.lock().await;
                if inner.generation != generation {
                    return;
                }
                // Keep the plain area score (dead stones counted as alive).
                inner.count = None;
                Self::send_online(
                    &inner,
                    net::Msg::Count {
                        dead: Vec::new(),
                        ownership: Vec::new(),
                    },
                );
                let state = snapshot(&inner);
                drop(inner);
                this.sink.emit(Event::Error {
                    message: format!("Could not count the game: {e}"),
                });
                if let Some(s) = state {
                    this.sink.emit(Event::State(Box::new(s)));
                }
            }
        });
    }

    async fn count(&self, generation: u64) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.query_seq += 1;
            let id = format!("c{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            let mut q = Query::for_game(id.clone(), game)
                .turns(vec![game.move_count()])
                .visits(inner.opts.visits.max(COUNT_VISITS));
            q.include_ownership = true;
            inner.running_query = Some(id);
            q
        };
        let result = engine::collect_final(
            engine
                .analyze(query)
                .map_err(|e| SessionError::Engine(e.to_string()))?,
        )
        .await
        .map_err(|e| SessionError::Engine(e.to_string()))?
        .pop()
        .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;
        let ownership = result
            .ownership
            .ok_or_else(|| SessionError::Engine("KataGo returned no ownership".into()))?;

        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        inner.running_query = None;
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        let dead = dead_stones(game.board(), &ownership);
        game.rescore(&dead);
        Self::send_online(
            &inner,
            net::Msg::Count {
                dead: dead.clone(),
                ownership: ownership.clone(),
            },
        );
        inner.count = Some(Count::Done { ownership, dead });
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state)));
        Ok(())
    }

    /// Analyses the human's position in the background (see [`Ponder`]).
    fn spawn_ponder(&self, generation: u64) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.ponder(generation).await {
                // Not fatal: the next rating analyses both positions itself.
                log::warn!("background analysis failed: {e}");
            }
        });
    }

    async fn ponder(&self, generation: u64) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.query_seq += 1;
            let id = format!("p{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            if game.is_over() {
                return Ok(());
            }
            let q = Query::for_game(id.clone(), game)
                .turns(vec![game.move_count()])
                .visits(inner.opts.visits);
            inner.ponder = Some(Ponder {
                query_id: id,
                result: None,
            });
            q
        };
        let id = query.id.clone();
        let result = engine::collect_final(
            engine
                .analyze(query)
                .map_err(|e| SessionError::Engine(e.to_string()))?,
        )
        .await
        .map_err(|e| SessionError::Engine(e.to_string()))?
        .pop()
        .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;

        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        let urgent = coach::is_urgent(&inner.feedback, &result);
        let move_number = result.turn_number;
        let Some(p) = inner.ponder.as_mut().filter(|p| p.query_id == id) else {
            return Ok(());
        };
        p.result = Some(result);
        let cue = urgent
            .then(|| coach::resolve_urgent(&inner.feedback))
            .flatten();
        let state = snapshot(&inner).expect("game");
        drop(inner);
        if let Some(cue) = cue {
            self.sink.emit(Event::Urgent { move_number, cue });
        }
        self.sink.emit(Event::State(Box::new(state)));
        Ok(())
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

    /// `human_move` is the move to rate (see [`HumanMove`]).
    fn spawn_ai_turn(&self, generation: u64, human_move: Option<HumanMove>) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.ai_turn(generation, human_move).await {
                let mut inner = this.inner.lock().await;
                if inner.generation != generation {
                    return; // superseded (undo / new game): stale error
                }
                inner.thinking = false;
                inner.running_query = None;
                inner.hurry = None;
                let state = snapshot(&inner);
                drop(inner);
                this.sink.emit(Event::Error {
                    message: e.to_string(),
                });
                if let Some(s) = state {
                    this.sink.emit(Event::State(Box::new(s)));
                }
            }
        });
    }

    /// Asks the human net how a person of `profile` would play the current
    /// position. `None` if the turn was superseded.
    ///
    /// A query of its own: the human net should see the recent moves, while
    /// the rating of the player's move must not change.
    async fn human_policy(
        &self,
        generation: u64,
        profile: &str,
    ) -> Result<Option<Vec<f64>>, SessionError> {
        let missing = || {
            SessionError::Engine(
                "the human net is not running. Start a new game, or play against KataGo".into(),
            )
        };
        let engine = self.human_engine.lock().await.clone().ok_or_else(missing)?;
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(None);
            }
            inner.query_seq += 1;
            let id = format!("h{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            let q = Query::human(id.clone(), game, profile);
            inner.running_query = Some(id);
            q
        };
        let failed = |e: engine::EngineError| SessionError::Engine(e.to_string());
        engine::collect_final(engine.analyze(query).map_err(failed)?)
            .await
            .map_err(failed)?
            .pop()
            .and_then(|r| r.policy)
            .map(Some)
            .ok_or_else(missing)
    }

    /// Rates the human's last move (if any) and plays the AI's reply. In an
    /// online game it only rates; the friend replies.
    async fn ai_turn(
        &self,
        generation: u64,
        human_move: Option<HumanMove>,
    ) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let (human_move, mut before, move_number) = match human_move {
            Some((mv, before, n)) => (Some(mv), before, Some(n)),
            None => (None, None, None),
        };

        // 1. Build the query while holding the lock, then release it.
        let (query, n, size, human, feedback, strength, seed, online, longest, hurried) = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.query_seq += 1;
            let id = format!("q{}", inner.query_seq);
            let online = inner.online.is_some();
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            // Online, the friend's reply may already be on the board.
            let n = move_number.unwrap_or_else(|| game.move_count());
            let size = game.size();
            let turns = if human_move.is_some() && before.is_none() {
                vec![n - 1, n]
            } else {
                vec![n]
            };
            let mut q = Query::for_game(id.clone(), game)
                .turns(turns)
                .visits(inner.opts.visits);
            let strength = inner.opts.strength;
            q.include_policy = strength.needs_policy();
            inner.running_query = Some(id);
            let seed = inner.rng.next_u64();
            let longest = Duration::from_secs(u64::from(
                inner.opts.thinking_secs.min(coach::pacing::MAX_SECS),
            ));
            let (tx, hurried) = oneshot::channel();
            if !online && !longest.is_zero() {
                inner.hurry = Some(tx);
            }
            (
                q,
                n,
                size,
                inner.opts.human,
                inner.feedback.clone(),
                strength,
                seed,
                online,
                longest,
                hurried,
            )
        };

        // 2. Ask KataGo (no lock held). In instant mode the cue may fire on a
        //    partial result (`fire_on = provisional`, or `max_wait_ms` ran out);
        //    the final result then refines the stored rating silently.
        let early = human_move.is_some()
            && feedback.mode == Mode::Instant
            && (feedback.fire_on == FireOn::Provisional || feedback.max_wait_ms > 0);
        let mut query = query;
        if early {
            query.report_during_search_every = Some(PARTIAL_REPORT_SECS);
        }
        let started = tokio::time::Instant::now();
        let deadline = started
            + match feedback.fire_on {
                FireOn::Provisional => Duration::ZERO,
                FireOn::Final => Duration::from_millis(feedback.max_wait_ms),
            };
        let mut stream = engine
            .analyze(query)
            .map_err(|e| SessionError::Engine(e.to_string()))?;
        let mut after: Option<Response> = None;
        let mut fired = false;
        let mut waited = false;
        loop {
            let item = if early && !fired && !waited {
                tokio::select! {
                    biased;
                    it = stream.recv() => Some(it),
                    () = tokio::time::sleep_until(deadline) => None,
                }
            } else {
                Some(stream.recv().await)
            };
            match item {
                None => waited = true,
                Some(None) => break,
                Some(Some(Err(e))) => return Err(SessionError::Engine(e.to_string())),
                Some(Some(Ok(r))) => {
                    let slot = if r.turn_number == n {
                        &mut after
                    } else if human_move.is_some() && r.turn_number + 1 == n {
                        &mut before
                    } else {
                        continue;
                    };
                    // A partial never replaces a final.
                    if slot.as_ref().is_none_or(|old| old.is_during_search) {
                        *slot = Some(r);
                    }
                }
            }
            if early
                && !fired
                && waited
                && let (Some(mv), Some(b), Some(a)) = (human_move, &before, &after)
                && (b.is_during_search || a.is_during_search)
            {
                let r = rate_move(&feedback, size, human, n, mv, b, a);
                if !self.publish_rating(generation, &r, true).await {
                    return Ok(());
                }
                fired = true;
            }
        }
        let after = after
            .filter(|a| !a.is_during_search)
            .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;

        // 3. Rate the human move on the final analysis.
        let mut rated = None;
        if let Some(mv) = human_move {
            let before = before
                .filter(|b| !b.is_during_search)
                .ok_or_else(|| SessionError::Engine("missing analysis before move".into()))?;
            let mut r = rate_move(&feedback, size, human, n, mv, &before, &after);
            // Teaching mode cannot take a move back from a friend.
            r.undone &= !online;
            rated = Some(r);
        }

        // 4. Teaching mode: take the move back, no AI reply.
        if let Some(r) = rated.as_ref().filter(|r| r.undone) {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            if let Some(g) = inner.game.as_mut() {
                g.undo();
            }
            inner.thinking = false;
            inner.running_query = None;
            inner.hurry = None;
            let state = snapshot(&inner).expect("game");
            drop(inner);
            self.sink.emit(Event::MoveRated(Box::new(r.clone())));
            self.sink.emit(Event::State(Box::new(state)));
            self.spawn_ponder(generation);
            return Ok(());
        }

        // 5. Instant feedback before the AI answers. If the cue already
        //    fired on a provisional result, only the stored rating is refined.
        let delayed = feedback.mode == Mode::Delayed;
        if let Some(r) = rated.as_mut() {
            if fired {
                r.cue = None;
            }
            let announce = !delayed && !fired;
            if !self.publish_rating(generation, r, announce).await {
                return Ok(());
            }
        }
        if online {
            let mut inner = self.inner.lock().await;
            if inner.generation == generation {
                inner.running_query = None;
                let replied = inner.game.as_ref().map(Game::move_count) != Some(n);
                if let (Some(o), Some(r)) = (inner.online.as_mut(), rated) {
                    if delayed && !replied {
                        o.delayed = Some(r);
                    } else if delayed {
                        drop(inner);
                        self.sink.emit(Event::MoveRated(Box::new(r)));
                    }
                }
            }
            return Ok(());
        }

        // 6. AI reply: KataGo's best move, a policy sample when weakened, or
        //    a move from the human net. KataGo decides when to pass.
        let kata_passes = after
            .best()
            .is_some_and(|m| m.mv.eq_ignore_ascii_case("pass"));
        let human_policy = match strength.human_profile() {
            Some(profile) if !kata_passes => {
                match self.human_policy(generation, &profile).await? {
                    Some(p) => Some(p),
                    None => return Ok(()), // superseded
                }
            }
            _ => None,
        };
        let ai_choice = match (strength, after.policy.as_deref()) {
            _ if human_policy.is_some() => {
                let policy = human_policy.as_deref().unwrap_or_default();
                match ai_styles::pick_human_move(policy, size, &mut ai_styles::Rng::new(seed)) {
                    Move::Play { point } => Some(to_gtp(point, size)),
                    Move::Pass => Some("pass".to_string()),
                }
            }
            (AiStrength::Rank { rank }, Some(policy)) => {
                let mut rng = ai_styles::Rng::new(seed);
                Some(match ai_styles::pick_move(policy, size, rank, &mut rng) {
                    Move::Play { point } => to_gtp(point, size),
                    Move::Pass => "pass".to_string(),
                })
            }
            _ => after.best().map(|m| m.mv.clone()),
        };
        let ai_winrate = match human {
            // `after` is Black-perspective; AI is the opponent.
            Color::Black => 1.0 - after.root_info.winrate,
            Color::White => after.root_info.winrate,
        };
        // Computing counts towards the wait: a slow computer never waits on top.
        let think = coach::think_time(
            &feedback.thinking,
            longest,
            coach::obviousness(strength, &after, human_policy.as_deref()),
            n,
            size,
            &mut ai_styles::Rng::new(!seed),
        );
        tokio::time::sleep_until(started + self.timing.ai_delay).await;
        if think > self.timing.ai_delay {
            tokio::select! {
                () = tokio::time::sleep_until(started + think) => {}
                _ = hurried => {}
            }
        }

        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        inner.running_query = None;
        inner.hurry = None;
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        if game.move_count() >= RESIGN_MIN_MOVES && ai_winrate < RESIGN_WINRATE {
            game.resign(human.opponent())?;
        } else {
            match ai_choice.as_deref().map(|m| from_gtp(m, size)) {
                Some(Ok(Some(p))) => {
                    if game.play(p).is_err() {
                        // Should not happen (same rules as KataGo); pass instead
                        // of getting stuck.
                        log::warn!("KataGo suggested illegal move {ai_choice:?}");
                        game.pass()?;
                    }
                }
                _ => game.pass()?,
            }
        }
        let counted = matches!(game.result(), Some(GameResult::Score { .. }));
        inner.thinking = false;
        if counted {
            inner.count = Some(Count::Running);
        }
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state)));
        if counted {
            self.spawn_count(generation);
        }
        if delayed && let Some(r) = rated {
            self.sink.emit(Event::MoveRated(Box::new(r)));
        }
        self.spawn_ponder(generation);
        Ok(())
    }
}

/// A human move to rate: the move, the background analysis of the position
/// before it if that was ready, and its 1-based move number.
type HumanMove = (Move, Option<Response>, usize);

/// Rates the human move `mv` (move number `n`) and resolves its cue.
fn rate_move(
    feedback: &FeedbackConfig,
    size: u8,
    human: Color,
    n: usize,
    mv: Move,
    before: &Response,
    after: &Response,
) -> RatedMove {
    let (gtp, point) = match mv {
        Move::Play { point } => (to_gtp(point, size), Some(point)),
        Move::Pass => ("pass".to_string(), None),
    };
    let rating = coach::rate(feedback, size, human, &gtp, before, after);
    let cue = coach::resolve(feedback, rating.grade);
    let undone = coach::should_undo(feedback, rating.grade);
    RatedMove {
        move_number: n,
        point,
        rating,
        cue,
        undone,
    }
}

fn game_to_move(inner: &Inner) -> Color {
    inner.game.as_ref().map_or(Color::Black, Game::to_move)
}

/// Stones on points that `ownership` (row-major, +1 = Black) gives to the
/// other color.
fn dead_stones(board: &Board, ownership: &[f64]) -> Vec<Point> {
    let size = usize::from(board.size());
    board
        .points()
        .filter_map(|(p, c)| {
            let v = *ownership.get(usize::from(p.y) * size + usize::from(p.x))?;
            match c? {
                Color::Black if v <= -DEAD_OWNERSHIP => Some(p),
                Color::White if v >= DEAD_OWNERSHIP => Some(p),
                _ => None,
            }
        })
        .collect()
}

/// Empty points where `game`'s player to move may not play because of ko.
fn ko_points(game: &Game) -> Vec<Point> {
    game.board()
        .points()
        .filter(|(p, c)| {
            c.is_none()
                && matches!(
                    game.check(*p),
                    Err(go_core::GameError::Illegal(IllegalMove::Ko))
                )
        })
        .map(|(p, _)| p)
        .collect()
}

fn snapshot(inner: &Inner) -> Option<GameState> {
    let game = inner.game.as_ref()?;
    let (last_move, last_was_pass) = match game.last_move() {
        Some((_, Move::Play { point })) => (Some(point), false),
        Some((_, Move::Pass)) => (None, true),
        None => (None, false),
    };
    let last_rating = inner.ratings.last().map(|r| &r.rating);
    let human_turn = !game.is_over() && game.to_move() == inner.opts.human;
    let urgent = human_turn
        && inner
            .ponder
            .as_ref()
            .and_then(|p| p.result.as_ref())
            .is_some_and(|r| coach::is_urgent(&inner.feedback, r));
    let winrate = last_rating.map(|r| r.winrate_after);
    let no_feedback = inner.online.as_ref().is_some_and(|o| !o.feedback);
    let urgent = urgent && !no_feedback;
    let heartbeat = if game.is_over() || no_feedback {
        None
    } else {
        coach::resolve_heartbeat(&inner.feedback, winrate.unwrap_or(0.5))
    };
    Some(GameState {
        size: game.size(),
        komi: game.komi(),
        stones: game.board().rows(),
        to_move: game.to_move(),
        human: inner.opts.human,
        opponent: inner.opts.strength.to_string(),
        move_number: game.move_count(),
        last_move,
        last_was_pass,
        captures_black: game.captures_by(Color::Black),
        captures_white: game.captures_by(Color::White),
        result: game.result(),
        thinking: inner.thinking,
        can_hurry: inner.thinking && inner.hurry.is_some(),
        ratings: inner.ratings.clone(),
        winrate,
        score_lead: last_rating.map(|r| r.score_lead_after),
        urgent,
        heartbeat,
        stone_sound: coach::resolve_stone_for(&inner.feedback, game.move_count()),
        capture_sound: (game.last_captured() > 0)
            .then(|| coach::resolve_capture(&inner.feedback))
            .flatten(),
        ko: if human_turn {
            ko_points(game)
        } else {
            Vec::new()
        },
        counting: matches!(inner.count, Some(Count::Running)),
        ownership: match &inner.count {
            Some(Count::Done { ownership, .. }) => Some(ownership.clone()),
            _ => None,
        },
        dead: match &inner.count {
            Some(Count::Done { dead, .. }) => dead.clone(),
            _ => Vec::new(),
        },
        online: inner.online.as_ref().map(|o| OnlineInfo {
            host: o.host,
            feedback: o.feedback,
            connected: o.connected,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use coach::{Confidence, Grade};
    use engine::{EngineError, FakeEngine, MoveInfo, RootInfo};
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct Recorder(StdMutex<Vec<Event>>);

    impl EventSink for Recorder {
        fn emit(&self, event: Event) {
            self.0.lock().unwrap().push(event);
        }
    }

    impl Recorder {
        fn rated(&self) -> Vec<RatedMove> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    Event::MoveRated(r) => Some((**r).clone()),
                    _ => None,
                })
                .collect()
        }
        fn errors(&self) -> Vec<String> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    Event::Error { message } => Some(message.clone()),
                    _ => None,
                })
                .collect()
        }
        fn kinds(&self) -> Vec<&'static str> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .map(|e| match e {
                    Event::State(_) => "state",
                    Event::MoveRated(_) => "rated",
                    Event::Error { .. } => "error",
                    Event::Urgent { .. } => "urgent",
                    Event::Review(_) => "review",
                })
                .collect()
        }
    }

    fn resp(turn: usize, to_move: &str, black_lead: f64, best: &str) -> Response {
        Response {
            id: String::new(),
            turn_number: turn,
            is_during_search: false,
            move_infos: vec![MoveInfo {
                mv: best.into(),
                visits: 100,
                winrate: 0.5,
                score_lead: black_lead,
                prior: 0.5,
                order: 0,
                pv: vec![],
            }],
            root_info: RootInfo {
                winrate: 0.5,
                score_lead: black_lead,
                visits: 100,
                current_player: to_move.into(),
            },
            policy: None,
            ownership: None,
        }
    }

    /// Fake KataGo: the best move is always "E5" (or "D4" if E5 is taken),
    /// and any human move other than E5/D4 loses `loss` points.
    fn fake(loss: f64) -> FakeEngine {
        FakeEngine::new(move |q: &Query| Ok(answers(q, loss, false)))
    }

    /// Like [`fake`], but partial results (5 visits) claim `partial_loss`
    /// first and the final results (claiming `final_loss`) come after `delay`.
    fn slow_fake(partial_loss: f64, final_loss: f64, delay: Duration) -> FakeEngine {
        FakeEngine::new(move |q: &Query| {
            let mut out = answers(q, final_loss, false);
            if q.report_during_search_every.is_some() {
                out.extend(answers(q, partial_loss, true));
            }
            Ok(out)
        })
        .final_delay(delay)
    }

    fn answers(q: &Query, loss: f64, partial: bool) -> Vec<Response> {
        let turns = q.analyze_turns.clone().unwrap_or_default();
        let played: Vec<&str> = q.moves.iter().map(|m| m[1].as_str()).collect();
        let best_for = |t: usize| {
            if played[..t].contains(&"E5") {
                "D4"
            } else {
                "E5"
            }
        };
        turns
            .iter()
            .map(|&t| {
                let to_move = if t % 2 == 0 { "B" } else { "W" };
                let lead = if t == 0 {
                    0.0
                } else {
                    let last = played[t - 1];
                    if last == "E5" || last == "D4" {
                        0.0
                    } else if t % 2 == 1 {
                        -loss
                    } else {
                        loss
                    }
                };
                let mut r = resp(t, to_move, lead, best_for(t));
                if partial {
                    r.is_during_search = true;
                    r.root_info.visits = 5;
                }
                r
            })
            .collect()
    }

    async fn session(engine: FakeEngine, mode: Mode) -> (Session, Arc<Recorder>) {
        session_with(
            engine,
            FeedbackConfig {
                mode,
                ..FeedbackConfig::default()
            },
        )
        .await
    }

    /// Session with `fb`, but every grade audible (`min_grade = brilliant`).
    async fn session_with(engine: FakeEngine, fb: FeedbackConfig) -> (Session, Arc<Recorder>) {
        let rec = Arc::new(Recorder::default());
        let fb = FeedbackConfig {
            min_grade: Grade::Brilliant,
            ..fb
        };
        let s = Session::new(
            rec.clone(),
            fb,
            Timing {
                ai_delay: Duration::ZERO,
            },
        );
        s.set_engine(Arc::new(engine)).await;
        (s, rec)
    }

    async fn settle(s: &Session) {
        for _ in 0..200 {
            let st = s.state().await.unwrap();
            if !st.thinking && !st.counting {
                return;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        panic!("session still thinking");
    }

    fn p(x: u8, y: u8) -> Point {
        Point::new(x, y)
    }

    #[tokio::test]
    async fn good_move_is_rated_and_ai_replies() {
        let (s, rec) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap(); // E5 on 9x9
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 2);
        assert_eq!(st.stones[5][3], Some(Color::White), "AI played D4");
        let rated = rec.rated();
        assert_eq!(rated.len(), 1);
        assert_eq!(rated[0].rating.grade, Grade::Excellent);
        assert_eq!(rated[0].move_number, 1);
        assert_eq!(st.ratings.len(), 1);
        assert!(rec.errors().is_empty());
    }

    /// Fake KataGo with a human net that always plays A9 (or A8), and that
    /// would rather pass. `kata_passes`: KataGo's own best move is a pass.
    async fn human_session(
        kata_passes: bool,
        loaded: bool,
    ) -> (Session, Arc<Recorder>, [QueryLog; 2]) {
        let (main, main_log) = human_fake(kata_passes);
        let (human, human_log) = human_fake(kata_passes);
        let (s, rec) = session(main, Mode::Instant).await;
        if loaded {
            s.set_human_engine(Some(Arc::new(human))).await;
        }
        (s, rec, [main_log, human_log])
    }

    type QueryLog = Arc<StdMutex<Vec<Query>>>;

    fn human_fake(kata_passes: bool) -> (FakeEngine, QueryLog) {
        let log = Arc::new(StdMutex::new(Vec::new()));
        let seen = log.clone();
        let engine = FakeEngine::new(move |q: &Query| {
            seen.lock().unwrap().push(q.clone());
            let mut out = answers(q, 0.0, false);
            if kata_passes {
                for r in &mut out {
                    r.move_infos[0].mv = "pass".into();
                }
            }
            if q.override_settings.is_some() {
                let mut policy = vec![0.0; 82];
                policy[q.moves.len() / 2 * 9] = 0.1;
                policy[81] = 0.9;
                out[0].policy = Some(policy);
            }
            Ok(out)
        });
        (engine, log)
    }

    fn human_5k() -> NewGame {
        NewGame {
            strength: AiStrength::Human {
                rank: "5k".parse().unwrap(),
                classic: false,
            },
            ..NewGame::default()
        }
    }

    #[tokio::test]
    async fn human_like_opponent_plays_from_the_human_net() {
        let (s, rec, [main, human]) = human_session(false, true).await;
        let st = s.new_game(human_5k()).await.unwrap();
        assert_eq!(st.opponent, "Human-like 5k");
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 2);
        assert_eq!(st.stones[0][0], Some(Color::White), "not KataGo's D4");
        assert!(rec.errors().is_empty());

        // The main KataGo only rates; the reply comes from the other one.
        let (normal, human) = (main.lock().unwrap(), human.lock().unwrap());
        assert!(normal.iter().all(|q| q.override_settings.is_none()));
        assert_eq!(human.len(), 1);
        let over = human[0].override_settings.as_ref().unwrap();
        assert_eq!(over["humanSLProfile"], "rank_5k");
        assert_eq!(over["ignorePreRootHistory"], false);
        assert!(human[0].include_policy);
        assert!(normal.iter().all(|q| !q.include_policy));
    }

    #[tokio::test]
    async fn human_like_opponent_passes_when_katago_does() {
        let (s, _, _) = human_session(true, true).await;
        s.new_game(human_5k()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 2);
        assert!(st.last_was_pass);
    }

    #[tokio::test]
    async fn missing_human_net_is_an_error_not_a_hang() {
        let (s, rec, _) = human_session(false, false).await;
        s.new_game(human_5k()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert!(rec.errors()[0].contains("human net"), "{:?}", rec.errors());
        // The move can be taken back and the game goes on.
        assert_eq!(s.undo().await.unwrap().move_number, 0);
    }

    /// Session whose AI finds every reply difficult (`prior` 0.0), so a long
    /// thinking time is really used.
    async fn slow_thinker(secs: u32) -> (Session, Arc<Recorder>) {
        let engine = FakeEngine::new(|q: &Query| {
            let mut out = answers(q, 0.0, false);
            for r in &mut out {
                r.move_infos[0].prior = 0.0;
            }
            Ok(out)
        });
        let mut fb = FeedbackConfig::default();
        fb.thinking.opening_moves = 0;
        fb.thinking.variation = 0.0;
        let (s, rec) = session_with(engine, fb).await;
        s.new_game(NewGame {
            thinking_secs: secs,
            ..NewGame::default()
        })
        .await
        .unwrap();
        (s, rec)
    }

    #[tokio::test]
    async fn difficult_reply_waits_but_the_rating_does_not() {
        let (s, rec) = slow_thinker(60).await;
        s.play(p(4, 4)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        let st = s.state().await.unwrap();
        assert!(st.thinking && st.can_hurry);
        assert_eq!(st.move_number, 1, "the AI still thinks");
        assert_eq!(rec.rated().len(), 1, "the human's move is rated at once");

        s.hurry().await;
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 2, "play now ends the wait");
        assert!(!st.can_hurry);
    }

    #[tokio::test]
    async fn undo_resign_and_new_game_end_the_wait() {
        let (s, _) = slow_thinker(60).await;
        s.play(p(4, 4)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let st = s.undo().await.unwrap();
        assert!(!st.thinking && !st.can_hurry);
        assert_eq!(st.move_number, 0);

        s.play(p(4, 4)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(50)).await;
        let st = s.resign().await.unwrap();
        assert!(!st.thinking && !st.can_hurry);

        let st = s.new_game(NewGame::default()).await.unwrap();
        assert!(!st.can_hurry);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(s.state().await.unwrap().move_number, 0, "no late reply");
    }

    #[tokio::test]
    async fn instant_thinking_time_replies_at_once() {
        let (s, _) = slow_thinker(0).await;
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert_eq!(s.state().await.unwrap().move_number, 2);
    }

    #[tokio::test]
    async fn blunder_gets_blunder_cue() {
        let (s, rec) = session(fake(10.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        settle(&s).await;
        let r = &rec.rated()[0];
        assert_eq!(r.rating.grade, Grade::Blunder);
        let cue = r.cue.as_ref().unwrap();
        assert_eq!(cue.repeat, 1);
        assert_eq!(cue.sound.as_deref(), Some("goban_blunder"));
    }

    #[tokio::test]
    async fn instant_rates_before_ai_move_delayed_after() {
        let (s, rec) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let k = rec.kinds();
        let rated_at = k.iter().position(|e| *e == "rated").unwrap();
        assert!(
            rated_at < k.len() - 1,
            "instant: rating before final state {k:?}"
        );

        let (s, rec) = session(fake(0.0), Mode::Delayed).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let events = rec.0.lock().unwrap();
        let rated_at = events
            .iter()
            .position(|e| matches!(e, Event::MoveRated(_)))
            .unwrap();
        let ai_moved_at = events
            .iter()
            .position(|e| matches!(e, Event::State(st) if st.move_number == 2))
            .unwrap();
        assert!(ai_moved_at < rated_at, "delayed: rating after the AI move");
    }

    #[tokio::test]
    async fn teaching_mode_takes_back_blunders() {
        let (s, rec) = session(fake(10.0), Mode::Teaching).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 0, "move was taken back, AI did not reply");
        assert_eq!(st.stones[0][0], None);
        assert!(rec.rated()[0].undone);
        // A good move is kept.
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert_eq!(s.state().await.unwrap().move_number, 2);
    }

    #[tokio::test]
    async fn off_mode_has_no_cue() {
        let (s, rec) = session(fake(10.0), Mode::Off).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        settle(&s).await;
        assert!(rec.rated()[0].cue.is_none());
    }

    fn timing_cfg(fire_on: FireOn, max_wait_ms: u64) -> FeedbackConfig {
        FeedbackConfig {
            mode: Mode::Instant,
            fire_on,
            max_wait_ms,
            ..FeedbackConfig::default()
        }
    }

    #[tokio::test]
    async fn provisional_fires_once_and_final_refines_silently() {
        let engine = slow_fake(10.0, 0.0, Duration::from_millis(60));
        let (s, rec) = session_with(engine, timing_cfg(FireOn::Provisional, 0)).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        settle(&s).await;
        let rated = rec.rated();
        assert_eq!(rated.len(), 1, "the signal fires exactly once");
        assert_eq!(rated[0].rating.grade, Grade::Blunder);
        assert_eq!(rated[0].rating.confidence, Confidence::Provisional);
        let st = s.state().await.unwrap();
        let stored = &st.ratings[0];
        assert_eq!(stored.rating.grade, Grade::Excellent, "refined by final");
        assert_eq!(stored.rating.confidence, Confidence::Final);
        assert_eq!(stored.cue, rated[0].cue, "keeps the cue that was played");
        assert_eq!(st.move_number, 2, "AI replied after the final result");
    }

    #[tokio::test]
    async fn max_wait_fires_provisional_when_final_is_late() {
        let engine = slow_fake(10.0, 10.0, Duration::from_millis(150));
        let (s, rec) = session_with(engine, timing_cfg(FireOn::Final, 20)).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        tokio::time::sleep(Duration::from_millis(80)).await;
        let rated = rec.rated();
        assert_eq!(rated.len(), 1, "fired after max_wait_ms, before the final");
        assert_eq!(rated[0].rating.confidence, Confidence::Provisional);
        settle(&s).await;
        assert_eq!(rec.rated().len(), 1, "final result does not fire again");
        assert_eq!(
            s.state().await.unwrap().ratings[0].rating.confidence,
            Confidence::Final
        );
    }

    #[tokio::test]
    async fn final_within_max_wait_fires_final() {
        let engine = slow_fake(0.0, 10.0, Duration::from_millis(5));
        let (s, rec) = session_with(engine, timing_cfg(FireOn::Final, 2000)).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(0, 0)).await.unwrap();
        settle(&s).await;
        let rated = rec.rated();
        assert_eq!(rated.len(), 1);
        assert_eq!(rated[0].rating.grade, Grade::Blunder);
        assert_eq!(rated[0].rating.confidence, Confidence::Final);
    }

    #[tokio::test]
    async fn no_partials_requested_without_early_firing() {
        let engine = slow_fake(0.0, 0.0, Duration::ZERO);
        let probe = engine.clone();
        let (s, rec) = session_with(engine, timing_cfg(FireOn::Final, 0)).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert_eq!(rec.rated().len(), 1);
        assert!(
            probe
                .queries()
                .iter()
                .all(|q| q.report_during_search_every.is_none())
        );
    }

    /// Like [`fake`], but every position has one clearly best move: the
    /// runner-up ("A1") is 10 points worse for the player to move.
    fn urgent_fake() -> FakeEngine {
        FakeEngine::new(|q: &Query| {
            let mut out = answers(q, 0.0, false);
            for r in &mut out {
                let worse = if r.root_info.current_player == "B" {
                    -10.0
                } else {
                    10.0
                };
                r.move_infos.push(MoveInfo {
                    mv: "A1".into(),
                    visits: 50,
                    winrate: 0.3,
                    score_lead: worse,
                    prior: 0.1,
                    order: 1,
                    pv: vec![],
                });
            }
            Ok(out)
        })
    }

    fn urgents(rec: &Recorder) -> Vec<usize> {
        rec.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                Event::Urgent { move_number, .. } => Some(*move_number),
                _ => None,
            })
            .collect()
    }

    async fn wait_for(cond: impl Fn() -> bool) {
        for _ in 0..200 {
            if cond() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        panic!("condition not met");
    }

    #[tokio::test]
    async fn urgent_cue_plays_before_the_human_moves_when_enabled() {
        let mut fb = FeedbackConfig::default();
        fb.urgent_cue.enabled = true;
        let (s, rec) = session_with(urgent_fake(), fb).await;
        s.new_game(NewGame::default()).await.unwrap();
        wait_for(|| urgents(&rec) == [0]).await;
        assert!(s.state().await.unwrap().urgent);
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        wait_for(|| urgents(&rec) == [0, 2]).await;
    }

    #[tokio::test]
    async fn urgent_cue_is_silent_when_disabled() {
        let (s, rec) = session(urgent_fake(), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        wait_for(|| rec.kinds().len() >= 2).await; // ponder state arrived
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        tokio::time::sleep(Duration::from_millis(20)).await;
        assert!(urgents(&rec).is_empty());
        assert!(s.state().await.unwrap().urgent, "still shown in state");
    }

    #[tokio::test]
    async fn background_analysis_is_reused_for_the_rating() {
        let engine = fake(0.0);
        let probe = engine.clone();
        let (s, rec) = session(engine, Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        wait_for(|| rec.kinds().len() >= 2).await;
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let turns: Vec<_> = probe
            .queries()
            .iter()
            .map(|q| q.analyze_turns.clone().unwrap())
            .collect();
        assert_eq!(turns[0], [0], "ponder on the empty board");
        assert_eq!(turns[1], [1], "rating only analyses the new position");
        assert_eq!(rec.rated()[0].rating.grade, Grade::Excellent);
    }

    #[tokio::test]
    async fn moving_before_the_background_analysis_cancels_it() {
        let engine = slow_fake(0.0, 0.0, Duration::from_millis(50));
        let probe = engine.clone();
        let (s, rec) = session(engine, Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        wait_for(|| probe.queries().len() == 1).await;
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert_eq!(
            probe.terminated(),
            ["p1"],
            "stale background analysis stopped"
        );
        assert_eq!(
            probe.queries()[1].analyze_turns,
            Some(vec![0, 1]),
            "rating analyses both positions itself"
        );
        assert_eq!(rec.rated().len(), 1);
    }

    #[tokio::test]
    async fn weakened_ai_plays_from_the_policy() {
        // The search says E5/D4, but the policy has an obvious A9.
        let engine = FakeEngine::new(|q: &Query| {
            let mut out = answers(q, 0.0, false);
            if q.include_policy {
                for r in &mut out {
                    let mut policy = vec![0.001; 82];
                    policy[0] = 0.9; // A9 on 9x9
                    r.policy = Some(policy);
                }
            }
            Ok(out)
        });
        let probe = engine.clone();
        let (s, _) = session(engine, Mode::Instant).await;
        s.new_game(NewGame {
            strength: AiStrength::Rank {
                rank: coach::Rank::Kyu(15),
            },
            ..NewGame::default()
        })
        .await
        .unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.stones[0][0], Some(Color::White), "AI played A9");
        assert!(probe.queries().iter().any(|q| q.include_policy));
    }

    #[tokio::test]
    async fn full_strength_does_not_request_the_policy() {
        let engine = fake(0.0);
        let probe = engine.clone();
        let (s, _) = session(engine, Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert!(probe.queries().iter().all(|q| !q.include_policy));
    }

    #[tokio::test]
    async fn handicap_game_lets_white_ai_move_first() {
        let engine = fake(0.0);
        let probe = engine.clone();
        let (s, _) = session(engine, Mode::Instant).await;
        s.new_game(NewGame {
            handicap: 2,
            komi: 0.5,
            ..NewGame::default()
        })
        .await
        .unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 1, "White (AI) moved first");
        assert_eq!(st.to_move, Color::Black);
        let black = st
            .stones
            .iter()
            .flatten()
            .filter(|c| **c == Some(Color::Black))
            .count();
        assert_eq!(black, 2, "two handicap stones");
        assert_eq!(probe.queries()[0].initial_stones.len(), 2);
    }

    #[tokio::test]
    async fn heartbeat_bpm_in_state_when_enabled() {
        let (s, _) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        assert_eq!(s.state().await.unwrap().heartbeat, None);
        let mut fb = s.feedback().await;
        fb.heartbeat.enabled = true;
        s.set_feedback(fb.clone()).await;
        let bpm = s.state().await.unwrap().heartbeat.unwrap().bpm;
        assert_eq!(bpm, fb.heartbeat.base_bpm, "even game = base bpm");
    }

    #[tokio::test]
    async fn rejects_moves_out_of_turn_and_illegal_moves() {
        let (s, _) = session(fake(0.0), Mode::Instant).await;
        assert_eq!(s.play(p(0, 0)).await, Err(SessionError::NoGame));
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        // AI may still be thinking -> Busy or NotYourTurn.
        let r = s.play(p(1, 1)).await;
        assert!(
            matches!(r, Err(SessionError::Busy | SessionError::NotYourTurn)),
            "{r:?}"
        );
        settle(&s).await;
        assert!(matches!(
            s.play(p(4, 4)).await,
            Err(SessionError::Game(go_core::GameError::Illegal(_)))
        ));
    }

    #[tokio::test]
    async fn ai_moves_first_when_human_is_white() {
        let (s, rec) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame {
            human: Color::White,
            ..NewGame::default()
        })
        .await
        .unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.move_number, 1);
        assert_eq!(st.stones[4][4], Some(Color::Black));
        assert_eq!(st.to_move, Color::White);
        assert!(rec.rated().is_empty());
    }

    #[tokio::test]
    async fn undo_returns_to_human_turn_and_drops_rating() {
        let (s, _) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        let st = s.undo().await.unwrap();
        assert_eq!(st.move_number, 0);
        assert!(st.ratings.is_empty());
        assert_eq!(st.to_move, Color::Black);
    }

    #[tokio::test]
    async fn engine_errors_are_reported_and_unblock() {
        let engine = FakeEngine::new(|_| Err(EngineError::Died));
        let (s, rec) = session(engine, Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await;
        assert_eq!(rec.errors().len(), 1);
        assert!(!s.state().await.unwrap().thinking);
    }

    #[tokio::test]
    async fn pass_pass_ends_game() {
        // Fake AI always passes.
        let engine = FakeEngine::new(|q: &Query| {
            Ok(q.analyze_turns
                .clone()
                .unwrap()
                .iter()
                .map(|&t| resp(t, if t % 2 == 0 { "B" } else { "W" }, 0.0, "pass"))
                .collect())
        });
        let (s, _) = session(engine, Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        s.play(p(4, 4)).await.unwrap();
        settle(&s).await; // AI passed
        s.pass().await.unwrap();
        let st = s.state().await.unwrap();
        assert!(st.result.is_some());
        assert!(!st.thinking);
    }

    #[tokio::test]
    async fn passing_out_counts_with_dead_stones_removed() {
        // AI always passes; the count's ownership gives every point to Black,
        // so White's lone stone is dead.
        let engine = FakeEngine::new(|q: &Query| {
            Ok(q.analyze_turns
                .clone()
                .unwrap()
                .iter()
                .map(|&t| {
                    let mut r = resp(t, if t % 2 == 0 { "B" } else { "W" }, 0.0, "pass");
                    if q.include_ownership {
                        r.ownership = Some(vec![1.0; 81]);
                    }
                    r
                })
                .collect())
        });
        let (s, rec) = session(engine, Mode::Instant).await;
        s.new_game(NewGame {
            human: Color::White,
            ..NewGame::default()
        })
        .await
        .unwrap();
        settle(&s).await; // Black (AI) passed
        s.play(p(1, 7)).await.unwrap();
        settle(&s).await; // AI passed again
        s.pass().await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        assert_eq!(st.dead, vec![p(1, 7)]);
        assert_eq!(st.ownership.as_ref().map(Vec::len), Some(81));
        // Without the dead stone the board is empty: White wins by komi.
        assert_eq!(
            st.result,
            Some(GameResult::Score {
                winner: Some(Color::White),
                margin: NewGame::default().komi
            })
        );
        assert!(rec.errors().is_empty());
        // Undo drops the count.
        let st = s.undo().await.unwrap();
        assert!(st.result.is_none() && st.ownership.is_none() && st.dead.is_empty());
    }

    #[test]
    fn dead_stones_follow_the_opponents_ownership() {
        let mut b = Board::new(9).unwrap();
        b.set(p(0, 0), Some(Color::Black));
        b.set(p(1, 0), Some(Color::White));
        b.set(p(2, 0), Some(Color::White));
        let mut own = vec![0.0; 81];
        own[0] = -0.9; // black stone in White's area: dead
        own[1] = 0.3; // white stone, unclear: alive
        own[2] = 0.8; // white stone in Black's area: dead
        assert_eq!(dead_stones(&b, &own), vec![p(0, 0), p(2, 0)]);
    }

    #[test]
    fn ko_points_forbid_the_immediate_retake() {
        let mut g = Game::new(9, 7.0).unwrap();
        let gtp = |m: &str| from_gtp(m, 9).unwrap().unwrap();
        for m in ["C5", "E6", "D6", "E4", "D4", "F5", "A1", "D5", "E5"] {
            g.play(gtp(m)).unwrap();
        }
        assert_eq!(ko_points(&g), vec![gtp("D5")]);
        g.play(gtp("J9")).unwrap();
        assert!(ko_points(&g).is_empty());
    }

    /// Full pipeline against real KataGo. Run with:
    /// `cargo test -p kiai -- --ignored live_game`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_game_rates_moves_with_real_katago() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let dirs = crate::paths::Dirs {
            exe_dir: None,
            resource_dir: None,
            data_dir: std::env::temp_dir().join("kiai-live-test"),
        };
        let cfg = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None)
            .expect("katago available");
        assert!(cfg.binary.starts_with(&root) || cfg.binary.is_file());
        let kg = engine::KataGo::spawn(&cfg).unwrap();
        tokio::time::timeout(Duration::from_secs(600), kg.wait_ready())
            .await
            .unwrap()
            .unwrap();
        let rec = Arc::new(Recorder::default());
        let s = Session::new(
            rec.clone(),
            FeedbackConfig {
                min_grade: Grade::Brilliant,
                ..FeedbackConfig::default()
            },
            Timing {
                ai_delay: Duration::ZERO,
            },
        );
        s.set_engine(Arc::new(kg)).await;
        s.new_game(NewGame {
            visits: 100,
            ..NewGame::default()
        })
        .await
        .unwrap();

        // Tengen (E5) is a fine first move on 9x9; A1 later is a clear blunder.
        s.play(p(4, 4)).await.unwrap();
        for _ in 0..3000 {
            if !s.state().await.unwrap().thinking {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let first = rec.rated()[0].clone();
        assert!(first.rating.grade <= Grade::Good, "{first:?}");
        assert_eq!(s.state().await.unwrap().move_number, 2);

        let st = s.state().await.unwrap();
        let corner = if st.stones[8][0].is_none() {
            p(0, 8)
        } else {
            p(8, 0)
        };
        s.play(corner).await.unwrap();
        for _ in 0..3000 {
            if !s.state().await.unwrap().thinking {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let second = rec.rated()[1].clone();
        eprintln!("first: {:?}\nsecond: {:?}", first.rating, second.rating);
        assert!(second.rating.point_loss > 1.0, "{second:?}");
        assert!(second.rating.grade >= Grade::Inaccuracy, "{second:?}");
        assert!(rec.errors().is_empty(), "{:?}", rec.errors());
    }

    /// The main KataGo and, if installed, the one with the human net.
    struct Live {
        main: Arc<engine::KataGo>,
        human: Option<Arc<engine::KataGo>>,
    }

    async fn real_katago() -> Live {
        let dirs = crate::paths::Dirs {
            exe_dir: None,
            resource_dir: None,
            data_dir: std::env::temp_dir().join("kiai-live-test"),
        };
        async fn start(cfg: engine::KataGoConfig) -> Arc<engine::KataGo> {
            let kg = engine::KataGo::spawn(&cfg).unwrap();
            tokio::time::timeout(Duration::from_secs(600), kg.wait_ready())
                .await
                .unwrap()
                .unwrap();
            Arc::new(kg)
        }
        let main = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None).unwrap();
        let human = match crate::paths::human_config(&dirs) {
            Ok(cfg) => Some(start(cfg).await),
            Err(_) => None,
        };
        Live {
            main: start(main).await,
            human,
        }
    }

    /// The move `strength` plays in `game`, chosen like in [`Session`].
    async fn choose(
        kg: &Live,
        game: &Game,
        strength: AiStrength,
        id: &str,
        rng: &mut ai_styles::Rng,
    ) -> Move {
        let size = game.size();
        let mut q = Query::for_game(format!("{id}k"), game)
            .turns(vec![game.move_count()])
            .visits(if strength == AiStrength::Full { 100 } else { 1 });
        q.include_policy = strength.needs_policy();
        if let Some(profile) = strength.human_profile() {
            q = Query::human(format!("{id}h"), game, &profile);
        }
        let engine = match strength.human_profile() {
            Some(_) => kg.human.as_ref().expect("human net missing"),
            None => &kg.main,
        };
        let r = engine::collect_final(engine.analyze(q).unwrap())
            .await
            .unwrap()
            .remove(0);
        match strength {
            AiStrength::Rank { rank } => {
                ai_styles::pick_move(r.policy.as_ref().unwrap(), size, rank, rng)
            }
            AiStrength::Human { .. } | AiStrength::Pro { .. } => {
                ai_styles::pick_human_move(r.policy.as_ref().unwrap(), size, rng)
            }
            AiStrength::Full => match from_gtp(&r.best().unwrap().mv, size) {
                Ok(Some(point)) => Move::Play { point },
                _ => Move::Pass,
            },
        }
    }

    /// Average points lost per move when `strength` plays itself. The games
    /// run at the same time, so KataGo can batch them.
    async fn self_play_loss(
        kg: &Arc<Live>,
        strength: AiStrength,
        size: u8,
        games: u64,
        moves: usize,
    ) -> f64 {
        let mut running = Vec::new();
        for g in 0..games {
            let kg = kg.clone();
            running.push(tokio::spawn(async move {
                let mut rng = ai_styles::Rng::new(g * 7919 + 1);
                let mut game = Game::new(size, 7.0).unwrap();
                while game.move_count() < moves && !game.is_over() {
                    let id = format!("{strength}-{size}-{g}-{}", game.move_count());
                    match choose(&kg, &game, strength, &id, &mut rng).await {
                        Move::Play { point } => {
                            game.play(point).unwrap();
                        }
                        Move::Pass => game.pass().unwrap(),
                    }
                }
                let n = game.move_count();
                let q = Query::for_game(format!("{strength}-{size}-{g}-eval"), &game)
                    .turns((0..=n).collect())
                    .visits(100);
                let evals = engine::collect_final(kg.main.analyze(q).unwrap())
                    .await
                    .unwrap();
                let lost: f64 = evals
                    .windows(2)
                    .map(|w| {
                        let d = w[0].root_info.score_lead - w[1].root_info.score_lead;
                        match w[0].root_info.to_move() {
                            Color::Black => d.max(0.0),
                            Color::White => (-d).max(0.0),
                        }
                    })
                    .sum();
                (lost, n)
            }));
        }
        let (mut total, mut count) = (0.0, 0);
        for r in running {
            let (lost, n) = r.await.unwrap();
            total += lost;
            count += n;
        }
        let avg = total / count as f64;
        eprintln!("{size}x{size} {strength}: {avg:.2} points lost per move ({count} moves)");
        avg
    }

    fn human(rank: &str) -> AiStrength {
        AiStrength::Human {
            rank: rank.parse().unwrap(),
            classic: false,
        }
    }

    /// WP 2.7 acceptance: each level self-plays 9x9 games; KataGo then
    /// measures the average point loss per move. Run with:
    /// `cargo test -p kiai -- --ignored strength_levels --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn strength_levels_differ_in_self_play() {
        let kg = Arc::new(real_katago().await);
        let mut levels = vec![AiStrength::Full];
        // A sample of the 29 ranks; neighbours are too close to tell apart
        // in a few games.
        levels.extend(
            ["20k", "15k", "10k", "5k", "1k", "3d", "6d", "9d"].map(|r| AiStrength::Rank {
                rank: r.parse().unwrap(),
            }),
        );
        let mut table = Vec::new();
        for strength in levels {
            table.push(self_play_loss(&kg, strength, 9, 4, 40).await);
        }
        // table = [full, 20k, 15k, 10k, 5k, 1k, 3d, 6d, 9d]. Weaker levels
        // lose more; compare levels far enough apart to beat the noise.
        assert!(table[1] > table[3], "20k vs 10k: {table:?}");
        assert!(table[3] > table[5], "10k vs 1k: {table:?}");
        assert!(table[5] > table[8], "1k vs 9d: {table:?}");
        assert!(table[8] >= table[0], "9d vs full: {table:?}");
    }

    /// Issue #23: the human-like ranks are in the right order. Needs the
    /// human net (`scripts/fetch-katago.sh --human`). Run with:
    /// `cargo test -p kiai -- --ignored human_ranks --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn human_ranks_are_in_order_on_9x9() {
        human_ranks_in_order(9, 16, 40).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn human_ranks_are_in_order_on_19x19() {
        human_ranks_in_order(19, 8, 120).await;
    }

    async fn human_ranks_in_order(size: u8, games: u64, moves: usize) {
        let kg = Arc::new(real_katago().await);
        let mut table = Vec::new();
        for rank in ["20k", "15k", "10k", "5k", "1d", "5d", "9d"] {
            table.push(self_play_loss(&kg, human(rank), size, games, moves).await);
        }
        // Neighbours may swap by chance; two steps apart they must not.
        for w in table.windows(3) {
            assert!(w[0] > w[2], "{size}x{size}: {table:?}");
        }
    }

    /// One KataGo for several sessions: every session counts its query ids
    /// from 1, so each gets a prefix of its own.
    struct Scoped(Arc<engine::KataGo>, String);

    impl Engine for Scoped {
        fn analyze(&self, mut q: Query) -> Result<engine::AnalysisStream, engine::EngineError> {
            q.id = format!("{}{}", self.1, q.id);
            self.0.analyze(q)
        }
        fn terminate(&self, id: &str) {
            self.0.terminate(&format!("{}{id}", self.1));
        }
    }

    /// Issue #23: whole games against human-like opponents, with passes and
    /// the count. The other side is played by the human net too.
    async fn full_game(kg: Arc<Live>, size: u8, rank: &str) {
        let rec = Arc::new(Recorder::default());
        let timing = Timing {
            ai_delay: Duration::ZERO,
        };
        let s = Session::new(rec.clone(), FeedbackConfig::default(), timing);
        let scoped =
            |k: &Arc<engine::KataGo>| Arc::new(Scoped(k.clone(), format!("{size}-{rank}-")));
        s.set_engine(scoped(&kg.main)).await;
        let human_net = kg.human.as_ref().expect("human net missing");
        s.set_human_engine(Some(scoped(human_net))).await;
        s.new_game(NewGame {
            size,
            visits: 50,
            strength: human(rank),
            ..NewGame::default()
        })
        .await
        .unwrap();
        let mut rng = ai_styles::Rng::new(11);
        let started = std::time::Instant::now();
        let limit = usize::from(size) * usize::from(size) * 2;
        loop {
            let st = s.state().await.unwrap();
            assert!(rec.errors().is_empty(), "{:?}", rec.errors());
            assert!(st.move_number < limit, "{size}x{size} {rank} never ends");
            if st.result.is_some() && !st.counting {
                break;
            }
            if st.thinking || st.counting {
                tokio::time::sleep(Duration::from_millis(5)).await;
                continue;
            }
            let game = s.current_game().await.unwrap().game;
            let id = format!("me-{size}-{rank}-{}", st.move_number);
            // Pass when KataGo would, like the opponent.
            let kata = choose(&kg, &game, AiStrength::Full, &id, &mut rng).await;
            let mv = match kata {
                Move::Pass => Move::Pass,
                _ => choose(&kg, &game, human(rank), &id, &mut rng).await,
            };
            match mv {
                Move::Play { point } => s.play(point).await.unwrap(),
                Move::Pass => s.pass().await.unwrap(),
            }
        }
        let st = s.state().await.unwrap();
        eprintln!(
            "{size}x{size} {rank}: {} moves, {:?}, counted: {}, {:.0} s",
            st.move_number,
            st.result,
            st.ownership.is_some(),
            started.elapsed().as_secs_f64()
        );
    }

    /// `cargo test -p kiai -- --ignored human_games --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn human_games_on_9x9_run_to_the_end() {
        human_games(9).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn human_games_on_19x19_run_to_the_end() {
        human_games(19).await;
    }

    async fn human_games(size: u8) {
        let kg = Arc::new(real_katago().await);
        let games = ["15k", "5k", "1d"].map(|rank| tokio::spawn(full_game(kg.clone(), size, rank)));
        for g in games {
            g.await.unwrap();
        }
    }

    #[tokio::test]
    async fn resign() {
        let (s, _) = session(fake(0.0), Mode::Instant).await;
        s.new_game(NewGame::default()).await.unwrap();
        let st = s.resign().await.unwrap();
        assert_eq!(
            st.result,
            Some(GameResult::Resign {
                winner: Color::White
            })
        );
    }

    // ---- online games (two sessions over a local iroh link) ----

    /// Host (Black) and guest (White), connected on this machine.
    async fn online_pair(
        feedback: bool,
        mode: Mode,
    ) -> ((Session, Arc<Recorder>), (Session, Arc<Recorder>)) {
        let setup = net::GameSetup {
            size: 9,
            komi: 7.0,
            handicap: 0,
            host: Color::Black,
            feedback,
        };
        let invite = net::Invite::new(net::Network::Local).await.unwrap();
        let code = invite.code();
        let waiting = tokio::spawn(invite.wait(setup.clone()));
        let offer = net::join(&code, net::Network::Local).await.unwrap();
        let guest_link = offer.accept().await.unwrap();
        let host_link = waiting.await.unwrap().unwrap();
        let host = session(fake(10.0), mode).await;
        let guest = session(fake(10.0), mode).await;
        host.0
            .start_online(host_link, &setup, true, 50)
            .await
            .unwrap();
        guest
            .0
            .start_online(guest_link, &setup, false, 50)
            .await
            .unwrap();
        (host, guest)
    }

    /// Waits until `f` holds for `s`'s state.
    async fn until(s: &Session, f: impl Fn(&GameState) -> bool) -> GameState {
        for _ in 0..500 {
            let st = s.state().await.unwrap();
            if f(&st) {
                return st;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("condition not reached: {:?}", s.state().await.unwrap());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn online_moves_reach_the_friend_and_each_side_rates_its_own() {
        let ((host, hrec), (guest, grec)) = online_pair(true, Mode::Instant).await;
        assert_eq!(guest.state().await.unwrap().human, Color::White);
        assert_eq!(
            guest.play(p(2, 2)).await,
            Err(SessionError::NotYourTurn),
            "Black moves first"
        );

        host.play(p(4, 4)).await.unwrap(); // E5
        let st = until(&guest, |s| s.move_number == 1).await;
        assert_eq!(st.stones[4][4], Some(Color::Black));
        guest.play(p(0, 0)).await.unwrap(); // A9: loses 10 points
        until(&host, |s| s.move_number == 2).await;
        until(&guest, |s| s.ratings.len() == 1).await;
        until(&host, |s| s.ratings.len() == 1).await;

        assert_eq!(hrec.rated()[0].rating.grade, Grade::Excellent);
        assert_eq!(grec.rated()[0].rating.grade, Grade::Blunder);
        assert_eq!(grec.rated()[0].move_number, 2);
        // Nobody played for the friend, and nothing was taken back.
        let st = host.state().await.unwrap();
        assert_eq!(st.move_number, 2);
        assert!(st.online.as_ref().unwrap().connected);
        assert_eq!(host.undo().await.unwrap_err(), SessionError::Online);
        assert!(hrec.errors().is_empty() && grec.errors().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn online_without_feedback_rates_nothing() {
        let ((host, hrec), (guest, grec)) = online_pair(false, Mode::Instant).await;
        host.play(p(0, 0)).await.unwrap();
        until(&guest, |s| s.move_number == 1).await;
        guest.play(p(1, 1)).await.unwrap();
        let st = until(&host, |s| s.move_number == 2).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(hrec.rated().is_empty() && grec.rated().is_empty());
        assert!(st.heartbeat.is_none() && !st.urgent);
        assert!(!st.online.unwrap().feedback);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn online_delayed_feedback_waits_for_the_friend() {
        let ((host, hrec), (guest, _)) = online_pair(true, Mode::Delayed).await;
        host.play(p(0, 0)).await.unwrap();
        until(&host, |s| s.ratings.len() == 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(hrec.rated().is_empty(), "cue waits for the reply");
        until(&guest, |s| s.move_number == 1).await;
        guest.play(p(4, 4)).await.unwrap();
        until(&host, |s| s.move_number == 2).await;
        for _ in 0..100 {
            if !hrec.rated().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(hrec.rated().len(), 1);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn online_resign_and_two_passes_end_the_game_on_both_sides() {
        let ((host, _), (guest, _)) = online_pair(false, Mode::Instant).await;
        host.pass().await.unwrap();
        until(&guest, |s| s.move_number == 1).await;
        guest.pass().await.unwrap();
        // The fake KataGo gives no ownership, so the host's count fails and
        // both keep the plain area score.
        let h = until(&host, |s| s.result.is_some() && !s.counting).await;
        let g = until(&guest, |s| s.result.is_some() && !s.counting).await;
        assert_eq!(h.result, g.result);

        let ((host, _), (guest, grec)) = online_pair(false, Mode::Instant).await;
        host.resign().await.unwrap();
        let g = until(&guest, |s| s.result.is_some()).await;
        assert!(matches!(
            g.result,
            Some(GameResult::Resign {
                winner: Color::White
            })
        ));
        assert!(grec.errors().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn online_friend_leaving_is_reported() {
        let ((host, _), (guest, grec)) = online_pair(false, Mode::Instant).await;
        host.new_game(NewGame::default()).await.unwrap(); // leaves the online game
        let st = until(&guest, |s| !s.online.as_ref().unwrap().connected).await;
        assert!(st.result.is_none());
        assert_eq!(grec.errors().len(), 1);
        guest.play(p(4, 4)).await.unwrap_err();
    }
}
