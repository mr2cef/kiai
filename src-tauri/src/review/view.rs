//! What the review screen renders.

use super::record::Review;
use super::shared::SharedView;
use super::{ME, Source, Unsaved};
use coach::summary::{PlayerSummary, summarize};
use coach::{FeedbackConfig, Grade, MoveRating, rater};
use engine::Response;
use go_core::markup::{self, Markup, MoveNote, PositionNote};
use go_core::sgf::SgfTree;
use go_core::{Color, Game, Move, Point, from_gtp, to_gtp};
use serde::Serialize;
use std::collections::BTreeMap;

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
    pub name: Option<String>,
    pub move_note: Option<MoveNote>,
    pub position_note: Option<PositionNote>,
    pub hotspot: bool,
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

/// A move KataGo looked at in the position at the cursor.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub point: Point,
    pub visits: u32,
    /// What it costs the player to move, compared with KataGo's best move.
    pub point_loss: f64,
    pub winrate_loss: f64,
    pub grade: Grade,
    pub best: bool,
    /// Searched too little for its numbers to mean much.
    pub uncertain: bool,
}

/// From this many visits on a move's numbers are shown, as in KaTrain.
pub(super) const CERTAIN_VISITS: u32 = 25;

/// All moves KataGo looked at, the best one first.
fn candidates(cfg: &FeedbackConfig, size: u8, to_move: Color, a: &Response) -> Vec<Candidate> {
    let Some(top) = a.best() else {
        return Vec::new();
    };
    let sign = if to_move == Color::Black { 1.0 } else { -1.0 };
    let mut moves: Vec<_> = a.move_infos.iter().collect();
    moves.sort_by_key(|m| m.order);
    moves
        .into_iter()
        .filter_map(|m| {
            let point_loss = (sign * (top.score_lead - m.score_lead)).max(0.0);
            Some(Candidate {
                point: from_gtp(&m.mv, size).ok().flatten()?,
                visits: m.visits,
                point_loss,
                winrate_loss: (sign * (top.winrate - m.winrate)).max(0.0),
                grade: rater::grade_for_loss(cfg, size, point_loss),
                best: m.order == top.order,
                uncertain: m.order != top.order && m.visits < CERTAIN_VISITS,
            })
        })
        .collect()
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
    /// All game info properties of the file (`PB`, `EV`, …), for the editor.
    pub details: BTreeMap<String, String>,
}

/// Everything the review screen renders.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewState {
    pub source: Source,
    /// The open SGF file, also while the game is shown.
    pub open_file: Option<String>,
    /// Which other reviews can be shown.
    pub has_file: bool,
    pub has_shared: bool,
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
    /// Every move KataGo looked at here, the best one first.
    pub candidates: Vec<Candidate>,
    /// Summary of the main line: [Black, White].
    pub summary: [PlayerSummary; 2],
    pub progress: Progress,
    /// Marks, labels and lines at the cursor.
    pub markup: Markup,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Titles of all games in the file, and which one this is.
    pub games: Vec<String>,
    pub game_index: usize,
    /// Which review is shared with friends, also while another is shown.
    pub sharing: Option<Source>,
    /// Set while this review is shared with friends.
    pub shared: Option<SharedView>,
}

impl ReviewState {
    /// Leaves out everything KataGo thinks.
    pub(super) fn hide_analysis(&mut self) {
        for n in &mut self.nodes {
            n.rating = None;
            n.score_lead = None;
            n.winrate = None;
        }
        self.ownership = None;
        self.suggestion = None;
        self.candidates = Vec::new();
        for s in &mut self.summary {
            *s = summarize(&FeedbackConfig::default(), self.info.size, &[])
                .into_iter()
                .find(|e| e.player == s.player)
                .expect("one for each player");
        }
    }
}

/// Game info properties the editor offers.
pub(super) const DETAILS: [&str; 18] = [
    "GN", "PB", "BR", "BT", "PW", "WR", "WT", "KM", "RE", "DT", "EV", "RO", "PC", "RU", "TM", "OT",
    "SO", "GC",
];

/// How a game in a collection is called: its name, or its players.
fn title(tree: &SgfTree) -> String {
    let text = |id| tree.root().get(id).map(str::trim).filter(|s| !s.is_empty());
    match (text("GN"), text("PB"), text("PW")) {
        (Some(name), _, _) => name.to_string(),
        (_, None, None) => "Untitled".to_string(),
        (_, b, w) => format!("{} vs {}", b.unwrap_or("Black"), w.unwrap_or("White")),
    }
}

impl Review {
    pub(super) fn state(&self, cfg: &FeedbackConfig) -> ReviewState {
        let size = self.info.size;
        // Parents always come before their children.
        let mut move_numbers: Vec<usize> = Vec::with_capacity(self.tree.nodes.len());
        for (id, n) in self.tree.nodes.iter().enumerate() {
            let before = n.parent.map_or(0, |p| move_numbers[p]);
            move_numbers.push(before + usize::from(self.mv(id).is_some()));
        }
        let nodes: Vec<NodeView> = (0..self.tree.nodes.len())
            .map(|id| {
                let n = &self.tree.nodes[id];
                let mv = self.mv(id);
                let analysis = self.data[id].analysis.as_ref();
                NodeView {
                    id,
                    parent: n.parent,
                    children: n.children.clone(),
                    move_number: move_numbers[id],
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
                    name: n.get("N").filter(|s| !s.is_empty()).map(String::from),
                    move_note: markup::move_note(n),
                    position_note: markup::position_note(n),
                    hotspot: markup::is_hotspot(n),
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
            has_file: false,
            has_shared: false,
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
                details: DETAILS
                    .iter()
                    .filter_map(|id| Some((id.to_string(), self.tree.root().get(id)?.to_string())))
                    .collect(),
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
            last_move: match self.last_move(self.cursor) {
                Some(Move::Play { point }) => Some(point),
                _ => None,
            },
            ownership: analysis.and_then(|a| a.ownership.clone()),
            suggestion,
            candidates: analysis
                .zip(game.as_ref())
                .map(|(a, g)| candidates(cfg, size, g.to_move(), a))
                .unwrap_or_default(),
            summary,
            nodes,
            progress: Progress {
                done: self.main_done,
                total: self.main_total,
                running: !self.running.is_empty(),
            },
            markup: markup::read(&self.tree.nodes[self.cursor], size),
            can_undo: self.history.can_undo(ME),
            can_redo: self.history.can_redo(ME),
            games: self.others[0]
                .iter()
                .chain([&self.tree])
                .chain(&self.others[1])
                .map(title)
                .collect(),
            game_index: self.others[0].len(),
            sharing: None,
            shared: None,
        }
    }
}
