//! How long the AI waits before it answers (issue #24).
//!
//! KataGo spends the same effort on every position, so its computing time
//! says nothing about difficulty. Kiai adds the wait itself: an obvious move
//! comes at once, a move that is hard to find takes longer.
//!
//! `wait = longest × (1 − p)^exponent × opening × chance`, never more than
//! `longest`. `p` says how obvious the move is ([`obviousness`]).

use crate::ai_styles::{AiStrength, Rng};
use engine::Response;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// `[thinking]` in `feedback.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thinking {
    /// Choices of the "Thinking time" slider: the longest wait in seconds.
    pub steps: Vec<u32>,
    /// Higher = fewer moves count as difficult.
    pub exponent: f64,
    /// The first moves are quicker, up to this move number on 19×19
    /// (scaled by the board's area). Many of them are equally good, so the
    /// policy alone would call them difficult.
    pub opening_moves: u32,
    /// Random variation, 0.3 = ±30 %.
    pub variation: f64,
}

impl Thinking {
    /// All rule violations, empty if valid.
    pub fn validate(&self) -> Vec<String> {
        let mut e = Vec::new();
        if self.steps.is_empty() || !self.steps.windows(2).all(|w| w[0] < w[1]) {
            e.push("thinking.steps must be a list of increasing seconds".into());
        }
        if self.steps.iter().any(|&s| s > MAX_SECS) {
            e.push(format!("thinking.steps must not exceed {MAX_SECS} seconds"));
        }
        if !(self.exponent.is_finite() && self.exponent > 0.0) {
            e.push("thinking.exponent must be positive".into());
        }
        if !(0.0..=1.0).contains(&self.variation) {
            e.push("thinking.variation must be between 0 and 1".into());
        }
        e
    }
}

/// Upper bound for a configured wait.
pub const MAX_SECS: u32 = 600;

/// Share of the wait that is left on the very first move.
const FIRST_MOVE: f64 = 0.1;

/// How obvious the reply is, 0..1. `human` is the human net's policy if a
/// human-like opponent plays: it says what is obvious to a person of that
/// rank.
///
/// At full strength it is the policy share of KataGo's move. The weakened
/// ranks and the human-like opponents often play an unlikely move by chance
/// and would think longest about their worst moves, so there it is the share
/// of the policy's top move.
pub fn obviousness(strength: AiStrength, after: &Response, human: Option<&[f64]>) -> f64 {
    let guide = match strength {
        AiStrength::Rank { .. } => after.policy.as_deref(),
        _ => human,
    };
    let p = match guide {
        Some(policy) => policy.iter().copied().fold(0.0, f64::max),
        None => after.best().map_or(1.0, |m| m.prior),
    };
    p.clamp(0.0, 1.0)
}

/// The wait before the AI's reply. `moves` is the number of moves on the
/// board, `longest` the player's setting (zero = no wait).
pub fn think_time(
    cfg: &Thinking,
    longest: Duration,
    obvious: f64,
    moves: usize,
    size: u8,
    rng: &mut Rng,
) -> Duration {
    let difficulty = (1.0 - obvious.clamp(0.0, 1.0)).powf(cfg.exponent);
    let area = f64::from(size).powi(2) / 361.0;
    let opening_end = f64::from(cfg.opening_moves) * area;
    let opening = if (moves as f64) < opening_end {
        FIRST_MOVE + (1.0 - FIRST_MOVE) * moves as f64 / opening_end
    } else {
        1.0
    };
    let roll = rng.below(2001) as f64 / 1000.0 - 1.0; // -1..=1
    let chance = 1.0 + cfg.variation * roll;
    longest.mul_f64((difficulty * opening * chance).clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FeedbackConfig;

    const LONGEST: Duration = Duration::from_secs(30);

    fn cfg() -> Thinking {
        FeedbackConfig::default().thinking
    }

    /// Average wait in seconds over many rolls.
    fn mean(obvious: f64, moves: usize, size: u8) -> f64 {
        let mut rng = Rng::new(7);
        let n = 2000;
        (0..n)
            .map(|_| think_time(&cfg(), LONGEST, obvious, moves, size, &mut rng).as_secs_f64())
            .sum::<f64>()
            / f64::from(n)
    }

    #[test]
    fn averages_match_the_table_in_the_issue() {
        for (p, secs) in [(0.9, 0.03), (0.5, 3.75), (0.3, 10.3), (0.05, 25.0)] {
            let got = mean(p, 100, 19);
            assert!((got - secs).abs() < 0.6, "p={p}: {got:.2} s, want {secs}");
        }
    }

    #[test]
    fn obvious_moves_are_faster() {
        let waits: Vec<f64> = [0.95, 0.7, 0.4, 0.1]
            .iter()
            .map(|&p| mean(p, 100, 19))
            .collect();
        assert!(waits.windows(2).all(|w| w[0] < w[1]), "{waits:?}");
    }

    #[test]
    fn never_longer_than_the_setting() {
        let mut rng = Rng::new(1);
        for _ in 0..1000 {
            assert!(think_time(&cfg(), LONGEST, 0.0, 200, 19, &mut rng) <= LONGEST);
        }
        let none = think_time(&cfg(), Duration::ZERO, 0.0, 200, 19, &mut rng);
        assert_eq!(none, Duration::ZERO);
    }

    #[test]
    fn opening_moves_are_faster_and_scale_with_the_board() {
        assert!(mean(0.1, 0, 19) < 3.0);
        assert!(mean(0.1, 0, 19) < mean(0.1, 10, 19));
        assert!(mean(0.1, 10, 19) < mean(0.1, 40, 19));
        // 9×9: the opening is over after a few moves.
        assert!(mean(0.1, 10, 9) > mean(0.1, 10, 19));
    }

    #[test]
    fn invalid_values_are_reported() {
        assert!(cfg().validate().is_empty());
        let bad = Thinking {
            steps: vec![5, 5],
            exponent: 0.0,
            opening_moves: 0,
            variation: 2.0,
        };
        assert_eq!(bad.validate().len(), 3);
    }
}
