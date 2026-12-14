//! Game summary for the review: accuracy, moves per grade, biggest mistakes.
//! See `docs/FEEDBACK_MODEL.md` ("Game summary").

use crate::{FeedbackConfig, Grade, MoveRating};
use go_core::Color;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Accuracy of one move: `100 × ACCURACY_BASE^(point loss / board scale)`.
/// A perfect move scores 100; each (19×19-equivalent) point lost costs 25 %
/// of what is left: 1 point → 75, 3 points → 42, 6 points → 18.
pub const ACCURACY_BASE: f64 = 0.75;

/// How many of the worst moves the summary lists per player.
pub const BIGGEST_MISTAKES: usize = 3;

/// One listed mistake.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mistake {
    /// 1-based move number.
    pub move_number: usize,
    #[serde(rename = "move")]
    pub mv: String,
    pub grade: Grade,
    pub point_loss: f64,
    pub best: Option<String>,
}

/// Summary of one player's moves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerSummary {
    pub player: Color,
    pub moves: usize,
    /// 0–100, see [`ACCURACY_BASE`]. `None` without rated moves.
    pub accuracy: Option<f64>,
    pub average_point_loss: Option<f64>,
    /// Number of moves per grade (every grade present, possibly 0).
    pub grades: BTreeMap<Grade, usize>,
    /// Worst moves first, at most [`BIGGEST_MISTAKES`], only inaccuracies
    /// or worse.
    pub biggest_mistakes: Vec<Mistake>,
}

/// Accuracy (0–100) of a single move.
pub fn move_accuracy(cfg: &FeedbackConfig, size: u8, point_loss: f64) -> f64 {
    let scaled = point_loss.max(0.0) / cfg.scale_for(size);
    100.0 * ACCURACY_BASE.powf(scaled)
}

/// Summarizes rated moves `(move number, rating)` for Black and White.
pub fn summarize(
    cfg: &FeedbackConfig,
    size: u8,
    moves: &[(usize, &MoveRating)],
) -> [PlayerSummary; 2] {
    [Color::Black, Color::White].map(|player| {
        let mine: Vec<&(usize, &MoveRating)> =
            moves.iter().filter(|(_, r)| r.player == player).collect();
        let n = mine.len();
        let mut grades: BTreeMap<Grade, usize> = Grade::ALL.iter().map(|&g| (g, 0)).collect();
        for (_, r) in &mine {
            *grades.entry(r.grade).or_default() += 1;
        }
        let mean = |f: &dyn Fn(&MoveRating) -> f64| {
            (n > 0).then(|| mine.iter().map(|(_, r)| f(r)).sum::<f64>() / n as f64)
        };
        let mut worst: Vec<&(usize, &MoveRating)> = mine
            .iter()
            .copied()
            .filter(|(_, r)| r.grade >= Grade::Inaccuracy)
            .collect();
        worst.sort_by(|a, b| b.1.point_loss.total_cmp(&a.1.point_loss));
        PlayerSummary {
            player,
            moves: n,
            accuracy: mean(&|r| move_accuracy(cfg, size, r.point_loss)),
            average_point_loss: mean(&|r| r.point_loss),
            grades,
            biggest_mistakes: worst
                .into_iter()
                .take(BIGGEST_MISTAKES)
                .map(|&(move_number, r)| Mistake {
                    move_number,
                    mv: r.mv.clone(),
                    grade: r.grade,
                    point_loss: r.point_loss,
                    best: r.best.clone(),
                })
                .collect(),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Confidence;

    fn rating(player: Color, grade: Grade, loss: f64) -> MoveRating {
        MoveRating {
            player,
            mv: "D4".into(),
            grade,
            point_loss: loss,
            winrate_delta: 0.0,
            winrate_after: 0.5,
            score_lead_after: 0.0,
            best: Some("Q16".into()),
            was_urgent: false,
            confidence: Confidence::Final,
        }
    }

    #[test]
    fn accuracy_decays_with_point_loss_and_scales_by_board() {
        let c = FeedbackConfig::default();
        assert_eq!(move_accuracy(&c, 19, 0.0), 100.0);
        assert!((move_accuracy(&c, 19, 1.0) - 75.0).abs() < 1e-9);
        // 9x9 scale 0.5: one point there weighs like two on 19x19.
        assert!((move_accuracy(&c, 9, 1.0) - 56.25).abs() < 1e-9);
        assert_eq!(move_accuracy(&c, 19, -3.0), 100.0, "gains count as perfect");
    }

    #[test]
    fn summarizes_each_player_separately() {
        let c = FeedbackConfig::default();
        let rs = [
            rating(Color::Black, Grade::Excellent, 0.0),
            rating(Color::White, Grade::Blunder, 9.0),
            rating(Color::Black, Grade::Mistake, 4.0),
            rating(Color::White, Grade::Good, 1.0),
            rating(Color::Black, Grade::Inaccuracy, 2.0),
            rating(Color::Black, Grade::Blunder, 7.0),
            rating(Color::Black, Grade::Good, 1.0),
        ];
        let moves: Vec<(usize, &MoveRating)> =
            rs.iter().enumerate().map(|(i, r)| (i + 1, r)).collect();
        let [b, w] = summarize(&c, 19, &moves);
        assert_eq!((b.player, b.moves, w.moves), (Color::Black, 5, 2));
        assert_eq!(b.grades[&Grade::Blunder], 1);
        assert_eq!(b.grades[&Grade::Brilliant], 0, "every grade listed");
        assert!((b.average_point_loss.unwrap() - 2.8).abs() < 1e-9);
        let worst: Vec<usize> = b.biggest_mistakes.iter().map(|m| m.move_number).collect();
        assert_eq!(worst, [6, 3, 5], "worst first, top 3, no good moves");
        assert_eq!(w.biggest_mistakes.len(), 1);
        assert!(b.accuracy.unwrap() > w.accuracy.unwrap());
    }

    #[test]
    fn empty_game_has_no_accuracy() {
        let [b, w] = summarize(&FeedbackConfig::default(), 9, &[]);
        assert_eq!((b.accuracy, w.average_point_loss), (None, None));
        assert!(b.biggest_mistakes.is_empty());
    }
}
