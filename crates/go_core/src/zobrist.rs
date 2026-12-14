//! Zobrist hashing for positional superko detection.

use crate::{Color, MAX_SIZE};
use std::sync::OnceLock;

const CELLS: usize = MAX_SIZE as usize * MAX_SIZE as usize;

/// One random 64-bit key per (cell, color). Deterministic (fixed seed), so
/// hashes are stable across runs.
fn table() -> &'static [[u64; 2]; CELLS] {
    static TABLE: OnceLock<[[u64; 2]; CELLS]> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut state: u64 = 0x4B49_4149_5F47_4F21; // "KIAI_GO!"
        let mut next = || {
            // splitmix64
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let mut t = [[0u64; 2]; CELLS];
        for cell in t.iter_mut() {
            cell[0] = next();
            cell[1] = next();
        }
        t
    })
}

/// Key for a stone of `color` at cell index `idx` (index into a 19×19 grid).
pub(crate) fn key(idx: usize, color: Color) -> u64 {
    table()[idx][match color {
        Color::Black => 0,
        Color::White => 1,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn keys_are_unique_and_stable() {
        let mut seen = HashSet::new();
        for i in 0..CELLS {
            assert!(seen.insert(key(i, Color::Black)));
            assert!(seen.insert(key(i, Color::White)));
        }
        assert_eq!(key(0, Color::Black), key(0, Color::Black));
    }
}
