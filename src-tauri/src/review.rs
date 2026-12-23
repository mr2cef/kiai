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
use engine::{Query, Response};
use go_core::sgf::{self, GameInfo, SgfTree};
use go_core::{Color, Game, Move, Point, Setup, from_gtp, to_gtp};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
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

/// What a review looks at. Both are kept side by side, so switching between
/// the game and a file loses nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The game on the play screen.
    #[default]
    Game,
    /// An SGF file.
    File,
}

/// Reviews with variations that are not in a file yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Unsaved {
    pub game: bool,
    pub file: bool,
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
    pub source: Source,
    /// The open SGF file, also while the game is shown.
    pub open_file: Option<String>,
    pub unsaved: Unsaved,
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
    /// The other games of the file, before and after this one. They are not
    /// shown, but saving writes them back.
    others: [Vec<SgfTree>; 2],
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
    /// Changed by the user since it was opened or saved.
    unsaved: bool,
    /// For [`Source::Game`]: which game, and the nodes of its moves.
    game_id: u64,
    game_path: Vec<usize>,
}

/// The review of the game and of a file, and which one is shown.
#[derive(Default)]
struct Reviews {
    game: Option<Review>,
    file: Option<Review>,
    active: Source,
}

impl Reviews {
    fn slot(&mut self, source: Source) -> &mut Option<Review> {
        match source {
            Source::Game => &mut self.game,
            Source::File => &mut self.file,
        }
    }

    fn active(&self) -> Option<&Review> {
        match self.active {
            Source::Game => self.game.as_ref(),
            Source::File => self.file.as_ref(),
        }
    }

    fn active_mut(&mut self) -> Option<&mut Review> {
        self.slot(self.active).as_mut()
    }

    /// The review an analysis belongs to, unless it was replaced.
    fn by_generation(&mut self, generation: u64) -> Option<&mut Review> {
        [self.game.as_mut(), self.file.as_mut()]
            .into_iter()
            .flatten()
            .find(|r| r.generation == generation)
    }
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
            others: Default::default(),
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
            unsaved: false,
            game_id: 0,
            game_path: vec![0],
        })
    }

    fn add_move(&mut self, at: usize, color: Color, mv: Move) -> usize {
        self.data.push(NodeData::default());
        self.tree.add_child(at, sgf::move_props(color, mv))
    }

    fn child_with(&self, at: usize, color: Color, mv: Move) -> Option<usize> {
        self.tree.nodes[at]
            .children
            .iter()
            .copied()
            .find(|&c| self.mv(c) == Some((color, mv)))
    }

    /// Detaches a node and everything after it. The cursor leaves the branch.
    fn detach(&mut self, id: usize, parent: usize) {
        self.tree.nodes[parent].children.retain(|&c| c != id);
        self.tree.nodes[id].parent = None; // no longer written
        if self.tree.path_to(self.cursor).first() != Some(&0) {
            self.cursor = parent;
        }
    }

    fn make_first(&mut self, id: usize, parent: usize) {
        let children = &mut self.tree.nodes[parent].children;
        children.retain(|&c| c != id);
        children.insert(0, id);
    }

    /// Brings the review of a running game up to date. The user's variations
    /// stay. Moves the player took back go, unless a variation starts there.
    fn follow_game(&mut self, game: &Game) {
        let result = game.result().map(|r| sgf::result_string(&r));
        self.tree
            .root_mut()
            .set("RE", result.clone().into_iter().collect());
        self.info.result = result;

        let moves: Vec<(Color, Move)> = game.moves().collect();
        let same = self.game_path[1..]
            .iter()
            .zip(&moves)
            .take_while(|(id, m)| self.mv(**id) == Some(**m))
            .count();
        if same == moves.len() && same + 1 == self.game_path.len() {
            return;
        }
        let at_end = self.cursor == *self.game_path.last().expect("has the root");
        let old = self.game_path.split_off(same + 1);
        if let Some(&first) = old.first()
            && old.iter().all(|&n| self.tree.nodes[n].children.len() <= 1)
            && old
                .last()
                .is_some_and(|&n| self.tree.nodes[n].children.is_empty())
        {
            self.detach(first, self.game_path[same]);
        }
        for &(color, mv) in &moves[same..] {
            let at = *self.game_path.last().expect("has the root");
            let id = match self.child_with(at, color, mv) {
                Some(id) => id,
                None => self.add_move(at, color, mv),
            };
            self.make_first(id, at);
            self.game_path.push(id);
        }
        if at_end {
            self.cursor = *self.game_path.last().expect("has the root");
        }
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
            if let Some((c, mv)) = self.mv(n)
                && g.apply(c, mv).is_err()
            {
                break;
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
            // The reviewer fills in what lies outside this review.
            source: Source::File,
            open_file: None,
            unsaved: Unsaved::default(),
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
    /// returns the text of the whole file. What KataGo has not analysed keeps
    /// what the file says, e.g. the values of another program.
    fn write_sgf(&mut self, cfg: &FeedbackConfig) -> String {
        for id in 0..self.tree.nodes.len() {
            let Some(analysis) = &self.data[id].analysis else {
                continue;
            };
            let lead = analysis.root_info.score_lead;
            let rating = self.rating(cfg, id);
            let user = self.user_comment(id);
            let node = &mut self.tree.nodes[id];
            node.set("V", vec![format!("{lead:.1}")]);
            if let Some(r) = rating {
                let generated = generated_comment(&r, Some(lead));
                let comment = match user {
                    Some(u) => format!("{u}\n\n{generated}"),
                    None => generated,
                };
                node.set("C", vec![comment]);
                node.set("KG", vec![r.grade.name().to_string()]);
                node.set("KL", vec![format!("{:.2}", r.point_loss)]);
            }
        }
        let [before, after] = &self.others;
        let mut text = sgf::write(before);
        text.push_str(&sgf::write(std::slice::from_ref(&self.tree)));
        text.push_str(&sgf::write(after));
        text
    }
}

/// Replaces `path` in one step, so a crash or a full disk while writing
/// leaves the old file as it was.
fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    // A link stays a link: its target is replaced.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    let part = path.with_file_name(name);
    let written = (|| {
        let mut f = std::fs::File::create(&part)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        if let Ok(old) = std::fs::metadata(&path) {
            if old.permissions().readonly() {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            f.set_permissions(old.permissions())?;
        }
        drop(f);
        std::fs::rename(&part, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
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
    inner: Arc<Mutex<Reviews>>,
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
        let game_id = self.session.game_id().await;
        let inner = self.inner.lock().await;
        let mut s = inner.active().ok_or(ReviewError::NoReview)?.state(&cfg);
        s.source = inner.active;
        s.open_file = inner.file.as_ref().and_then(|r| r.file.clone());
        s.unsaved = Unsaved {
            // Variations of an earlier game are not asked about again.
            game: inner
                .game
                .as_ref()
                .is_some_and(|r| r.unsaved && r.game_id == game_id),
            file: inner.file.as_ref().is_some_and(|r| r.unsaved),
        };
        s.progress.running |= self.queued.load(std::sync::atomic::Ordering::SeqCst) > 0;
        Ok(s)
    }

    /// Starts reviewing `tree` as a file (replacing the last one) and
    /// analyses its main line.
    #[cfg(test)]
    async fn open(
        &self,
        tree: SgfTree,
        human: Option<Color>,
        file: Option<String>,
        visits: u32,
    ) -> Result<ReviewState, ReviewError> {
        self.put(Review::new(tree, human, file, visits)?, Source::File)
            .await
    }

    async fn put(&self, mut review: Review, source: Source) -> Result<ReviewState, ReviewError> {
        let generation = self
            .generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        review.generation = generation;
        let main_end = *review.tree.main_line().last().expect("non-empty");
        let old = {
            let mut inner = self.inner.lock().await;
            inner.active = source;
            inner.slot(source).replace(review)
        };
        if let Some(old) = old
            && let Ok(e) = self.session.engine().await
        {
            for id in &old.running {
                e.terminate(id);
            }
        }
        self.spawn_analysis(generation, main_end, true);
        let s = self.state().await?;
        self.session.sink().emit(Event::Review(Box::new(s.clone())));
        Ok(s)
    }

    /// Shows the review of the game in progress (or just finished). A review
    /// that exists already follows the game and keeps its variations.
    pub async fn open_current_game(&self, visits: u32) -> Result<ReviewState, ReviewError> {
        let current = self
            .session
            .current_game()
            .await
            .ok_or(ReviewError::NoReview)?;
        let follow = {
            let mut inner = self.inner.lock().await;
            match inner.game.as_mut().filter(|r| r.game_id == current.id) {
                Some(r) => {
                    r.visits = visits;
                    r.follow_game(&current.game);
                    inner.active = Source::Game;
                    true
                }
                None => false,
            }
        };
        if follow {
            return self.resume().await;
        }
        let tree = tree_from_game(&current.game, current.human, &current.opponent);
        let mut review = Review::new(tree, Some(current.human), None, visits)?;
        review.game_id = current.id;
        review.game_path = review.tree.main_line();
        if current.game.result().is_none() {
            // A running game opens at the latest move.
            review.cursor = *review.game_path.last().expect("has the root");
        }
        self.put(review, Source::Game).await
    }

    /// Shows the opened file again.
    pub async fn show_file(&self) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            if inner.file.is_none() {
                return Err(ReviewError::NoReview);
            }
            inner.active = Source::File;
        }
        self.resume().await
    }

    /// Analyses what is still missing in the shown review, e.g. new moves of
    /// a running game, or everything if KataGo was not ready before.
    async fn resume(&self) -> Result<ReviewState, ReviewError> {
        let (generation, main_end, idle) = {
            let inner = self.inner.lock().await;
            let r = inner.active().ok_or(ReviewError::NoReview)?;
            let end = *r.tree.main_line().last().expect("non-empty");
            (r.generation, end, r.running.is_empty())
        };
        if idle {
            self.spawn_analysis(generation, main_end, true);
        }
        self.emit().await;
        self.state().await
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
        let after = games.split_off(1);
        let tree = games.remove(0);
        let mut review = Review::new(tree, None, Some(path.to_string()), visits)?;
        review.others = [games, after];
        Ok((self.put(review, Source::File).await?, count))
    }

    pub async fn save(&self, path: &str) -> Result<ReviewState, ReviewError> {
        let cfg = self.session.feedback().await;
        {
            let mut inner = self.inner.lock().await;
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
            let text = r.write_sgf(&cfg);
            write_file(Path::new(path), &text)
                .map_err(|e| ReviewError::Other(format!("{path}: {e}")))?;
            r.file = Some(path.to_string());
            r.unsaved = false;
        }
        self.emit().await;
        self.state().await
    }

    pub async fn goto(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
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
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
            let mut game = r.game_at(r.cursor)?;
            let color = game.to_move();
            game.apply(color, mv)?; // legality
            let id = match r.child_with(r.cursor, color, mv) {
                Some(c) => c,
                None => {
                    r.unsaved = true;
                    r.add_move(r.cursor, color, mv)
                }
            };
            r.cursor = id;
            (r.generation, id)
        };
        self.spawn_analysis(target.0, target.1, false);
        self.emit().await;
        self.state().await
    }

    /// Removes a variation (a node and everything after it). The root
    /// cannot be removed.
    pub async fn delete(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
            let parent = r
                .tree
                .nodes
                .get(id)
                .and_then(|n| n.parent)
                .ok_or_else(|| ReviewError::Other("cannot delete the root".into()))?;
            r.detach(id, parent);
            r.unsaved = true;
        }
        self.emit().await;
        self.state().await
    }

    /// Makes `id` the first child of its parent (main line there).
    pub async fn promote(&self, id: usize) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
            let parent = r
                .tree
                .nodes
                .get(id)
                .and_then(|n| n.parent)
                .ok_or_else(|| ReviewError::Other("the root has no siblings".into()))?;
            r.make_first(id, parent);
            r.unsaved = true;
        }
        self.emit().await;
        self.state().await
    }

    fn spawn_analysis(&self, generation: u64, leaf: usize, main: bool) {
        use std::sync::atomic::Ordering;
        let this = self.clone();
        self.queued.fetch_add(1, Ordering::SeqCst);
        tokio::spawn(async move {
            let result = this.analyze(generation, leaf, main).await;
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
    /// Without KataGo it does nothing; `resume` catches up later.
    async fn analyze(&self, generation: u64, leaf: usize, main: bool) -> Result<(), ReviewError> {
        let Ok(engine) = self.session.engine().await else {
            return Ok(());
        };
        let (query, path, turns) = {
            let mut inner = self.inner.lock().await;
            let Some(r) = inner.by_generation(generation) else {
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
            (q, path, turns)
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
                let Some(r) = inner.by_generation(generation) else {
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
        if let Some(r) = self.inner.lock().await.by_generation(generation) {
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
                        human_policy: None,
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

    /// A new empty directory for a test.
    fn test_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("kiai-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn saving_keeps_the_other_games_of_the_file() {
        let (r, _) = reviewer(fake()).await;
        let path = test_dir("games").join("g.sgf");
        std::fs::write(
            &path,
            "(;SZ[9]PB[One];B[ee])(;SZ[13]PB[Two];B[aa](;W[bb])(;W[cc]))(;SZ[8:5]PB[Three])",
        )
        .unwrap();
        let (_, n) = r.open_file(path.to_str().unwrap(), 50).await.unwrap();
        assert_eq!(n, 3);
        done(&r).await;
        r.save(path.to_str().unwrap()).await.unwrap();
        let games = sgf::parse(&std::fs::read(&path).unwrap()).unwrap();
        let names: Vec<_> = games.iter().map(|g| g.root().get("PB").unwrap()).collect();
        assert_eq!(names, ["One", "Two", "Three"]);
        assert_eq!(games[1].nodes.len(), 4, "variations kept");
        assert_eq!(games[2].root().get("SZ"), Some("8:5"));
    }

    #[tokio::test]
    async fn saving_without_an_analysis_changes_no_values() {
        let (r, _) = reviewer(fake()).await;
        // An illegal move: KataGo never sees the nodes from there on.
        let text = b"(;SZ[9];B[ee];W[ee]V[3.2]KG[good]KL[1.00]C[Hm\n\n[Kiai\\] W E5: Good])";
        r.open(sgf::parse(text).unwrap().remove(0), None, None, 50)
            .await
            .unwrap();
        done(&r).await;
        let path = test_dir("values").join("g.sgf");
        r.save(path.to_str().unwrap()).await.unwrap();
        let t = sgf::parse(&std::fs::read(&path).unwrap())
            .unwrap()
            .remove(0);
        assert!(t.nodes[1].get("V").is_some(), "analysed");
        assert_eq!(t.nodes[2].get("V"), Some("3.2"));
        assert_eq!(t.nodes[2].get("KG"), Some("good"));
        assert_eq!(t.nodes[2].get("KL"), Some("1.00"));
        assert_eq!(t.nodes[2].get("C"), Some("Hm\n\n[Kiai] W E5: Good"));
    }

    #[test]
    fn a_failed_save_leaves_the_old_file() {
        let dir = test_dir("atomic");
        let path = dir.join("g.sgf");
        write_file(&path, "one").unwrap();
        write_file(&path, "two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let mut ro = std::fs::metadata(&path).unwrap().permissions();
        ro.set_readonly(true);
        std::fs::set_permissions(&path, ro).unwrap();
        assert!(write_file(&path, "three").is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no leftovers");
        assert!(write_file(&dir.join("no/such.sgf"), "x").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn saving_follows_a_link() {
        let dir = test_dir("link");
        std::fs::write(dir.join("real.sgf"), "old").unwrap();
        std::os::unix::fs::symlink(dir.join("real.sgf"), dir.join("g.sgf")).unwrap();
        write_file(&dir.join("g.sgf"), "new").unwrap();
        assert_eq!(std::fs::read(dir.join("real.sgf")).unwrap(), b"new");
        assert!(dir.join("g.sgf").is_symlink());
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

    async fn wait_for_ai(s: &Session, moves: usize) {
        for _ in 0..500 {
            let st = s.state().await.unwrap();
            if st.move_number == moves && !st.thinking {
                return;
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        panic!("the AI did not move");
    }

    fn point(x: u8, y: u8) -> Move {
        Move::Play {
            point: Point::new(x, y),
        }
    }

    /// The fake AI always plays E5, so it can reply once per game.
    #[tokio::test]
    async fn the_game_review_follows_the_game_and_keeps_variations() {
        let (r, _) = reviewer(fake()).await;
        let s = r.session.clone();
        s.new_game(crate::session::NewGame::default())
            .await
            .unwrap();
        r.open_current_game(50).await.unwrap();
        let st = done(&r).await;
        assert_eq!((st.source, st.main_line.len()), (Source::Game, 1));
        assert!(!st.unsaved.game);

        // A variation at the start, then the real game goes on.
        let own = r.play(point(2, 2)).await.unwrap();
        assert!(own.unsaved.game);
        r.goto(0).await.unwrap();
        s.play(Point::new(6, 6)).await.unwrap();
        wait_for_ai(&s, 2).await;
        r.open_current_game(50).await.unwrap();
        let st = done(&r).await;
        assert_eq!(st.nodes[0].children.len(), 2, "variation kept");
        assert_eq!(st.main_line.len(), 3, "the game is the main line");
        assert_eq!(st.nodes[st.main_line[1]].gtp.as_deref(), Some("G3"));
        assert!(st.main_line.iter().all(|&n| st.nodes[n].winrate.is_some()));
        assert_eq!(st.cursor, st.main_line[2], "stays at the latest move");

        // Moves taken back leave the review.
        s.undo().await.unwrap();
        let st = r.open_current_game(50).await.unwrap();
        assert_eq!(st.nodes[0].children, vec![own.cursor]);
        assert_eq!(st.cursor, 0);

        // A new game gets a review of its own.
        s.new_game(crate::session::NewGame::default())
            .await
            .unwrap();
        assert!(!r.state().await.unwrap().unsaved.game, "an earlier game");
        let st = r.open_current_game(50).await.unwrap();
        assert_eq!(st.nodes.len(), 1);
    }

    #[tokio::test]
    async fn game_and_file_are_kept_side_by_side() {
        let (r, _) = reviewer(fake()).await;
        assert!(r.show_file().await.is_err(), "no file yet");
        r.session
            .new_game(crate::session::NewGame::default())
            .await
            .unwrap();
        r.open_current_game(50).await.unwrap();
        r.play(point(2, 2)).await.unwrap();
        let tree = sgf::parse(GAME).unwrap().remove(0);
        let st = r.open(tree, None, Some("a.sgf".into()), 50).await.unwrap();
        assert_eq!(st.source, Source::File);
        assert_eq!(
            st.unsaved,
            Unsaved {
                game: true,
                file: false
            }
        );
        r.play(point(8, 8)).await.unwrap();

        let st = r.open_current_game(50).await.unwrap();
        assert_eq!((st.source, st.nodes.len()), (Source::Game, 2));
        assert_eq!(st.open_file.as_deref(), Some("a.sgf"));
        assert!(st.unsaved.file);
        let st = r.show_file().await.unwrap();
        assert_eq!(st.nodes.len(), 8, "the file's variation is still there");
        let st = done(&r).await;
        assert!(st.nodes[st.cursor].winrate.is_some());
    }

    #[tokio::test]
    async fn a_review_opened_before_katago_is_ready_catches_up() {
        let s = Session::new(
            Arc::new(Recorder::default()),
            FeedbackConfig::default(),
            Timing::default(),
        );
        let r = Reviewer::new(s.clone());
        let tree = sgf::parse(GAME).unwrap().remove(0);
        r.open(tree, None, None, 50).await.unwrap();
        assert!(done(&r).await.nodes[0].winrate.is_none());
        s.set_engine(Arc::new(fake())).await;
        r.show_file().await.unwrap();
        assert!(done(&r).await.nodes[0].winrate.is_some());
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
        let cfg =
            crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None, false).unwrap();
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
