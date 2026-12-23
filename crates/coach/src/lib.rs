//! Move rating and feedback cues, see `docs/FEEDBACK_MODEL.md`.
//!
//! - [`config`]: `feedback.toml`, presets, validation
//! - [`rater`]: KataGo analysis → [`MoveRating`]
//! - [`cue`]: grade + config → [`Cue`] for the UI
//! - [`ai_styles`]: weakened AI opponents (policy sampling)
//! - [`pacing`]: how long the AI waits before it answers
//! - [`summary`]: game summary for the review

pub mod ai_styles;
pub mod config;
pub mod cue;
pub mod pacing;
pub mod rater;
mod resign;
pub mod summary;

pub use ai_styles::{AiStrength, Rank};
pub use config::{
    FeedbackConfig, Loaded, Mode, Preset, SET_ROLES, SOUND_LIBRARY, SoundSet, sound_in_set,
};
pub use cue::{
    Cue, HeartbeatCue, STONE_TAKES, heartbeat_bpm, resolve, resolve_capture, resolve_heartbeat,
    resolve_preview, resolve_stone, resolve_stone_for, resolve_urgent, should_undo, stone_take,
};
pub use pacing::{Thinking, obviousness, think_time};
pub use rater::{Confidence, MoveRating, is_urgent, rate};
pub use resign::{RESIGN_TURNS, Standing, resign_margin, resigns};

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

impl Grade {
    pub const ALL: [Grade; 6] = [
        Grade::Brilliant,
        Grade::Excellent,
        Grade::Good,
        Grade::Inaccuracy,
        Grade::Mistake,
        Grade::Blunder,
    ];

    /// Lowercase id as used in `feedback.toml`.
    pub fn name(self) -> &'static str {
        match self {
            Grade::Brilliant => "brilliant",
            Grade::Excellent => "excellent",
            Grade::Good => "good",
            Grade::Inaccuracy => "inaccuracy",
            Grade::Mistake => "mistake",
            Grade::Blunder => "blunder",
        }
    }

    /// One step better (saturates at `Brilliant`).
    pub fn better(self) -> Grade {
        let i = Grade::ALL.iter().position(|g| *g == self).unwrap();
        Grade::ALL[i.saturating_sub(1)]
    }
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
        assert_eq!(Grade::Mistake.name(), "mistake");
    }

    #[test]
    fn better() {
        assert_eq!(Grade::Blunder.better(), Grade::Mistake);
        assert_eq!(Grade::Brilliant.better(), Grade::Brilliant);
    }
}
