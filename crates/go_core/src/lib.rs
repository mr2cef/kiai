//! Pure Go rules: board, captures, ko, scoring, coordinates, SGF.
//!
//! No I/O and no engine calls. Everything here must be deterministic and
//! unit-tested. See `docs/ARCHITECTURE.md`.

mod board;
mod coord;
pub mod edit;
mod game;
pub mod markup;
pub mod sgf;
pub mod transform;
mod zobrist;

#[doc(hidden)]
pub use board::board_from_ascii;
pub use board::{Board, IllegalMove, Placement};
pub use coord::{CoordError, from_gtp, to_gtp};
pub use game::{Game, GameError, GameResult, Move, Rules, Score, Setup, handicap_points};

use serde::{Deserialize, Serialize};

/// Board sizes supported by Kiai.
pub const SUPPORTED_SIZES: [u8; 3] = [9, 13, 19];

/// Largest supported board size.
pub const MAX_SIZE: u8 = 19;

/// Returns `true` if `size` is a supported board size.
pub fn is_supported_size(size: u8) -> bool {
    SUPPORTED_SIZES.contains(&size)
}

/// Stone color / player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Color {
    #[default]
    Black,
    White,
}

impl Color {
    /// The other player.
    pub fn opponent(self) -> Color {
        match self {
            Color::Black => Color::White,
            Color::White => Color::Black,
        }
    }

    /// GTP / KataGo player letter (`"B"` or `"W"`).
    pub fn letter(self) -> &'static str {
        match self {
            Color::Black => "B",
            Color::White => "W",
        }
    }
}

/// A point on the board. `x` is the column, `y` the row, both 0-based from
/// the top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Point {
    pub x: u8,
    pub y: u8,
}

impl Point {
    pub const fn new(x: u8, y: u8) -> Self {
        Point { x, y }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_sizes() {
        assert!(is_supported_size(9));
        assert!(is_supported_size(19));
        assert!(!is_supported_size(7));
    }

    #[test]
    fn opponent() {
        assert_eq!(Color::Black.opponent(), Color::White);
        assert_eq!(Color::White.opponent().letter(), "B");
    }
}
