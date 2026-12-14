//! Pure Go rules: board, captures, ko, scoring, SGF.
//!
//! No I/O and no engine calls. Everything here must be deterministic and
//! unit-tested. See `docs/ARCHITECTURE.md`.

/// Board sizes supported by Kiai.
pub const SUPPORTED_SIZES: [u8; 3] = [9, 13, 19];

/// Returns `true` if `size` is a supported board size.
pub fn is_supported_size(size: u8) -> bool {
    SUPPORTED_SIZES.contains(&size)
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
}
