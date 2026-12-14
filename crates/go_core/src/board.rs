//! Board state, stone placement and captures.

use crate::{Color, MAX_SIZE, Point, is_supported_size, zobrist};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Why a stone cannot be placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IllegalMove {
    #[error("point is off the board")]
    OffBoard,
    #[error("point is already occupied")]
    Occupied,
    #[error("suicide is not allowed")]
    Suicide,
    #[error("move repeats an earlier position (ko)")]
    Ko,
}

/// Result of a successful placement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    /// Opponent stones removed by this move.
    pub captured: Vec<Point>,
}

/// An N×N Go board. Knows stones and captures, but no history (see [`crate::Game`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Board {
    size: u8,
    cells: Vec<Option<Color>>,
    hash: u64,
}

impl Board {
    /// Creates an empty board. Returns `None` for unsupported sizes.
    pub fn new(size: u8) -> Option<Self> {
        is_supported_size(size).then(|| Board {
            size,
            cells: vec![None; size as usize * size as usize],
            hash: 0,
        })
    }

    pub fn size(&self) -> u8 {
        self.size
    }

    /// Zobrist hash of the stone configuration (side to move not included).
    pub fn hash(&self) -> u64 {
        self.hash
    }

    pub fn contains(&self, p: Point) -> bool {
        p.x < self.size && p.y < self.size
    }

    /// Stone at `p`, or `None` if empty or off-board.
    pub fn get(&self, p: Point) -> Option<Color> {
        if self.contains(p) {
            self.cells[self.idx(p)]
        } else {
            None
        }
    }

    /// All points with their contents, row by row.
    pub fn points(&self) -> impl Iterator<Item = (Point, Option<Color>)> + '_ {
        (0..self.size).flat_map(move |y| {
            (0..self.size).map(move |x| {
                let p = Point::new(x, y);
                (p, self.get(p))
            })
        })
    }

    /// Rows of the board for display: `rows[y][x]`.
    pub fn rows(&self) -> Vec<Vec<Option<Color>>> {
        self.cells
            .chunks(self.size as usize)
            .map(|r| r.to_vec())
            .collect()
    }

    /// Puts a stone on the board without any rule checks (setup / handicap).
    pub fn set(&mut self, p: Point, color: Option<Color>) {
        assert!(self.contains(p), "point off board");
        let i = self.idx(p);
        if let Some(old) = self.cells[i] {
            self.hash ^= zobrist::key(Self::zidx(p), old);
        }
        if let Some(new) = color {
            self.hash ^= zobrist::key(Self::zidx(p), new);
        }
        self.cells[i] = color;
    }

    /// Places a stone and removes captured opponent groups.
    ///
    /// Checks occupancy and suicide. Ko is checked by [`crate::Game`], which
    /// knows the history.
    pub fn place(&mut self, p: Point, color: Color) -> Result<Placement, IllegalMove> {
        if !self.contains(p) {
            return Err(IllegalMove::OffBoard);
        }
        if self.get(p).is_some() {
            return Err(IllegalMove::Occupied);
        }
        self.set(p, Some(color));

        let mut captured = Vec::new();
        for n in self.neighbors(p) {
            if self.get(n) == Some(color.opponent()) {
                let (group, libs) = self.group(n);
                if libs == 0 {
                    for s in group {
                        self.set(s, None);
                        captured.push(s);
                    }
                }
            }
        }

        if captured.is_empty() && self.group(p).1 == 0 {
            self.set(p, None);
            return Err(IllegalMove::Suicide);
        }
        captured.sort_by_key(|q| (q.y, q.x));
        Ok(Placement { captured })
    }

    /// Orthogonal neighbors of `p` that are on the board.
    pub fn neighbors(&self, p: Point) -> impl Iterator<Item = Point> + use<> {
        let size = self.size;
        let (x, y) = (p.x as i16, p.y as i16);
        [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
            .into_iter()
            .filter(move |&(nx, ny)| nx >= 0 && ny >= 0 && nx < size as i16 && ny < size as i16)
            .map(|(nx, ny)| Point::new(nx as u8, ny as u8))
    }

    /// The group containing `p` and its number of liberties.
    /// Returns an empty group for empty points.
    pub fn group(&self, p: Point) -> (Vec<Point>, usize) {
        let Some(color) = self.get(p) else {
            return (Vec::new(), 0);
        };
        let n = self.cells.len();
        let mut seen = vec![false; n];
        let mut lib_seen = vec![false; n];
        let mut stack = vec![p];
        let mut stones = Vec::new();
        let mut libs = 0;
        seen[self.idx(p)] = true;
        while let Some(q) = stack.pop() {
            stones.push(q);
            for nb in self.neighbors(q) {
                let i = self.idx(nb);
                match self.cells[i] {
                    None if !lib_seen[i] => {
                        lib_seen[i] = true;
                        libs += 1;
                    }
                    Some(c) if c == color && !seen[i] => {
                        seen[i] = true;
                        stack.push(nb);
                    }
                    _ => {}
                }
            }
        }
        (stones, libs)
    }

    fn idx(&self, p: Point) -> usize {
        p.y as usize * self.size as usize + p.x as usize
    }

    /// Index into the fixed 19×19 Zobrist table, independent of board size.
    fn zidx(p: Point) -> usize {
        p.y as usize * MAX_SIZE as usize + p.x as usize
    }
}

/// Builds a board from an ASCII diagram (`X` black, `O` white, `.` empty).
/// Used in tests across the workspace.
#[doc(hidden)]
pub fn board_from_ascii(diagram: &str) -> Board {
    let rows: Vec<&str> = diagram
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let size = rows.len() as u8;
    let mut b = Board::new(size).expect("unsupported size in diagram");
    for (y, row) in rows.iter().enumerate() {
        let cells: Vec<char> = row.chars().filter(|c| !c.is_whitespace()).collect();
        assert_eq!(cells.len(), size as usize, "row {y} has wrong length");
        for (x, c) in cells.iter().enumerate() {
            let color = match c {
                'X' => Some(Color::Black),
                'O' => Some(Color::White),
                '.' => None,
                other => panic!("bad char {other:?}"),
            };
            b.set(Point::new(x as u8, y as u8), color);
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use Color::*;

    const EMPTY9: &str = "
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .
        . . . . . . . . .";

    fn p(x: u8, y: u8) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn new_rejects_unsupported_sizes() {
        assert!(Board::new(9).is_some());
        assert!(Board::new(10).is_none());
    }

    #[test]
    fn place_and_occupied() {
        let mut b = Board::new(9).unwrap();
        assert_eq!(b.place(p(4, 4), Black), Ok(Placement { captured: vec![] }));
        assert_eq!(b.get(p(4, 4)), Some(Black));
        assert_eq!(b.place(p(4, 4), White), Err(IllegalMove::Occupied));
        assert_eq!(b.place(p(9, 0), White), Err(IllegalMove::OffBoard));
    }

    #[test]
    fn neighbors_in_corner_edge_center() {
        let b = Board::new(9).unwrap();
        assert_eq!(b.neighbors(p(0, 0)).count(), 2);
        assert_eq!(b.neighbors(p(4, 0)).count(), 3);
        assert_eq!(b.neighbors(p(4, 4)).count(), 4);
        assert_eq!(b.neighbors(p(8, 8)).count(), 2);
    }

    #[test]
    fn single_stone_capture_in_center() {
        let mut b = board_from_ascii(
            "
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . X . . . .
            . . . X O X . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let r = b.place(p(4, 5), Black).unwrap();
        assert_eq!(r.captured, vec![p(4, 4)]);
        assert_eq!(b.get(p(4, 4)), None);
    }

    #[test]
    fn corner_capture() {
        let mut b = board_from_ascii(
            "
            O X . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let r = b.place(p(0, 1), Black).unwrap();
        assert_eq!(r.captured, vec![p(0, 0)]);
    }

    #[test]
    fn multi_stone_group_capture_on_edge() {
        let mut b = board_from_ascii(
            "
            . O O O X . . . .
            . X X X . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        assert_eq!(b.group(p(1, 0)).1, 1);
        let r = b.place(p(0, 0), Black).unwrap();
        assert_eq!(r.captured, vec![p(1, 0), p(2, 0), p(3, 0)]);
    }

    #[test]
    fn captures_two_groups_at_once() {
        let mut b = board_from_ascii(
            "
            . X O . O X . . .
            . . X . X . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let r = b.place(p(3, 0), Black).unwrap();
        assert_eq!(r.captured, vec![p(2, 0), p(4, 0)]);
    }

    #[test]
    fn suicide_is_rejected_and_board_unchanged() {
        let mut b = board_from_ascii(
            "
            . X . . . . . . .
            X . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let before = b.clone();
        assert_eq!(b.place(p(0, 0), White), Err(IllegalMove::Suicide));
        assert_eq!(b, before);
    }

    #[test]
    fn multi_stone_suicide_is_rejected() {
        let mut b = board_from_ascii(
            "
            O . X . . . . . .
            X X X . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        // White at (1,0) would connect with (0,0) and have no liberties.
        assert_eq!(b.place(p(1, 0), White), Err(IllegalMove::Suicide));
    }

    #[test]
    fn capture_beats_suicide() {
        // Playing into a point with no liberties is legal if it captures.
        let mut b = board_from_ascii(
            "
            . X O . . . . . .
            X O . . . . . . .
            O . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let r = b.place(p(0, 0), White).unwrap();
        assert_eq!(r.captured, vec![p(1, 0), p(0, 1)]);
    }

    #[test]
    fn hash_tracks_stones_and_reverts() {
        let mut b = board_from_ascii(EMPTY9);
        assert_eq!(b.hash(), 0);
        b.place(p(2, 2), Black).unwrap();
        let h = b.hash();
        assert_ne!(h, 0);
        b.set(p(2, 2), None);
        assert_eq!(b.hash(), 0);
        b.set(p(2, 2), Some(White));
        assert_ne!(b.hash(), h);
    }

    #[test]
    fn group_and_liberties() {
        let b = board_from_ascii(
            "
            . . . . . . . . .
            . X X . . . . . .
            . X O . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .
            . . . . . . . . .",
        );
        let (g, libs) = b.group(p(1, 1));
        assert_eq!(g.len(), 3);
        assert_eq!(libs, 6);
        assert_eq!(b.group(p(0, 0)), (vec![], 0));
    }
}
