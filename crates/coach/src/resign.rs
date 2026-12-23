//! When the AI resigns.
//!
//! Follows the settings KataGo ships for human-like opponents
//! (`gtp_human5k_example.cfg`: 40 points; `gtp_human9d_search_example.cfg`:
//! 20 points; both after 0.4 moves per point of the board). Weaker players
//! fight on for longer in a lost game. The other ranks are read off a line
//! through those two.

use crate::ai_styles::AiStrength;

/// The AI resigns below this win chance, when the player's shows as 100 %.
const WINRATE: f64 = 0.005;
/// Not before this many moves per point of the board: move 144 on 19×19.
const MOVES_PER_POINT: f64 = 0.4;
/// How many of its turns in a row the game must have been lost.
pub const RESIGN_TURNS: usize = 10;
/// Points behind on 19×19, by [`crate::Rank::kyu_scale`] (9d = -8, 1d = 0).
const BEHIND: [(f64, f64); 5] = [
    (-8.0, 20.0),
    (0.0, 32.0),
    (5.0, 40.0),
    (10.0, 50.0),
    (20.0, 60.0),
];

/// A position from the AI's point of view.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Standing {
    /// The AI's win chance, 0–1.
    pub winrate: f64,
    /// How many points the AI is behind.
    pub behind: f64,
}

/// How many points the AI must be behind to resign.
pub fn resign_margin(strength: AiStrength, size: u8) -> f64 {
    let board = match size {
        ..=9 => 0.5,
        10..=13 => 0.75,
        _ => 1.0,
    };
    let strongest = BEHIND[0];
    let points = match strength {
        AiStrength::Full | AiStrength::Pro { .. } => strongest.1,
        AiStrength::Rank { rank } | AiStrength::Human { rank, .. } => {
            let r = rank.kyu_scale();
            BEHIND
                .windows(2)
                .find(|w| r <= w[1].0)
                .map_or(BEHIND[BEHIND.len() - 1].1, |w| {
                    let ((r0, p0), (r1, p1)) = (w[0], w[1]);
                    p0 + (p1 - p0) * (r.max(r0) - r0) / (r1 - r0)
                })
        }
    };
    points * board
}

/// Whether the AI resigns after `moves` moves. `standings`: the positions in
/// which it had to move, the present one first; `None` if one is unknown.
pub fn resigns(
    strength: AiStrength,
    size: u8,
    moves: usize,
    standings: impl IntoIterator<Item = Option<Standing>>,
) -> bool {
    let first = (MOVES_PER_POINT * f64::from(size) * f64::from(size)) as usize;
    let margin = resign_margin(strength, size);
    let lost = |s: Option<Standing>| s.is_some_and(|s| s.winrate < WINRATE && s.behind > margin);
    moves >= first
        && standings
            .into_iter()
            .take(RESIGN_TURNS)
            .take_while(|s| lost(*s))
            .count()
            == RESIGN_TURNS
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_styles::levels;

    fn rank(r: &str) -> AiStrength {
        AiStrength::Rank {
            rank: r.parse().unwrap(),
        }
    }

    fn always(winrate: f64, behind: f64) -> Vec<Option<Standing>> {
        vec![Some(Standing { winrate, behind }); RESIGN_TURNS]
    }

    #[test]
    fn weaker_opponents_fight_on_for_longer() {
        for (r, points) in [
            ("20k", 60.0),
            ("10k", 50.0),
            ("5k", 40.0),
            ("1d", 32.0),
            ("9d", 20.0),
        ] {
            assert_eq!(resign_margin(rank(r), 19), points, "{r}");
        }
        assert_eq!(resign_margin(rank("30k"), 19), 60.0);
        assert_eq!(resign_margin(AiStrength::Full, 19), 20.0);
        assert_eq!(resign_margin(AiStrength::Pro { year: 1950 }, 19), 20.0);
        let all: Vec<f64> = levels()
            .into_iter()
            .map(|rank| {
                resign_margin(
                    AiStrength::Human {
                        rank,
                        classic: false,
                    },
                    19,
                )
            })
            .collect();
        assert!(all.windows(2).all(|w| w[0] > w[1]), "{all:?}");
    }

    #[test]
    fn small_boards_need_less() {
        assert_eq!(resign_margin(rank("5k"), 13), 30.0);
        assert_eq!(resign_margin(rank("5k"), 9), 20.0);
        for (size, first) in [(19, 144), (13, 67), (9, 32)] {
            assert!(!resigns(
                AiStrength::Full,
                size,
                first - 1,
                always(0.0, 99.0)
            ));
            assert!(resigns(AiStrength::Full, size, first, always(0.0, 99.0)));
        }
    }

    #[test]
    fn only_when_far_behind_and_without_a_chance() {
        let at = |w, b| resigns(rank("5k"), 19, 200, always(w, b));
        assert!(at(0.001, 41.0));
        assert!(!at(0.001, 39.0), "close enough to count");
        assert!(!at(0.01, 60.0), "still a chance");
    }

    #[test]
    fn one_blunder_is_not_enough() {
        let mut s = always(0.0, 99.0);
        s[RESIGN_TURNS - 1] = Some(Standing {
            winrate: 0.3,
            behind: 5.0,
        });
        assert!(!resigns(AiStrength::Full, 19, 200, s.clone()));
        s[RESIGN_TURNS - 1] = None;
        assert!(!resigns(AiStrength::Full, 19, 200, s.clone()));
        s.truncate(RESIGN_TURNS - 1);
        assert!(!resigns(AiStrength::Full, 19, 200, s));
    }
}
