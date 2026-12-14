//! Conversion between internal points and GTP coordinates (`"D4"`).
//!
//! GTP columns are letters `A`–`T` **without `I`**; rows count from 1 at the
//! bottom. Internally `y = 0` is the top row.

use crate::Point;
use thiserror::Error;

const COLUMNS: &[u8] = b"ABCDEFGHJKLMNOPQRST";

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoordError {
    #[error("invalid GTP coordinate {0:?}")]
    Invalid(String),
    #[error("coordinate {0:?} is off a {1}x{1} board")]
    OffBoard(String, u8),
}

/// `Point` → GTP vertex, e.g. `(3, 15)` on 19×19 → `"D4"`.
///
/// # Panics
/// If the point is off the board.
pub fn to_gtp(p: Point, size: u8) -> String {
    assert!(p.x < size && p.y < size, "point off board");
    format!("{}{}", COLUMNS[p.x as usize] as char, size - p.y)
}

/// GTP vertex → `Point`. Case-insensitive. Returns `Ok(None)` for `"pass"`.
pub fn from_gtp(s: &str, size: u8) -> Result<Option<Point>, CoordError> {
    let t = s.trim();
    if t.eq_ignore_ascii_case("pass") {
        return Ok(None);
    }
    let bad = || CoordError::Invalid(s.to_string());
    let mut chars = t.chars();
    let col = chars.next().ok_or_else(bad)?.to_ascii_uppercase();
    let x = COLUMNS
        .iter()
        .position(|&c| c as char == col)
        .ok_or_else(bad)? as u8;
    let row: u8 = chars.as_str().parse().map_err(|_| bad())?;
    if x >= size || row == 0 || row > size {
        return Err(CoordError::OffBoard(s.to_string(), size));
    }
    Ok(Some(Point::new(x, size - row)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_points() {
        assert_eq!(to_gtp(Point::new(0, 0), 19), "A19");
        assert_eq!(to_gtp(Point::new(3, 15), 19), "D4");
        assert_eq!(to_gtp(Point::new(8, 0), 19), "J19"); // no I
        assert_eq!(to_gtp(Point::new(18, 18), 19), "T1");
        assert_eq!(to_gtp(Point::new(4, 4), 9), "E5");
    }

    #[test]
    fn parse() {
        assert_eq!(from_gtp("D4", 19), Ok(Some(Point::new(3, 15))));
        assert_eq!(from_gtp("q16", 19), Ok(Some(Point::new(15, 3))));
        assert_eq!(from_gtp("pass", 9), Ok(None));
        assert_eq!(from_gtp("PASS", 9), Ok(None));
    }

    #[test]
    fn parse_errors() {
        assert!(matches!(from_gtp("I5", 19), Err(CoordError::Invalid(_))));
        assert!(matches!(from_gtp("", 19), Err(CoordError::Invalid(_))));
        assert!(matches!(from_gtp("D", 19), Err(CoordError::Invalid(_))));
        assert!(matches!(from_gtp("K5", 9), Err(CoordError::OffBoard(..))));
        assert!(matches!(from_gtp("A0", 9), Err(CoordError::OffBoard(..))));
        assert!(matches!(from_gtp("A10", 9), Err(CoordError::OffBoard(..))));
    }

    #[test]
    fn round_trip_every_point() {
        for size in crate::SUPPORTED_SIZES {
            for y in 0..size {
                for x in 0..size {
                    let p = Point::new(x, y);
                    assert_eq!(from_gtp(&to_gtp(p, size), size), Ok(Some(p)));
                }
            }
        }
    }
}
