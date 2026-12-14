//! Move rating and feedback cues, see `docs/FEEDBACK_MODEL.md`.
//!
//! Implemented in WP 1.8–1.10.

use serde::{Deserialize, Serialize};

/// Quality grade of a single move, from best to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Brilliant,
    Excellent,
    Good,
    Inaccuracy,
    Mistake,
    Blunder,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grades_are_ordered_best_to_worst() {
        assert!(Grade::Brilliant < Grade::Blunder);
        assert!(Grade::Inaccuracy < Grade::Mistake);
    }

    #[test]
    fn grade_serializes_lowercase() {
        assert_eq!(
            serde_json::to_string(&Grade::Blunder).unwrap(),
            "\"blunder\""
        );
    }
}
