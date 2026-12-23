//! A game: move history, turn order, ko, passing, undo and scoring.

use crate::{Board, Color, IllegalMove, Placement, Point, is_supported_size};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;

/// A move by one player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Move {
    Play { point: Point },
    Pass,
}

impl Move {
    /// GTP vertex, or `pass`.
    pub fn to_gtp(self, size: u8) -> String {
        match self {
            Move::Play { point } => crate::to_gtp(point, size),
            Move::Pass => "pass".into(),
        }
    }

    pub fn point(self) -> Option<Point> {
        match self {
            Move::Play { point } => Some(point),
            Move::Pass => None,
        }
    }
}

/// Rule set. Kiai uses area scoring, positional superko and no suicide, and
/// passes the same rules to KataGo so both always agree on legality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rules {
    #[default]
    Area,
}

/// Area score (stones + territory) for both players, komi included for White.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub black: f32,
    pub white: f32,
}

impl Score {
    /// Positive = Black leads.
    pub fn black_lead(&self) -> f32 {
        self.black - self.white
    }
}

/// How the game ended.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameResult {
    /// Both players passed. `winner` is `None` for a draw (jigo).
    Score {
        winner: Option<Color>,
        margin: f32,
    },
    Resign {
        winner: Color,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GameError {
    #[error("unsupported board size {0}")]
    UnsupportedSize(u8),
    #[error("illegal move: {0}")]
    Illegal(#[from] IllegalMove),
    #[error("the game is over")]
    GameOver,
    #[error("unsupported handicap of {0} stones")]
    Handicap(usize),
}

#[derive(Debug, Clone)]
struct Step {
    color: Color,
    mv: Move,
    captured: usize,
}

/// Stones on the board before the first move (handicap or an SGF's
/// `AB`/`AW`), and who moves first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub black: Vec<Point>,
    pub white: Vec<Point>,
    pub first: Color,
}

impl Setup {
    pub fn is_empty(&self) -> bool {
        self.black.is_empty() && self.white.is_empty()
    }
}

/// Standard fixed handicap points (GTP order) for `n` = 2..=9 stones.
/// Returns `None` for other counts or boards without enough star points.
pub fn handicap_points(size: u8, n: usize) -> Option<Vec<Point>> {
    if !(2..=9).contains(&n) || size < 9 {
        return None;
    }
    let edge = if size >= 13 { 3 } else { 2 };
    let (lo, hi, mid) = (edge, size - 1 - edge, size / 2);
    let p = |x, y| Point::new(x, y);
    // D4, Q16, D16, Q4, D10, Q10, K4, K16 (+ K10 for odd counts) on 19x19.
    let corners = [p(lo, hi), p(hi, lo), p(lo, lo), p(hi, hi)];
    let sides = [p(lo, mid), p(hi, mid), p(mid, hi), p(mid, lo)];
    let center = p(mid, mid);
    let mut v: Vec<Point> = corners.into_iter().take(n.min(4)).collect();
    match n {
        5 => v.push(center),
        6 => v.extend(&sides[..2]),
        7 => {
            v.extend(&sides[..2]);
            v.push(center);
        }
        8 => v.extend(&sides),
        9 => {
            v.extend(&sides);
            v.push(center);
        }
        _ => {}
    }
    Some(v)
}

/// A Go game, from an empty board or from setup stones.
#[derive(Debug, Clone)]
pub struct Game {
    komi: f32,
    setup: Setup,
    rules: Rules,
    /// `boards[i]` is the position before move `i`; the last entry is current.
    boards: Vec<Board>,
    steps: Vec<Step>,
    seen: HashSet<u64>,
    result: Option<GameResult>,
}

impl Game {
    pub fn new(size: u8, komi: f32) -> Result<Self, GameError> {
        if !is_supported_size(size) {
            return Err(GameError::UnsupportedSize(size));
        }
        Self::with_setup(size, komi, Setup::default())
    }

    /// A game starting from setup stones. Setup stones never capture.
    pub fn with_setup(size: u8, komi: f32, setup: Setup) -> Result<Self, GameError> {
        if !is_supported_size(size) {
            return Err(GameError::UnsupportedSize(size));
        }
        let mut board = Board::new(size).expect("size checked");
        for (stones, color) in [(&setup.black, Color::Black), (&setup.white, Color::White)] {
            for &p in stones {
                if !board.contains(p) {
                    return Err(IllegalMove::OffBoard.into());
                }
                board.set(p, Some(color));
            }
        }
        let mut seen = HashSet::new();
        seen.insert(board.hash());
        Ok(Game {
            komi,
            setup,
            rules: Rules::Area,
            boards: vec![board],
            steps: Vec::new(),
            seen,
            result: None,
        })
    }

    /// The position after placing and removing stones freely, as the start of
    /// a new game: moves, ko and captures before it no longer count.
    pub fn edited(
        &self,
        stones: impl IntoIterator<Item = (Point, Option<Color>)>,
        to_move: Color,
    ) -> Result<Self, GameError> {
        let mut board = self.board().clone();
        for (p, color) in stones {
            if !board.contains(p) {
                return Err(IllegalMove::OffBoard.into());
            }
            board.set(p, color);
        }
        let of = |c| {
            board
                .points()
                .filter(move |(_, s)| *s == Some(c))
                .map(|(p, _)| p)
                .collect()
        };
        Self::with_setup(
            self.size(),
            self.komi,
            Setup {
                black: of(Color::Black),
                white: of(Color::White),
                first: to_move,
            },
        )
    }

    pub fn size(&self) -> u8 {
        self.board().size()
    }

    /// A game with `n` fixed handicap stones (White moves first). `n` < 2
    /// gives an even game.
    pub fn with_handicap(size: u8, komi: f32, n: usize) -> Result<Self, GameError> {
        if n < 2 {
            return Self::new(size, komi);
        }
        let black = handicap_points(size, n).ok_or(GameError::Handicap(n))?;
        Self::with_setup(
            size,
            komi,
            Setup {
                black,
                white: Vec::new(),
                first: Color::White,
            },
        )
    }

    pub fn komi(&self) -> f32 {
        self.komi
    }

    pub fn setup(&self) -> &Setup {
        &self.setup
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    /// The position before the first move.
    pub fn start(&self) -> &Board {
        &self.boards[0]
    }

    /// Current position.
    pub fn board(&self) -> &Board {
        self.boards.last().expect("always at least one board")
    }

    /// Player to move.
    pub fn to_move(&self) -> Color {
        match self.steps.last() {
            None => self.setup.first,
            Some(s) => s.color.opponent(),
        }
    }

    /// Number of moves played so far (passes included).
    pub fn move_count(&self) -> usize {
        self.steps.len()
    }

    /// All moves so far with the player who made them.
    pub fn moves(&self) -> impl Iterator<Item = (Color, Move)> + '_ {
        self.steps.iter().map(|s| (s.color, s.mv))
    }

    /// Number of the move that placed the stone on `p`; `None` for an empty
    /// point and for stones of the starting position.
    pub fn placed_by(&self, p: Point) -> Option<usize> {
        self.board().get(p)?;
        // Occupied, so the last stone played there was not captured.
        let last = self
            .steps
            .iter()
            .rposition(|s| s.mv == Move::Play { point: p })?;
        Some(last + 1)
    }

    pub fn last_move(&self) -> Option<(Color, Move)> {
        self.steps.last().map(|s| (s.color, s.mv))
    }

    /// Stones the last move captured (0 after a pass or before any move).
    pub fn last_captured(&self) -> usize {
        self.steps.last().map_or(0, |s| s.captured)
    }

    /// Stones captured *by* `color`.
    pub fn captures_by(&self, color: Color) -> usize {
        self.steps
            .iter()
            .filter(|s| s.color == color)
            .map(|s| s.captured)
            .sum()
    }

    pub fn result(&self) -> Option<GameResult> {
        self.result
    }

    pub fn is_over(&self) -> bool {
        self.result.is_some()
    }

    /// Checks a move for the player to move without changing the game.
    pub fn check(&self, p: Point) -> Result<(), GameError> {
        self.try_place(p).map(|_| ())
    }

    /// Plays a stone for the player to move.
    pub fn play(&mut self, p: Point) -> Result<Placement, GameError> {
        self.play_as(self.to_move(), p)
    }

    /// Plays a stone for `color`, even out of turn (SGF files may contain
    /// two moves of one color in a row).
    pub fn play_as(&mut self, color: Color, p: Point) -> Result<Placement, GameError> {
        let (board, placement) = self.try_place_as(color, p)?;
        self.seen.insert(board.hash());
        self.boards.push(board);
        self.steps.push(Step {
            color,
            mv: Move::Play { point: p },
            captured: placement.captured.len(),
        });
        Ok(placement)
    }

    /// Plays `mv` for `color` (see [`Game::play_as`]).
    pub fn apply(&mut self, color: Color, mv: Move) -> Result<(), GameError> {
        match mv {
            Move::Play { point } => self.play_as(color, point).map(|_| ()),
            Move::Pass => self.pass_as(color),
        }
    }

    /// The player to move passes. Two passes in a row end the game by score.
    pub fn pass(&mut self) -> Result<(), GameError> {
        self.pass_as(self.to_move())
    }

    /// `color` passes (see [`Game::play_as`]).
    pub fn pass_as(&mut self, color: Color) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let previous_was_pass = matches!(self.last_move(), Some((_, Move::Pass)));
        self.boards.push(self.board().clone());
        self.steps.push(Step {
            color,
            mv: Move::Pass,
            captured: 0,
        });
        if previous_was_pass {
            self.result = Some(score_result(self.score_area()));
        }
        Ok(())
    }

    /// `color` resigns.
    pub fn resign(&mut self, color: Color) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        self.result = Some(GameResult::Resign {
            winner: color.opponent(),
        });
        Ok(())
    }

    /// Takes back the last move (or the resignation). Returns what was undone.
    pub fn undo(&mut self) -> Option<(Color, Move)> {
        if let Some(GameResult::Resign { .. }) = self.result {
            self.result = None;
            return self.last_move();
        }
        let step = self.steps.pop()?;
        let board = self.boards.pop().expect("board per step");
        self.result = None;
        // A position may occur more than once only via passes; keep it if
        // another board in the history still has the same hash.
        if !self.boards.iter().any(|b| b.hash() == board.hash()) {
            self.seen.remove(&board.hash());
        }
        Some((step.color, step.mv))
    }

    /// Tromp-Taylor area score: stones plus empty regions that touch only one
    /// color. Dead stones count as alive; see [`Game::score_area_without`].
    pub fn score_area(&self) -> Score {
        score_board(self.board(), self.komi)
    }

    /// Area score after removing `dead` stones from the board. Points that
    /// hold no stone are ignored.
    pub fn score_area_without(&self, dead: &[Point]) -> Score {
        let mut b = self.board().clone();
        for &p in dead {
            if b.contains(p) {
                b.set(p, None);
            }
        }
        score_board(&b, self.komi)
    }

    /// Recounts a game that ended by two passes with `dead` stones removed
    /// and returns the new result. Does nothing after a resignation or
    /// before the game is over.
    pub fn rescore(&mut self, dead: &[Point]) -> Option<GameResult> {
        if let Some(GameResult::Score { .. }) = self.result {
            self.result = Some(score_result(self.score_area_without(dead)));
        }
        self.result
    }

    fn try_place(&self, p: Point) -> Result<(Board, Placement), GameError> {
        self.try_place_as(self.to_move(), p)
    }

    fn try_place_as(&self, color: Color, p: Point) -> Result<(Board, Placement), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let mut board = self.board().clone();
        let placement = board.place(p, color)?;
        if self.seen.contains(&board.hash()) {
            return Err(IllegalMove::Ko.into());
        }
        Ok((board, placement))
    }
}

/// Tromp-Taylor area score of `b`, komi added for White.
fn score_board(b: &Board, komi: f32) -> Score {
    let size = b.size() as usize;
    let mut black = 0usize;
    let mut white = 0usize;
    let mut visited = vec![false; size * size];
    for (p, c) in b.points() {
        match c {
            Some(Color::Black) => black += 1,
            Some(Color::White) => white += 1,
            None => {
                let i = p.y as usize * size + p.x as usize;
                if visited[i] {
                    continue;
                }
                let (region, touches_b, touches_w) = empty_region(b, p, &mut visited);
                match (touches_b, touches_w) {
                    (true, false) => black += region,
                    (false, true) => white += region,
                    _ => {}
                }
            }
        }
    }
    Score {
        black: black as f32,
        white: white as f32 + komi,
    }
}

/// Winner and margin of an area score.
fn score_result(score: Score) -> GameResult {
    let lead = score.black_lead();
    GameResult::Score {
        winner: match lead {
            l if l > 0.0 => Some(Color::Black),
            l if l < 0.0 => Some(Color::White),
            _ => None,
        },
        margin: lead.abs(),
    }
}

/// Flood-fills the empty region at `start`. Returns its size and whether it
/// borders black / white stones.
fn empty_region(b: &Board, start: Point, visited: &mut [bool]) -> (usize, bool, bool) {
    let size = b.size() as usize;
    let mut stack = vec![start];
    visited[start.y as usize * size + start.x as usize] = true;
    let (mut n, mut tb, mut tw) = (0, false, false);
    while let Some(q) = stack.pop() {
        n += 1;
        for nb in b.neighbors(q) {
            match b.get(nb) {
                Some(Color::Black) => tb = true,
                Some(Color::White) => tw = true,
                None => {
                    let i = nb.y as usize * size + nb.x as usize;
                    if !visited[i] {
                        visited[i] = true;
                        stack.push(nb);
                    }
                }
            }
        }
    }
    (n, tb, tw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_gtp;

    fn play_all(g: &mut Game, moves: &[&str]) {
        for m in moves {
            match from_gtp(m, g.size()).unwrap() {
                Some(p) => {
                    g.play(p).unwrap_or_else(|e| panic!("{m}: {e}"));
                }
                None => g.pass().unwrap(),
            }
        }
    }

    fn pt(s: &str, size: u8) -> Point {
        from_gtp(s, size).unwrap().unwrap()
    }

    #[test]
    fn turn_order_and_counts() {
        let mut g = Game::new(9, 7.0).unwrap();
        assert_eq!(g.to_move(), Color::Black);
        play_all(&mut g, &["E5", "C3"]);
        assert_eq!(g.to_move(), Color::Black);
        assert_eq!(g.move_count(), 2);
        assert!(Game::new(8, 7.0).is_err());
    }

    /// Classic ko on 9×9:
    /// ```text
    ///   . X O .
    ///   X O . O     Black captures at the marked point, White may not retake.
    ///   . X O .
    /// ```
    #[test]
    fn simple_ko_is_forbidden_then_allowed_after_threat() {
        let mut g = Game::new(9, 7.0).unwrap();
        // Build: Black C5 D6 D4, White E6 E4 F5, then White D5, Black E5 captures.
        play_all(
            &mut g,
            &["C5", "E6", "D6", "E4", "D4", "F5", "A1", "D5", "E5"],
        );
        assert_eq!(g.board().get(pt("D5", 9)), None, "black captured D5");
        assert_eq!(g.last_captured(), 1);
        // White retaking at D5 immediately repeats the position -> ko.
        assert_eq!(
            g.play(pt("D5", 9)),
            Err(GameError::Illegal(IllegalMove::Ko))
        );
        // Ko threat elsewhere, answer, then retake is legal.
        play_all(&mut g, &["J9", "J1"]);
        assert!(g.play(pt("D5", 9)).is_ok());
    }

    #[test]
    fn undo_restores_position_and_ko_state() {
        let mut g = Game::new(9, 7.0).unwrap();
        play_all(&mut g, &["E5", "E6"]);
        let h = g.board().hash();
        g.play(pt("D4", 9)).unwrap();
        assert_eq!(
            g.undo(),
            Some((Color::Black, Move::Play { point: pt("D4", 9) }))
        );
        assert_eq!(g.board().hash(), h);
        assert_eq!(g.to_move(), Color::Black);
        // The undone position is playable again.
        assert!(g.play(pt("D4", 9)).is_ok());
    }

    #[test]
    fn undo_on_empty_game() {
        let mut g = Game::new(9, 7.0).unwrap();
        assert_eq!(g.undo(), None);
    }

    #[test]
    fn two_passes_end_game_with_area_score() {
        let mut g = Game::new(9, 6.5).unwrap();
        // Black wall on column E (x=4): Black owns A-D + E (45), White F-J (36).
        let mut moves = Vec::new();
        for row in 1..=9 {
            moves.push(format!("E{row}"));
            moves.push(format!("F{row}"));
        }
        let moves: Vec<&str> = moves.iter().map(String::as_str).collect();
        play_all(&mut g, &moves);
        g.pass().unwrap();
        assert!(!g.is_over());
        g.pass().unwrap();
        let s = g.score_area();
        assert_eq!(s.black, 45.0);
        assert_eq!(s.white, 36.0 + 6.5);
        assert_eq!(
            g.result(),
            Some(GameResult::Score {
                winner: Some(Color::Black),
                margin: 2.5
            })
        );
        assert_eq!(g.play(pt("A1", 9)), Err(GameError::GameOver));
        // Undo the last pass reopens the game.
        g.undo();
        assert!(!g.is_over());
    }

    #[test]
    fn dead_stones_are_removed_when_rescoring() {
        let mut g = Game::new(9, 6.5).unwrap();
        let mut moves = Vec::new();
        for row in 1..=9 {
            moves.push(format!("E{row}"));
            moves.push(format!("F{row}"));
        }
        // Black passes, White plays a lone stone inside Black's area.
        moves.push("pass".into());
        moves.push("B2".into());
        moves.push("pass".into());
        let moves: Vec<&str> = moves.iter().map(String::as_str).collect();
        play_all(&mut g, &moves);
        g.pass().unwrap();
        // Counted as alive, W B2 makes A-D neutral: Black only scores column E.
        assert_eq!(g.score_area().black, 9.0);
        let dead = [pt("B2", 9)];
        assert_eq!(g.score_area_without(&dead).black, 45.0);
        assert_eq!(
            g.rescore(&dead),
            Some(GameResult::Score {
                winner: Some(Color::Black),
                margin: 2.5
            })
        );
    }

    #[test]
    fn rescore_keeps_a_resignation() {
        let mut g = Game::new(9, 7.0).unwrap();
        assert_eq!(g.rescore(&[]), None);
        g.resign(Color::Black).unwrap();
        let r = g.result();
        assert_eq!(g.rescore(&[pt("A1", 9)]), r);
    }

    #[test]
    fn neutral_points_count_for_nobody() {
        let mut g = Game::new(9, 0.0).unwrap();
        play_all(&mut g, &["A1", "J9"]);
        let s = g.score_area();
        assert_eq!((s.black, s.white), (1.0, 1.0));
    }

    #[test]
    fn resign_and_undo_resign() {
        let mut g = Game::new(9, 7.0).unwrap();
        g.resign(Color::White).unwrap();
        assert_eq!(
            g.result(),
            Some(GameResult::Resign {
                winner: Color::Black
            })
        );
        assert_eq!(g.undo(), None);
        assert!(!g.is_over());
    }

    #[test]
    fn captures_are_counted() {
        let mut g = Game::new(9, 7.0).unwrap();
        play_all(&mut g, &["B1", "A1", "J9", "J8"]);
        // White A1 now in atari; Black A2 captures it.
        g.play(pt("A2", 9)).unwrap();
        assert_eq!(g.captures_by(Color::Black), 1);
        assert_eq!(g.captures_by(Color::White), 0);
    }

    #[test]
    fn handicap_points_follow_gtp_order() {
        let g = |s: &str| crate::from_gtp(s, 19).unwrap().unwrap();
        let pts = handicap_points(19, 4).unwrap();
        assert_eq!(pts, [g("D4"), g("Q16"), g("D16"), g("Q4")]);
        let nine = handicap_points(19, 9).unwrap();
        assert_eq!(nine.len(), 9);
        assert!(nine.contains(&g("K10")) && nine.contains(&g("D10")));
        assert_eq!(
            handicap_points(9, 5).unwrap()[4],
            crate::from_gtp("E5", 9).unwrap().unwrap()
        );
        assert_eq!(
            handicap_points(9, 2).unwrap()[0],
            crate::from_gtp("C3", 9).unwrap().unwrap()
        );
        assert_eq!(handicap_points(19, 1), None);
        assert_eq!(handicap_points(19, 10), None);
        let all = handicap_points(13, 9).unwrap();
        let mut dedup = all.clone();
        dedup.sort_by_key(|p| (p.x, p.y));
        dedup.dedup();
        assert_eq!(dedup.len(), 9, "no duplicate points");
    }

    #[test]
    fn handicap_game_starts_with_white() {
        let g = Game::with_handicap(19, 0.5, 3).unwrap();
        assert_eq!(g.to_move(), Color::White);
        assert_eq!(
            g.board()
                .points()
                .filter(|(_, c)| *c == Some(Color::Black))
                .count(),
            3
        );
        assert_eq!(g.move_count(), 0);
        assert_eq!(g.setup().black.len(), 3);
        assert!(Game::with_handicap(19, 7.5, 0).unwrap().setup().is_empty());
        assert_eq!(
            Game::with_handicap(19, 0.5, 12).unwrap_err(),
            GameError::Handicap(12)
        );
    }

    #[test]
    fn setup_stones_count_and_moves_out_of_turn_work() {
        let p = |x, y| Point::new(x, y);
        let mut g = Game::with_setup(
            9,
            7.0,
            Setup {
                black: vec![p(0, 1)],
                white: vec![p(0, 0)],
                first: Color::Black,
            },
        )
        .unwrap();
        // Black captures the setup white stone at the corner.
        let placed = g.play(p(1, 0)).unwrap();
        assert_eq!(placed.captured, vec![p(0, 0)]);
        // Two black moves in a row (allowed in SGF files).
        g.play_as(Color::Black, p(5, 5)).unwrap();
        assert_eq!(g.to_move(), Color::White);
        g.apply(Color::White, Move::Pass).unwrap();
        g.undo();
        g.undo();
        g.undo();
        assert_eq!(
            g.board().get(p(0, 0)),
            Some(Color::White),
            "undo restores setup"
        );
        assert!(
            Game::with_setup(
                9,
                7.0,
                Setup {
                    black: vec![p(9, 9)],
                    ..Setup::default()
                }
            )
            .is_err()
        );
    }
}
