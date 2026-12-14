//! Reviewing a finished (or loaded) game: KataGo analyses every position,
//! both players' moves are rated, and the user can try variations.
//!
//! The [`SgfTree`] is the review tree, so comments, unknown properties and
//! variations of a loaded file survive a save. Next to it, each node keeps
//! KataGo's analysis of the position after it. Ratings are not stored: they
//! are computed from the analyses with the *current* feedback config, so
//! changed thresholds apply at once.
//!
//! Analysis runs per line (root → node), one KataGo query asking only for
//! the positions that are still missing. Nodes without a move (comments
//! only) share the position, and so the analysis, of their parent.

use crate::session::{Event, Session, SessionError};
use coach::summary::{PlayerSummary, summarize};
use coach::{FeedbackConfig, MoveRating};
use engine::{Engine, Query, Response};
use go_core::sgf::{self, GameInfo, SgfTree};
use go_core::{Color, Game, Move, Point, Setup, from_gtp, to_gtp};
use serde::Serialize;
use std::collections::BTreeSet;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Marks the text Kiai adds to a node's `C` comment, so a later save
/// replaces it instead of adding a second copy.
const COMMENT_MARK: &str = "[Kiai] ";

/// Application name written to `AP`.
const APP: &str = concat!("Kiai:", env!("CARGO_PKG_VERSION"));

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReviewError {
    #[error("no game to review")]
    NoReview,
    #[error(transparent)]
    Sgf(#[from] sgf::SgfError),
    #[error(transparent)]
    Game(#[from] go_core::GameError),
    #[error("{0}")]
    Other(String),
}

impl From<SessionError> for ReviewError {
    fn from(e: SessionError) -> Self {
        ReviewError::Other(e.to_string())
    }
}

/// One node as the UI sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeView {
    pub id: usize,
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// Moves played up to and including this node.
    pub move_number: usize,
    pub color: Option<Color>,
    /// `None` for a pass or a node without a move.
    pub point: Option<Point>,
    /// GTP vertex, `"pass"`, or `None` without a move.
    pub gtp: Option<String>,
    pub rating: Option<MoveRating>,
    /// Black's score lead and win rate after this node, once analysed.
    pub score_lead: Option<f64>,
    pub winrate: Option<f64>,
    /// The file's own comment (without Kiai's generated text).
    pub comment: Option<String>,
}

/// KataGo's suggestion for the position at the cursor.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub gtp: String,
    pub point: Option<Point>,
    /// Principal variation (GTP vertices).
    pub pv: Vec<String>,
    /// Black's score lead after the suggested move.
    pub score_lead: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Positions analysed / requested by the main-line analysis.
    pub done: usize,
    pub total: usize,
    /// Any analysis (main line or variation) is running.
    pub running: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewInfo {
    pub size: u8,
    pub komi: f32,
    pub black: Option<String>,
    pub white: Option<String>,
    pub black_rank: Option<String>,
    pub white_rank: Option<String>,
    pub result: Option<String>,
    pub date: Option<String>,
}

/// Everything the review screen renders.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewState {
    pub info: ReviewInfo,
    /// The file the game came from or was saved to.
    pub file: Option<String>,
    /// The color the user played, for reviews of their own games.
    pub human: Option<Color>,
    /// Every node of the tree, indexed by id.
    pub nodes: Vec<NodeView>,
    pub main_line: Vec<usize>,
    pub cursor: usize,
    /// Root → cursor → (first children) → end: the line the graph shows.
    pub line: Vec<usize>,
    /// `stones[y][x]` at the cursor.
    pub stones: Vec<Vec<Option<Color>>>,
    pub to_move: Color,
    pub last_move: Option<Point>,
    /// Ownership at the cursor, row-major, +1 = Black, −1 = White.
    pub ownership: Option<Vec<f64>>,
    pub suggestion: Option<Suggestion>,
    /// Summary of the main line: [Black, White].
    pub summary: [PlayerSummary; 2],
    pub progress: Progress,
}

#[derive(Default, Clone)]
struct NodeData {
    analysis: Option<Response>,
}

struct Review {
    tree: SgfTree,
    data: Vec<NodeData>,
    info: GameInfo,
    setup: Setup,
    cursor: usize,
    file: Option<String>,
    human: Option<Color>,
    visits: u32,
    /// Bumped when the review is replaced; older analyses are dropped.
    generation: u64,
    query_seq: u64,
    /// Ids of running queries.
    running: BTreeSet<String>,
    main_done: usize,
    main_total: usize,
}

impl Review {
    fn new(
        tree: SgfTree,
        human: Option<Color>,
        file: Option<String>,
        visits: u32,
    ) -> Result<Self, ReviewError> {
        let info = GameInfo::read(tree.root())?;
        let setup = sgf::setup(tree.root(), info.size)?;
        // Validates the setup (stones on the board).
        Game::with_setup(info.size, info.komi, setup.clone())?;
        let data = vec![NodeData::default(); tree.nodes.len()];
        Ok(Review {
            tree,
            data,
            info,
            setup,
            cursor: 0,
            file,
            human,
            visits,
            generation: 0,
            query_seq: 0,
            running: BTreeSet::new(),
            main_done: 0,
            main_total: 0,
        })
    }

    fn mv(&self, id: usize) -> Option<(Color, Move)> {
        sgf::node_move(&self.tree.nodes[id], self.info.size)
            .ok()
            .flatten()
    }

    /// The game after the moves on the path to `id`. Fails on illegal moves
    /// and on setup stones after the root, which Kiai does not support.
    fn game_at(&self, id: usize) -> Result<Game, ReviewError> {
        let mut g = Game::with_setup(self.info.size, self.info.komi, self.setup.clone())?;
        for &n in &self.tree.path_to(id)[1..] {
            if sgf::has_setup(&self.tree.nodes[n]) {
                return Err(ReviewError::Other(
                    "setup stones in the middle of a game are not supported".into(),
                ));
            }
            if let Some((c, mv)) = self.mv(n) {
                g.apply(c, mv)?;
            }
        }
        Ok(g)
    }

    /// The longest prefix of the path to `id` that is a legal game, and the
    /// move count (turn) of every node on it.
    fn playable_path(&self, id: usize) -> (Vec<usize>, Vec<usize>) {
        let path = self.tree.path_to(id);
        let mut turns = Vec::with_capacity(path.len());
        let mut g = match Game::with_setup(self.info.size, self.info.komi, self.setup.clone()) {
            Ok(g) => g,
            Err(_) => return (vec![0], vec![0]),
        };
        let mut ok = vec![0];
        turns.push(0);
        for &n in &path[1..] {
            if sgf::has_setup(&self.tree.nodes[n]) {
                break;
            }
            if let Some((c, mv)) = self.mv(n) {
                if g.apply(c, mv).is_err() {
                    break;
                }
            }
            ok.push(n);
            turns.push(g.move_count());
        }
        (ok, turns)
    }

    fn turn_of(&self, id: usize) -> usize {
        self.tree.path_to(id)[1..]
            .iter()
            .filter(|&&n| self.mv(n).is_some())
            .count()
    }

    /// The line the graph shows: root → cursor, then first children.
    fn line(&self) -> Vec<usize> {
        let mut line = self.tree.path_to(self.cursor);
        while let Some(&c) = self.tree.nodes[*line.last().expect("non-empty")]
            .children
            .first()
        {
            line.push(c);
        }
        line
    }

    fn rating(&self, cfg: &FeedbackConfig, id: usize) -> Option<MoveRating> {
        let (color, mv) = self.mv(id)?;
        let parent = self.tree.nodes[id].parent?;
        let before = self.data[parent].analysis.as_ref()?;
        let after = self.data[id].analysis.as_ref()?;
        let gtp = match mv {
            Move::Play { point } => to_gtp(point, self.info.size),
            Move::Pass => "pass".into(),
        };
        Some(coach::rate(cfg, self.info.size, color, &gtp, before, after))
    }

    fn user_comment(&self, id: usize) -> Option<String> {
        let c = strip_generated(self.tree.nodes[id].get("C")?);
        (!c.trim().is_empty()).then(|| c.to_string())
    }

    fn state(&self, cfg: &FeedbackConfig) -> ReviewState {
        let size = self.info.size;
        let nodes: Vec<NodeView> = (0..self.tree.nodes.len())
            .map(|id| {
                let n = &self.tree.nodes[id];
                let mv = self.mv(id);
                let analysis = self.data[id].analysis.as_ref();
                NodeView {
                    id,
                    parent: n.parent,
                    children: n.children.clone(),
                    move_number: self.turn_of(id),
                    color: mv.map(|(c, _)| c),
                    point: match mv {
                        Some((_, Move::Play { point })) => Some(point),
                        _ => None,
                    },
                    gtp: mv.map(|(_, m)| match m {
                        Move::Play { point } => to_gtp(point, size),
                        Move::Pass => "pass".into(),
                    }),
                    rating: self.rating(cfg, id),
                    score_lead: analysis.map(|a| a.root_info.score_lead),
                    winrate: analysis.map(|a| a.root_info.winrate),
                    comment: self.user_comment(id),
                }
            })
            .collect();
        let main_line = self.tree.main_line();
        let main_ratings: Vec<(usize, &MoveRating)> = main_line
            .iter()
            .filter_map(|&id| {
                nodes[id]
                    .rating
                    .as_ref()
                    .map(|r| (nodes[id].move_number, r))
            })
            .collect();
        let summary = summarize(cfg, size, &main_ratings);
        let game = self.game_at(self.cursor).ok();
        let analysis = self.data[self.cursor].analysis.as_ref();
        let suggestion = analysis.and_then(|a| {
            let best = a.best()?;
            Some(Suggestion {
                gtp: best.mv.clone(),
                point: from_gtp(&best.mv, size).ok().flatten(),
                pv: best.pv.clone(),
                score_lead: best.score_lead,
            })
        });
        ReviewState {
            info: ReviewInfo {
                size,
                komi: self.info.komi,
                black: self.info.black.clone(),
                white: self.info.white.clone(),
                black_rank: self.info.black_rank.clone(),
                white_rank: self.info.white_rank.clone(),
                result: self.info.result.clone(),
                date: self.info.date.clone(),
            },
            file: self.file.clone(),
            human: self.human,
            line: self.line(),
            main_line,
            cursor: self.cursor,
            stones: game.as_ref().map_or_else(
                || vec![vec![None; size.into()]; size.into()],
                |g| g.board().rows(),
            ),
            to_move: game.as_ref().map_or(Color::Black, Game::to_move),
            last_move: match game.as_ref().and_then(Game::last_move) {
                Some((_, Move::Play { point })) => Some(point),
                _ => None,
            },
            ownership: analysis.and_then(|a| a.ownership.clone()),
            suggestion,
            summary,
            nodes,
            progress: Progress {
                done: self.main_done,
                total: self.main_total,
                running: !self.running.is_empty(),
            },
        }
    }

    /// Writes ratings into the tree (`C`, `V`, private `KG`/`KL`) and
    /// returns the SGF text.
    fn write_sgf(&mut self, cfg: &FeedbackConfig) -> String {
        for id in 0..self.tree.nodes.len() {
            let rating = self.rating(cfg, id);
            let lead = self.data[id]
                .analysis
                .as_ref()
                .map(|a| a.root_info.score_lead);
            let user = self.user_comment(id);
            let node = &mut self.tree.nodes[id];
            let generated = rating.as_ref().map(|r| generated_comment(r, lead));
            let comment = match (user, generated) {
                (Some(u), Some(g)) => vec![format!("{u}\n\n{g}")],
                (Some(u), None) => vec![u],
                (None, Some(g)) => vec![g],
                (None, None) => vec![],
            };
            node.set("C", comment);
            node.set("V", lead.map(|l| format!("{l:.1}")).into_iter().collect());
            node.set(
                "KG",
                rating
                    .as_ref()
                    .map(|r| r.grade.name().to_string())
                    .into_iter()
                    .collect(),
            );
            node.set(
                "KL",
                rating
                    .as_ref()
                    .map(|r| format!("{:.2}", r.point_loss))
                    .into_iter()
                    .collect(),
            );
        }
        sgf::write(std::slice::from_ref(&self.tree))
    }
}

/// The file's own comment without Kiai's generated block.
fn strip_generated(c: &str) -> &str {
    if c.starts_with(COMMENT_MARK) {
        return "";
    }
    match c.find(&format!("\n\n{COMMENT_MARK}")) {
        Some(i) => &c[..i],
        None => c,
    }
}

/// KaTrain-style comment text for a rated move.
fn generated_comment(r: &MoveRating, black_lead: Option<f64>) -> String {
    let mut s = format!(
        "{COMMENT_MARK}{} {}: {}",
        r.player.letter(),
        r.mv,
        capitalize(r.grade.name())
    );
    if r.point_loss >= 0.05 {
        s.push_str(&format!(", {:.1} points lost", r.point_loss));
    }
    if let Some(best) = r.best.as_ref().filter(|b| **b != r.mv) {
        s.push_str(&format!(". KataGo preferred {best}"));
    }
    if let Some(l) = black_lead {
        let (who, by) = if l >= 0.0 { ("B", l) } else { ("W", -l) };
        s.push_str(&format!(". Score: {who}+{by:.1}"));
    }
    s
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Today's date as `YYYY-MM-DD` (UTC), for `DT`.
fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// An SGF tree for a game played in Kiai.
pub fn tree_from_game(game: &Game, human: Color, opponent: &str) -> SgfTree {
    let mut tree = SgfTree::default();
    let (black, white) = match human {
        Color::Black => ("You".to_string(), opponent.to_string()),
        Color::White => (opponent.to_string(), "You".to_string()),
    };
    GameInfo {
        size: game.size(),
        komi: game.komi(),
        black: Some(black),
        white: Some(white),
        result: game.result().map(|r| sgf::result_string(&r)),
        date: Some(today()),
        ..GameInfo::default()
    }
    .write_to(tree.root_mut(), APP);
    tree.root_mut().set("RU", vec!["Chinese".into()]);
    sgf::write_setup(tree.root_mut(), game.setup());
    let mut at = 0;
    for (c, mv) in game.moves() {
        at = tree.add_child(at, sgf::move_props(c, mv));
    }
    tree
}

/// The review, shared between Tauri commands and analysis tasks.
#[derive(Clone)]
pub struct Reviewer {
    inner: Arc<Mutex<Option<Review>>>,
    session: Session,
    generation: Arc<std::sync::atomic::AtomicU64>,
    /// Analyses spawned but not finished (counted before they start, so
    /// the state never shows "idle" in between).
    queued: Arc<std::sync::atomic::AtomicUsize>,
}

impl Reviewer {
    pub fn new(session: Session) -> Self {
        Reviewer {
            inner: Arc::default(),
            session,
            generation: Arc::default(),
            queued: Arc::default(),
        }
    }

    async fn emit(&self) {
        if let Ok(s) = self.state().await {
            self.session.sink().emit(Event::Review(Box::new(s)));
        }
    }

    pub async fn state(&self) -> Result<ReviewState, ReviewError> {
        let cfg = self.session.feedback().await;
        let inner = self.inner.lock().await;
        let mut s = inner.as_ref().ok_or(ReviewError::NoReview)?.state(&cfg);
        s.progress.running |= self.queued.load(std::sync::atomic::Ordering::SeqCst) > 0;
        Ok(s)
    }

    /// Starts reviewing `tree` (replacing any current review) and analyses
    /// its main line.
    pub async fn open(
        &self,
        tree: SgfTree,
        human: Option<Color>,
        file: Option<String>,
        visits: u32,
    ) -> Result<ReviewState, ReviewError> {
        let mut review = Review::new(tree, human, file, visits)?;
        let generation = self
            .generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        review.generation = generation;
        let old = self.inner.lock().await.replace(review);
        if let Some(old) = old {
            if let Ok(e) = self.session.engine().await {
                for id in &old.running {
                    e.terminate(id);
                }
            }
        }
        let main_end = *self
            .inner
            .lock()
            .await
            .as_ref()
            .expect("just set")
            .tree
            .main_line()
            .last()
            .expect("non-empty");
        self.spawn_analysis(main_end, true);
        let s = self.state().await?;
        self.session.sink().emit(Event::Review(Box::new(s.clone())));
        Ok(s)
    }

    /// Reviews the game in progress (or just finished) in the session.
    pub async fn open_current_game(&self, visits: u32) -> Result<ReviewState, ReviewError> {
        let (game, opts) = self.session.game().await.ok_or(ReviewError::NoReview)?;
        let opponent = match opts.strength {
            coach::AiStrength::Full => "KataGo".to_string(),
            coach::AiStrength::Rank { rank } => format!("KataGo ({rank})"),
        };
        let tree = tree_from_game(&game, opts.human, &opponent);
        self.open(tree, Some(opts.human), None, visits).await
    }

    /// Opens the first game of an SGF file. Returns the state and how many
    /// games the file holds.
    pub async fn open_file(
        &self,
        path: &str,
        visits: u32,
    ) -> Result<(ReviewState, usize), ReviewError> {
        let bytes = std::fs::read(path).map_err(|e| ReviewError::Other(format!("{path}: {e}")))?;
        let mut games = sgf::parse(&bytes)?;
        let count = games.len();
        let tree = games.swap_remove(0);
        Ok((
            self.open(tree, None, Some(path.to_string()), visits)
                .await?,
            count,
        ))
    }

    pub async fn save(&self, path: &str) -> Result<ReviewState, ReviewError> {
        let cfg = self.session.feedback().await;
        {
            let mut inner = self.inner.lock().await;
            let r = inner.as_mut().ok_or(ReviewError::NoReview)?;
            let text = r.write_sgf(&cfg);
            std::fs::write(path, text).map_err(|e| ReviewError::Other(format!("{path}: {e}")))?;
            r.file = Some(path.to_string());
        }
        self.emit().await;
        self.state().await
    }

    pub async fn goto(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.as_mut().ok_or(ReviewError::NoReview)?;
            if id >= r.tree.nodes.len() {
                return Err(ReviewError::Other(format!("no node {id}")));
            }
            r.game_at(id)?;
            r.cursor = id;
        }
        self.emit().await;
        self.state().await
    }

    /// Plays a move at the cursor: follows an existing child with that move
    /// or adds a new variation, then analyses it.
    pub async fn play(&self, mv: Move) -> Result<ReviewState, ReviewError> {
        let target = {
            let mut inner = self.inner.lock().await;
            let r = inner.as_mut().ok_or(ReviewError::NoReview)?;
            let mut game = r.game_at(r.cursor)?;
            let color = game.to_move();
            game.apply(color, mv)?; // legality
            let existing = r.tree.nodes[r.cursor]
                .children
                .iter()
                .copied()
                .find(|&c| r.mv(c) == Some((color, mv)));
            let id = match existing {
                Some(c) => c,
                None => {
                    let id = r.tree.add_child(r.cursor, sgf::move_props(color, mv));
                    r.data.push(NodeData::default());
                    id
                }
            };
            r.cursor = id;
            id
        };
        self.spawn_analysis(target, false);
        self.emit().await;
        self.state().await
    }

    /// Removes a variation (a node and everything after it). The root
    /// cannot be removed.
    pub async fn delete(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.as_mut().ok_or(ReviewError::NoReview)?;
            let parent = r
                .tree
                .nodes
                .get(id)
                .and_then(|n| n.parent)
                .ok_or_else(|| ReviewError::Other("cannot delete the root".into()))?;
            r.tree.nodes[parent].children.retain(|&c| c != id);
            r.tree.nodes[id].parent = None; // detached: no longer written
            if r.tree.path_to(r.cursor).first() != Some(&0) {
                r.cursor = parent;
            }
        }
        self.emit().await;
        self.state().await
    }

    /// Makes `id` the first child of its parent (main line there).
    pub async fn promote(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.as_mut().ok_or(ReviewError::NoReview)?;
            let parent = r
                .tree
                .nodes
                .get(id)
                .and_then(|n| n.parent)
                .ok_or_else(|| ReviewError::Other("the root has no siblings".into()))?;
            let children = &mut r.tree.nodes[parent].children;
            children.retain(|&c| c != id);
            children.insert(0, id);
        }
        self.emit().await;
        self.state().await
    }

    pub async fn close(&self) {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if let Some(old) = self.inner.lock().await.take() {
            if let Ok(e) = self.session.engine().await {
                for id in &old.running {
                    e.terminate(id);
                }
            }
        }
    }

    fn spawn_analysis(&self, leaf: usize, main: bool) {
        use std::sync::atomic::Ordering;
        let this = self.clone();
        self.queued.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            let result = this.analyze(leaf, main).await;
            this.queued.fetch_sub(1, Ordering::SeqCst);
            if let Err(e) = result {
                log::warn!("review analysis failed: {e}");
                this.session.sink().emit(Event::Error {
                    message: format!("Review analysis failed: {e}"),
                });
            }
            // Final state with the updated "running" flag.
            this.emit().await;
        });
    }

    /// Analyses the positions on the path to `leaf` that have no analysis yet.
    async fn analyze(&self, leaf: usize, main: bool) -> Result<(), ReviewError> {
        let engine: Arc<dyn Engine> = self.session.engine().await?;
        let (query, generation, path, turns) = {
            let mut inner = self.inner.lock().await;
            let Some(r) = inner.as_mut() else {
                return Ok(());
            };
            let (path, turns) = r.playable_path(leaf);
            let missing: BTreeSet<usize> = path
                .iter()
                .zip(&turns)
                .filter(|(id, _)| r.data[**id].analysis.is_none())
                .map(|(_, &t)| t)
                .collect();
            if missing.is_empty() {
                return Ok(());
            }
            r.query_seq += 1;
            let id = format!("r{}-{}", r.generation, r.query_seq);
            let end = *path.last().expect("root at least");
            let game = r.game_at(end)?;
            let mut q = Query::for_game(id.clone(), &game)
                .turns(missing.iter().copied().collect())
                .visits(r.visits);
            q.include_ownership = true;
            r.running.insert(id);
            if main {
                r.main_done = 0;
                r.main_total = missing.len();
            }
            (q, r.generation, path, turns)
        };
        let qid = query.id.clone();
        let mut stream = engine
            .analyze(query)
            .map_err(|e| ReviewError::Other(e.to_string()))?;
        let mut result = Ok(());
        while let Some(item) = stream.recv().await {
            let resp = match item {
                Ok(r) if !r.is_during_search => r,
                Ok(_) => continue,
                Err(e) => {
                    result = Err(ReviewError::Other(e.to_string()));
                    break;
                }
            };
            {
                let mut inner = self.inner.lock().await;
                let Some(r) = inner.as_mut().filter(|r| r.generation == generation) else {
                    return Ok(()); // review replaced
                };
                for (id, &t) in path.iter().zip(&turns) {
                    if t == resp.turn_number && r.data[*id].analysis.is_none() {
                        r.data[*id].analysis = Some(resp.clone());
                    }
                }
                if main {
                    r.main_done += 1;
                }
            }
            self.emit().await;
        }
        if let Some(r) = self
            .inner
            .lock()
            .await
            .as_mut()
            .filter(|r| r.generation == generation)
        {
            r.running.remove(&qid);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::{EventSink, Timing};
    use engine::{FakeEngine, MoveInfo, RootInfo};
    use std::sync::Mutex as StdMutex;
    use std::time::Duration;

    #[derive(Default)]
    struct Recorder(StdMutex<Vec<Event>>);
    impl EventSink for Recorder {
        fn emit(&self, e: Event) {
            self.0.lock().unwrap().push(e);
        }
    }

    /// Black's score lead after turn `t`: every move at the 1-1 point
    /// ("A9"/"aa" on 9x9) loses 5 points for its player; anything else is even.
    fn fake() -> FakeEngine {
        FakeEngine::new(|q: &Query| {
            let played: Vec<&str> = q.moves.iter().map(|m| m[1].as_str()).collect();
            Ok(q.analyze_turns
                .clone()
                .unwrap()
                .iter()
                .map(|&t| {
                    let lead: f64 = played[..t]
                        .iter()
                        .enumerate()
                        .filter(|(_, m)| **m == "A9")
                        .map(|(i, _)| if q.moves[i][0] == "B" { -5.0 } else { 5.0 })
                        .sum();
                    let to_move = q.moves.get(t).map_or_else(
                        || if t % 2 == 0 { "B" } else { "W" }.to_string(),
                        |m| m[0].clone(),
                    );
                    Response {
                        id: String::new(),
                        turn_number: t,
                        is_during_search: false,
                        move_infos: vec![MoveInfo {
                            mv: "E5".into(),
                            visits: 50,
                            winrate: 0.5,
                            score_lead: lead,
                            prior: 0.3,
                            order: 0,
                            pv: vec!["E5".into(), "C3".into()],
                        }],
                        root_info: RootInfo {
                            winrate: 0.5,
                            score_lead: lead,
                            visits: 50,
                            current_player: to_move,
                        },
                        policy: None,
                        ownership: q.include_ownership.then(|| vec![0.5; 81]),
                    }
                })
                .collect())
        })
    }

    async fn reviewer(engine: FakeEngine) -> (Reviewer, Arc<Recorder>) {
        let rec = Arc::new(Recorder::default());
        let s = Session::new(
            rec.clone(),
            FeedbackConfig::default(),
            Timing {
                ai_delay: Duration::ZERO,
            },
        );
        s.set_engine(Arc::new(engine)).await;
        (Reviewer::new(s), rec)
    }

    fn rec_last_review(rec: &Recorder) -> ReviewState {
        rec.0
            .lock()
            .unwrap()
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::Review(s) => Some((**s).clone()),
                _ => None,
            })
            .expect("a review event")
    }

    async fn done(r: &Reviewer) -> ReviewState {
        for _ in 0..500 {
            let s = r.state().await.unwrap();
            if !s.progress.running {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        panic!("analysis did not finish");
    }

    const GAME: &[u8] = b"(;GM[1]FF[4]SZ[9]KM[7]PB[Alice]PW[Bob]C[Game comment]\
        ;B[ee];W[aa]C[Ouch];B[cc](;W[gg];B[gc])(;W[cg]))";

    #[tokio::test]
    async fn analyses_main_line_and_rates_both_players() {
        let engine = fake();
        let probe = engine.clone();
        let (r, rec) = reviewer(engine).await;
        let tree = sgf::parse(GAME).unwrap().remove(0);
        r.open(tree, None, None, 50).await.unwrap();
        let s = done(&r).await;
        assert_eq!(probe.queries().len(), 1, "one query for the main line");
        assert_eq!(
            probe.queries()[0].analyze_turns,
            Some(vec![0, 1, 2, 3, 4, 5])
        );
        assert_eq!(s.main_line.len(), 6);
        assert_eq!((s.progress.done, s.progress.total), (6, 6));
        let aa = &s.nodes[s.main_line[2]];
        assert_eq!(aa.gtp.as_deref(), Some("A9"));
        let r2 = aa.rating.as_ref().unwrap();
        assert_eq!(r2.player, Color::White);
        assert_eq!(r2.grade, coach::Grade::Blunder, "5 points on 9x9");
        assert_eq!(aa.comment.as_deref(), Some("Ouch"));
        let [b, w] = &s.summary;
        assert_eq!((b.moves, w.moves), (3, 2));
        assert_eq!(w.biggest_mistakes[0].move_number, 2);
        assert!(b.accuracy.unwrap() > w.accuracy.unwrap());
        assert!(s.ownership.is_some(), "root position has ownership");
        tokio::time::sleep(Duration::from_millis(10)).await;
        let last = rec_last_review(&rec);
        assert!(
            !last.progress.running,
            "the UI learns that the analysis ended"
        );
        assert_eq!(s.suggestion.as_ref().unwrap().gtp, "E5");
    }

    #[tokio::test]
    async fn variations_are_added_followed_and_analysed_alone() {
        let engine = fake();
        let probe = engine.clone();
        let (r, _) = reviewer(engine).await;
        r.open(sgf::parse(GAME).unwrap().remove(0), None, None, 50)
            .await
            .unwrap();
        let s = done(&r).await;
        let after_b3 = s.main_line[3];
        r.goto(after_b3).await.unwrap();
        // W[gg] exists as the main line: followed, no new node.
        let s = r
            .play(Move::Play {
                point: Point::new(6, 6),
            })
            .await
            .unwrap();
        assert_eq!(s.cursor, s.main_line[4]);
        assert_eq!(s.nodes.len(), 7);
        // A new variation from the same position.
        r.goto(after_b3).await.unwrap();
        let s = r
            .play(Move::Play {
                point: Point::new(4, 2),
            })
            .await
            .unwrap();
        let new = s.cursor;
        assert_eq!(s.nodes.len(), 8);
        assert_eq!(s.nodes[after_b3].children.len(), 3);
        let s = done(&r).await;
        assert_eq!(
            probe.queries().last().unwrap().analyze_turns,
            Some(vec![4]),
            "only the new position"
        );
        assert!(s.nodes[new].rating.is_some());
        assert_eq!(s.line.last(), Some(&new));
        // Illegal: occupied point.
        assert!(
            r.play(Move::Play {
                point: Point::new(4, 4)
            })
            .await
            .is_err()
        );
        // Promote and delete.
        let s = r.promote(new).await.unwrap();
        assert_eq!(s.nodes[after_b3].children[0], new);
        assert_eq!(s.main_line.last(), Some(&new));
        let s = r.delete(new).await.unwrap();
        assert_eq!(s.cursor, after_b3, "cursor leaves the deleted branch");
        assert_eq!(s.nodes[after_b3].children.len(), 2);
    }

    #[tokio::test]
    async fn save_keeps_comments_and_adds_ratings_once() {
        let (r, _) = reviewer(fake()).await;
        r.open(sgf::parse(GAME).unwrap().remove(0), None, None, 50)
            .await
            .unwrap();
        done(&r).await;
        let dir = std::env::temp_dir().join(format!("kiai-review-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("g.sgf");
        let path = path.to_str().unwrap();
        r.save(path).await.unwrap();
        r.save(path).await.unwrap(); // twice: no duplicated text
        let t = sgf::parse(&std::fs::read(path).unwrap()).unwrap().remove(0);
        let aa = &t.nodes[t.main_line()[2]];
        let c = aa.get("C").unwrap();
        assert!(c.starts_with("Ouch\n\n[Kiai] W A9: Blunder"), "{c}");
        assert_eq!(c.matches("[Kiai]").count(), 1);
        assert_eq!(aa.get("KG"), Some("blunder"));
        assert_eq!(aa.get("V"), Some("5.0"));
        assert_eq!(t.root().get("PB"), Some("Alice"));
        assert_eq!(t.root().get("C"), Some("Game comment"));
        assert_eq!(
            t.nodes[t.main_line()[3]].children.len(),
            2,
            "variations kept"
        );
        // Reopened: the generated text is not shown as the user's comment.
        let (s, n) = r.open_file(path, 50).await.unwrap();
        assert_eq!(n, 1);
        assert_eq!(s.nodes[s.main_line[2]].comment.as_deref(), Some("Ouch"));
        assert_eq!(s.nodes[s.main_line[1]].comment, None);
    }

    #[tokio::test]
    async fn reviews_the_session_game_with_handicap() {
        let (r, _) = reviewer(fake()).await;
        let mut g = Game::with_handicap(9, 0.5, 2).unwrap();
        g.play(Point::new(4, 4)).unwrap();
        g.play(Point::new(0, 0)).unwrap();
        let tree = tree_from_game(&g, Color::Black, "KataGo (5k)");
        assert_eq!(tree.root().get("PW"), Some("KataGo (5k)"));
        assert_eq!(tree.root().get("HA"), Some("2"));
        r.open(tree, Some(Color::Black), None, 50).await.unwrap();
        let s = done(&r).await;
        assert_eq!(s.human, Some(Color::Black));
        assert_eq!(s.nodes[s.main_line[1]].color, Some(Color::White));
        let blunder = s.nodes[s.main_line[2]].rating.as_ref().unwrap();
        assert_eq!(
            (blunder.player, blunder.grade),
            (Color::Black, coach::Grade::Blunder)
        );
        assert_eq!(
            s.stones.iter().flatten().filter(|c| c.is_some()).count(),
            2,
            "cursor at root: handicap only"
        );
    }

    #[tokio::test]
    async fn opening_a_new_review_drops_the_old_analysis() {
        let slow = fake().final_delay(Duration::from_millis(40));
        let probe = slow.clone();
        let (r, _) = reviewer(slow).await;
        r.open(sgf::parse(GAME).unwrap().remove(0), None, None, 50)
            .await
            .unwrap();
        tokio::time::sleep(Duration::from_millis(5)).await;
        let other = b"(;SZ[9];B[cc])";
        r.open(sgf::parse(other).unwrap().remove(0), None, None, 50)
            .await
            .unwrap();
        let s = done(&r).await;
        assert_eq!(s.main_line.len(), 2);
        assert_eq!(probe.terminated().len(), 1, "old query stopped");
        assert!(s.nodes.iter().all(|n| n.score_lead == Some(0.0)));
    }

    #[test]
    fn dates_and_generated_comments() {
        let d = today();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
        assert_eq!(strip_generated("[Kiai] B D4: Good"), "");
        assert_eq!(strip_generated("Nice\n\n[Kiai] B D4: Good"), "Nice");
        assert_eq!(strip_generated("Plain"), "Plain");
    }

    /// Full review of a real game with real KataGo. Run with
    /// `KIAI_REVIEW_SGF=game.sgf cargo test -p kiai -- --ignored live_review --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn live_review_of_a_real_game() {
        let path = std::env::var("KIAI_REVIEW_SGF").expect("set KIAI_REVIEW_SGF");
        let dirs = crate::paths::Dirs {
            exe_dir: None,
            resource_dir: None,
            data_dir: std::env::temp_dir().join("kiai-live-test"),
        };
        let cfg = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu).unwrap();
        let kg = engine::KataGo::spawn(&cfg).unwrap();
        kg.wait_ready().await.unwrap();
        let rec = Arc::new(Recorder::default());
        let s = Session::new(rec.clone(), FeedbackConfig::default(), Timing::default());
        s.set_engine(Arc::new(kg)).await;
        let r = Reviewer::new(s);
        let started = std::time::Instant::now();
        r.open_file(&path, 100).await.unwrap();
        let mut st = r.state().await.unwrap();
        for _ in 0..6000 {
            st = r.state().await.unwrap();
            if !st.progress.running {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert!(!st.progress.running, "finished");
        eprintln!(
            "score at the start: B{:+.1}",
            st.nodes[0].score_lead.unwrap()
        );
        eprintln!(
            "{} positions in {:.1}s ({} review events)",
            st.progress.total,
            started.elapsed().as_secs_f64(),
            rec.0.lock().unwrap().len()
        );
        for p in &st.summary {
            eprintln!(
                "{:?}: accuracy {:.1}, avg loss {:.2}, grades {:?}",
                p.player,
                p.accuracy.unwrap(),
                p.average_point_loss.unwrap(),
                p.grades
            );
            for m in &p.biggest_mistakes {
                eprintln!(
                    "   move {} {}: -{:.1} (best {:?})",
                    m.move_number, m.mv, m.point_loss, m.best
                );
            }
        }
        assert!(st.nodes.iter().filter(|n| n.score_lead.is_some()).count() >= st.main_line.len());
        assert_eq!(st.ownership.as_ref().map(Vec::len), Some(361));
    }
}
