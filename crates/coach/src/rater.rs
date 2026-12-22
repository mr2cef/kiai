//! Turns KataGo's before/after analysis of a move into a [`MoveRating`].

use crate::{FeedbackConfig, Grade};
use engine::Response;
use go_core::Color;
use serde::{Deserialize, Serialize};

/// Minimum root visits for a rating to count as final.
pub const MIN_VISITS_FINAL: u32 = 20;
/// Candidates need this many visits before their values are trusted for
/// urgency detection.
const MIN_VISITS_CANDIDATE: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Provisional,
    Final,
}

/// Everything known about how good one move was.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveRating {
    pub player: Color,
    /// GTP vertex of the move played (or `"pass"`).
    #[serde(rename = "move")]
    pub mv: String,
    pub grade: Grade,
    /// Points lost compared with the position before the move (≥ 0).
    pub point_loss: f64,
    /// Change in the player's win probability (−1..1).
    pub winrate_delta: f64,
    /// Player's winrate after the move (0..1).
    pub winrate_after: f64,
    /// Player's score lead after the move.
    pub score_lead_after: f64,
    /// KataGo's preferred move before the player moved.
    pub best: Option<String>,
    /// Whether the position had one clearly best move.
    pub was_urgent: bool,
    pub confidence: Confidence,
}

/// Value from Black's perspective → `player`'s perspective.
fn lead_for(player: Color, black_lead: f64) -> f64 {
    match player {
        Color::Black => black_lead,
        Color::White => -black_lead,
    }
}

fn winrate_for(player: Color, black_winrate: f64) -> f64 {
    match player {
        Color::Black => black_winrate,
        Color::White => 1.0 - black_winrate,
    }
}

/// Whether the analysed position has one move that is clearly better than
/// all others (gap ≥ `urgent_gap` points). Values in Black's perspective.
pub fn is_urgent(cfg: &FeedbackConfig, position: &Response) -> bool {
    let player = position.root_info.to_move();
    let ranked: Vec<_> = position
        .ranked()
        .into_iter()
        .filter(|m| m.visits >= MIN_VISITS_CANDIDATE)
        .collect();
    match ranked.as_slice() {
        [first, second, ..] => {
            lead_for(player, first.score_lead) - lead_for(player, second.score_lead)
                >= cfg.urgent_gap
        }
        _ => false,
    }
}

/// Grade for a point loss on a board of `size`, before softening.
pub fn grade_for_loss(cfg: &FeedbackConfig, size: u8, loss: f64) -> Grade {
    let s = cfg.scale_for(size);
    let t = &cfg.thresholds;
    if loss < t.excellent * s {
        Grade::Excellent
    } else if loss < t.good * s {
        Grade::Good
    } else if loss < t.inaccuracy * s {
        Grade::Inaccuracy
    } else if loss < t.mistake * s {
        Grade::Mistake
    } else {
        Grade::Blunder
    }
}

/// Rates the move `played` (GTP) by `player`.
///
/// `before` is the analysis of the position the player faced, `after` the
/// analysis of the position after the move. Both must use Black's
/// perspective (`reportAnalysisWinratesAs = BLACK`).
pub fn rate(
    cfg: &FeedbackConfig,
    board_size: u8,
    player: Color,
    played: &str,
    before: &Response,
    after: &Response,
) -> MoveRating {
    let best = before.best().map(|m| m.mv.clone());
    let played_best = best
        .as_deref()
        .is_some_and(|b| b.eq_ignore_ascii_case(played));

    let lead_before = lead_for(player, before.root_info.score_lead);
    let lead_after = lead_for(player, after.root_info.score_lead);
    // If the player chose KataGo's top move, any difference is search noise.
    let point_loss = if played_best {
        0.0
    } else {
        (lead_before - lead_after).max(0.0)
    };

    let wr_before = winrate_for(player, before.root_info.winrate);
    let wr_after = winrate_for(player, after.root_info.winrate);

    let was_urgent = is_urgent(cfg, before);
    let mut grade = if played_best && was_urgent {
        Grade::Brilliant
    } else {
        grade_for_loss(cfg, board_size, point_loss)
    };

    let decided = (wr_before - 0.5).abs() > cfg.decided_margin;
    if cfg.soften_when_decided && decided && grade > Grade::Good {
        grade = grade.better();
    }

    let provisional = before.is_during_search
        || after.is_during_search
        || before.root_info.visits < MIN_VISITS_FINAL
        || after.root_info.visits < MIN_VISITS_FINAL;

    MoveRating {
        player,
        mv: played.to_string(),
        grade,
        point_loss,
        winrate_delta: wr_after - wr_before,
        winrate_after: wr_after,
        score_lead_after: lead_after,
        best,
        was_urgent,
        confidence: if provisional {
            Confidence::Provisional
        } else {
            Confidence::Final
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::{MoveInfo, RootInfo};

    fn mi(mv: &str, order: u32, lead: f64, visits: u32) -> MoveInfo {
        MoveInfo {
            mv: mv.into(),
            visits,
            winrate: 0.5,
            score_lead: lead,
            prior: 0.1,
            order,
            pv: vec![],
        }
    }

    /// Position with `to_move`, Black-perspective lead/winrate and candidates.
    fn pos(to_move: &str, lead: f64, wr: f64, cands: Vec<MoveInfo>) -> Response {
        Response {
            id: "t".into(),
            turn_number: 0,
            is_during_search: false,
            move_infos: cands,
            root_info: RootInfo {
                winrate: wr,
                score_lead: lead,
                visits: 100,
                current_player: to_move.into(),
            },
            policy: None,
            human_policy: None,
            ownership: None,
        }
    }

    fn cfg() -> FeedbackConfig {
        FeedbackConfig::default()
    }

    /// Black to move at even game; candidates D4 (best, +0.5) and C3 (+0.0).
    fn before_black() -> Response {
        pos(
            "B",
            0.5,
            0.52,
            vec![mi("D4", 0, 0.5, 50), mi("C3", 1, 0.0, 20)],
        )
    }

    #[test]
    fn grades_by_point_loss_on_19x19() {
        // (black lead after move, expected grade)
        let cases = [
            (0.3, Grade::Excellent), // loss 0.2
            (-0.5, Grade::Good),     // loss 1.0
            (-1.5, Grade::Inaccuracy),
            (-4.0, Grade::Mistake),
            (-10.0, Grade::Blunder),
        ];
        for (after_lead, want) in cases {
            let after = pos("W", after_lead, 0.5, vec![]);
            let r = rate(&cfg(), 19, Color::Black, "Q4", &before_black(), &after);
            assert_eq!(r.grade, want, "after lead {after_lead}");
            assert!((r.point_loss - (0.5 - after_lead)).abs() < 1e-9);
        }
    }

    #[test]
    fn white_perspective_is_flipped() {
        // White to move; Black leads by 1 (White -1). After White's move Black
        // leads by 5 -> White lost 4 points.
        let before = pos("W", 1.0, 0.6, vec![mi("E5", 0, 1.0, 50)]);
        let after = pos("B", 5.0, 0.8, vec![]);
        let r = rate(&cfg(), 19, Color::White, "A1", &before, &after);
        assert!((r.point_loss - 4.0).abs() < 1e-9);
        assert_eq!(r.grade, Grade::Mistake);
        assert!((r.winrate_delta - (-0.2)).abs() < 1e-9);
        assert!((r.winrate_after - 0.2).abs() < 1e-9);
        assert!((r.score_lead_after - (-5.0)).abs() < 1e-9);
    }

    #[test]
    fn gains_count_as_zero_loss() {
        let after = pos("W", 3.0, 0.7, vec![]);
        let r = rate(&cfg(), 19, Color::Black, "C3", &before_black(), &after);
        assert_eq!(r.point_loss, 0.0);
        assert_eq!(r.grade, Grade::Excellent);
    }

    #[test]
    fn best_move_is_zero_loss_even_with_noise() {
        let after = pos("W", -0.4, 0.5, vec![]); // noisy: looks like 0.9 loss
        let r = rate(&cfg(), 19, Color::Black, "d4", &before_black(), &after);
        assert_eq!(r.point_loss, 0.0);
        assert_eq!(r.best.as_deref(), Some("D4"));
    }

    #[test]
    fn board_scale_makes_small_boards_stricter() {
        // 1.0 point loss: Good on 19x19, Inaccuracy on 9x9 (scale 0.5).
        let after = pos("W", -0.5, 0.5, vec![]);
        assert_eq!(
            rate(&cfg(), 19, Color::Black, "C3", &before_black(), &after).grade,
            Grade::Good
        );
        assert_eq!(
            rate(&cfg(), 9, Color::Black, "C3", &before_black(), &after).grade,
            Grade::Inaccuracy
        );
    }

    #[test]
    fn urgent_and_brilliant() {
        // Only one good move: D4 +2, next best -4 (gap 6 >= 3).
        let before = pos(
            "B",
            2.0,
            0.6,
            vec![mi("D4", 0, 2.0, 50), mi("C3", 1, -4.0, 10)],
        );
        assert!(is_urgent(&cfg(), &before));
        let after = pos("W", 2.0, 0.6, vec![]);
        let r = rate(&cfg(), 19, Color::Black, "D4", &before, &after);
        assert_eq!(r.grade, Grade::Brilliant);
        assert!(r.was_urgent);
        // Missing the urgent move is just graded by loss.
        let after_bad = pos("W", -4.0, 0.3, vec![]);
        let r = rate(&cfg(), 19, Color::Black, "C3", &before, &after_bad);
        assert_eq!(r.grade, Grade::Blunder);
        assert!(r.was_urgent);
    }

    #[test]
    fn urgency_ignores_low_visit_candidates_and_flips_for_white() {
        let noisy = pos(
            "B",
            0.0,
            0.5,
            vec![mi("D4", 0, 5.0, 50), mi("C3", 1, -9.0, 1)],
        );
        assert!(!is_urgent(&cfg(), &noisy));
        // White to move: Black-perspective leads -5 (best for W) vs +1.
        let w = pos(
            "W",
            -5.0,
            0.2,
            vec![mi("D4", 0, -5.0, 40), mi("C3", 1, 1.0, 10)],
        );
        assert!(is_urgent(&cfg(), &w));
    }

    #[test]
    fn decided_games_soften_by_one_step() {
        // Black already at 98%: a 4-point loss is Mistake -> Inaccuracy.
        let before = pos("B", 30.0, 0.98, vec![mi("D4", 0, 30.0, 50)]);
        let after = pos("W", 26.0, 0.97, vec![]);
        let r = rate(&cfg(), 19, Color::Black, "C3", &before, &after);
        assert_eq!(r.grade, Grade::Inaccuracy);
        let mut c = cfg();
        c.soften_when_decided = false;
        assert_eq!(
            rate(&c, 19, Color::Black, "C3", &before, &after).grade,
            Grade::Mistake
        );
    }

    #[test]
    fn confidence() {
        let after = pos("W", 0.0, 0.5, vec![]);
        let r = rate(&cfg(), 19, Color::Black, "C3", &before_black(), &after);
        assert_eq!(r.confidence, Confidence::Final);
        let mut partial = after.clone();
        partial.is_during_search = true;
        let r = rate(&cfg(), 19, Color::Black, "C3", &before_black(), &partial);
        assert_eq!(r.confidence, Confidence::Provisional);
    }

    #[test]
    fn rates_recorded_katago_output() {
        let data = include_str!("../../engine/tests/fixtures/opening_19x19.jsonl");
        let rs: Vec<Response> = data
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        // Turn 1 = before White's D4, turn 2 = after it.
        let r = rate(&cfg(), 19, Color::White, "D4", &rs[0], &rs[1]);
        assert!(r.point_loss < 0.5, "{r:?}");
        assert!(matches!(r.grade, Grade::Excellent | Grade::Brilliant));
    }
}
