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
}

#[derive(Debug, Clone)]
struct Step {
    color: Color,
    mv: Move,
    captured: usize,
}

/// A Go game from an empty board (no handicap yet).
#[derive(Debug, Clone)]
pub struct Game {
    komi: f32,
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
        let board = Board::new(size).expect("size checked");
        let mut seen = HashSet::new();
        seen.insert(board.hash());
        Ok(Game {
            komi,
            rules: Rules::Area,
            boards: vec![board],
            steps: Vec::new(),
            seen,
            result: None,
        })
    }

    pub fn size(&self) -> u8 {
        self.board().size()
    }

    pub fn komi(&self) -> f32 {
        self.komi
    }

    pub fn rules(&self) -> Rules {
        self.rules
    }

    /// Current position.
    pub fn board(&self) -> &Board {
        self.boards.last().expect("always at least one board")
    }

    /// Player to move.
    pub fn to_move(&self) -> Color {
        match self.steps.last() {
            None => Color::Black,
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

    pub fn last_move(&self) -> Option<(Color, Move)> {
        self.steps.last().map(|s| (s.color, s.mv))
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
        let (board, placement) = self.try_place(p)?;
        self.seen.insert(board.hash());
        self.boards.push(board);
        self.steps.push(Step {
            color: self.to_move(),
            mv: Move::Play { point: p },
            captured: placement.captured.len(),
        });
        Ok(placement)
    }

    /// The player to move passes. Two passes in a row end the game by score.
    pub fn pass(&mut self) -> Result<(), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let previous_was_pass = matches!(self.last_move(), Some((_, Move::Pass)));
        let color = self.to_move();
        self.boards.push(self.board().clone());
        self.steps.push(Step {
            color,
            mv: Move::Pass,
            captured: 0,
        });
        if previous_was_pass {
            let score = self.score_area();
            let lead = score.black_lead();
            self.result = Some(GameResult::Score {
                winner: match lead {
                    l if l > 0.0 => Some(Color::Black),
                    l if l < 0.0 => Some(Color::White),
                    _ => None,
                },
                margin: lead.abs(),
            });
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
    /// color. Dead stones are *not* removed (KataGo's ownership handles that
    /// at a higher level).
    pub fn score_area(&self) -> Score {
        let b = self.board();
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
            white: white as f32 + self.komi,
        }
    }

    fn try_place(&self, p: Point) -> Result<(Board, Placement), GameError> {
        if self.is_over() {
            return Err(GameError::GameOver);
        }
        let mut board = self.board().clone();
        let placement = board.place(p, self.to_move())?;
        if self.seen.contains(&board.hash()) {
            return Err(IllegalMove::Ko.into());
        }
        Ok((board, placement))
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
}
