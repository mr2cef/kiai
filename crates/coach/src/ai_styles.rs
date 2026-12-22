//! Weakened AI opponents: KaTrain-style "pick" policy sampling.
//!
//! The AI looks at only `n` randomly chosen legal moves and plays the one
//! KataGo's policy net likes best among them. Seeing fewer moves means
//! missing more good ones, so a smaller `n` is a weaker player. An obvious
//! move (policy ≥ [`OVERRIDE_POLICY`]) is always played, so even weak
//! levels answer ataris and similar forcing moves.
//!
//! `n = legal moves × pick_fraction(rank)`; see the table in
//! `docs/ARCHITECTURE.md` ("AI opponent"). At 9 dan the AI looks at every
//! legal move, i.e. it plays the policy net's favourite without search.
//! Stronger than that is [`AiStrength::Full`] (search on top).

use go_core::{Move, Point};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// An amateur Go rank: 30k (beginner) … 1k, then 1d … 9d.
/// Written as `"15k"` or `"2d"` in JSON and TOML.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub enum Rank {
    Kyu(u8),
    Dan(u8),
}

impl Rank {
    /// One continuous scale, lower = stronger: 1k = 1, 1d = 0, 2d = -1.
    pub fn kyu_scale(self) -> f64 {
        match self {
            Rank::Kyu(k) => f64::from(k),
            Rank::Dan(d) => 1.0 - f64::from(d),
        }
    }
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rank::Kyu(k) => write!(f, "{k}k"),
            Rank::Dan(d) => write!(f, "{d}d"),
        }
    }
}

impl FromStr for Rank {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let s = s.trim().to_ascii_lowercase();
        let err = || format!("invalid rank {s:?} (1k–30k or 1d–9d)");
        let (num, unit) = s.split_at(s.len().saturating_sub(1));
        let n: u8 = num.parse().map_err(|_| err())?;
        match unit {
            "k" if (1..=30).contains(&n) => Ok(Rank::Kyu(n)),
            "d" if (1..=9).contains(&n) => Ok(Rank::Dan(n)),
            _ => Err(err()),
        }
    }
}

impl TryFrom<String> for Rank {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        s.parse()
    }
}

impl From<Rank> for String {
    fn from(r: Rank) -> String {
        r.to_string()
    }
}

/// Weakest selectable rank.
pub const WEAKEST_KYU: u8 = 20;

/// The selectable ranks, weakest first: 20k … 1k, 1d … 9d.
pub fn levels() -> Vec<Rank> {
    (1..=WEAKEST_KYU)
        .rev()
        .map(Rank::Kyu)
        .chain((1..=9).map(Rank::Dan))
        .collect()
}

/// Policy share at which the top move is always played.
pub const OVERRIDE_POLICY: f64 = 0.8;

/// How the AI chooses its moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum AiStrength {
    /// KataGo's best move after search.
    #[default]
    Full,
    /// Policy sampling calibrated to roughly this rank.
    Rank { rank: Rank },
    /// Plays like a person of this rank (KataGo's human net). `classic`:
    /// in the opening style from before AlphaZero.
    Human {
        rank: Rank,
        #[serde(default)]
        classic: bool,
    },
    /// Plays like professionals around this year (KataGo's human net).
    Pro { year: u16 },
}

/// Years the human net knows professional games from.
pub const PRO_YEARS: std::ops::RangeInclusive<u16> = 1800..=2023;

impl AiStrength {
    /// Whether the AI needs the raw policy (`includePolicy`).
    pub fn needs_policy(self) -> bool {
        matches!(self, AiStrength::Rank { .. })
    }

    /// KataGo's `humanSLProfile`, for opponents that need the human net.
    pub fn human_profile(self) -> Option<String> {
        match self {
            AiStrength::Full | AiStrength::Rank { .. } => None,
            AiStrength::Human { rank, classic } => {
                // The human net knows 20k to 9d.
                let rank = match rank {
                    Rank::Kyu(k) => Rank::Kyu(k.min(WEAKEST_KYU)),
                    dan => dan,
                };
                let style = if classic { "preaz" } else { "rank" };
                Some(format!("{style}_{rank}"))
            }
            AiStrength::Pro { year } => {
                let year = year.clamp(*PRO_YEARS.start(), *PRO_YEARS.end());
                Some(format!("proyear_{year}"))
            }
        }
    }
}

/// The opponent's name in the UI and in saved games.
impl fmt::Display for AiStrength {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AiStrength::Full => f.write_str("KataGo"),
            AiStrength::Rank { rank } => write!(f, "KataGo ({rank})"),
            AiStrength::Human {
                rank,
                classic: false,
            } => write!(f, "Human-like {rank}"),
            AiStrength::Human {
                rank,
                classic: true,
            } => write!(f, "Human-like {rank}, classic"),
            AiStrength::Pro { year } => write!(f, "Pro style, around {year}"),
        }
    }
}

/// Fraction of the legal moves the AI looks at.
///
/// - Kyu: 0.6 at 1k, halving every 5 ranks weaker (≈ 0.04 at 20k).
/// - Dan: rising linearly from 0.6 at 1k to 1.0 at 9d, so every dan rank
///   differs and 9d is the pure policy.
pub fn pick_fraction(rank: Rank) -> f64 {
    let r = rank.kyu_scale(); // 1k = 1, 9d = -8
    if r >= 1.0 {
        0.6 * 2f64.powf(-(r - 1.0) / 5.0)
    } else {
        (0.6 + 0.4 * (1.0 - r) / 9.0).min(1.0)
    }
}

/// Small deterministic PRNG (SplitMix64), so tests are reproducible and no
/// dependency is needed. Not for anything security-related.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (`n > 0`).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// Uniform in `0.0..1.0`.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Chooses a move from KataGo's `policy` (row-major from the top-left,
/// `size²` entries plus pass last, `-1` = illegal).
pub fn pick_move(policy: &[f64], size: u8, rank: Rank, rng: &mut Rng) -> Move {
    let cells = usize::from(size) * usize::from(size);
    let at = |i: usize| policy.get(i).copied().unwrap_or(-1.0);
    let to_move = |i: usize| {
        if i >= cells {
            Move::Pass
        } else {
            Move::Play {
                point: Point::new((i % usize::from(size)) as u8, (i / usize::from(size)) as u8),
            }
        }
    };

    // The top move (pass included) wins if it is obvious, or if it is pass:
    // a weak AI should not fill its own eyes at the end of the game.
    let top = (0..=cells).max_by(|&a, &b| at(a).total_cmp(&at(b)));
    if let Some(t) = top
        && (t == cells || at(t) >= OVERRIDE_POLICY)
    {
        return to_move(t);
    }

    let mut legal: Vec<usize> = (0..cells).filter(|&i| at(i) >= 0.0).collect();
    if legal.is_empty() {
        return Move::Pass;
    }
    let n = ((legal.len() as f64 * pick_fraction(rank)).round() as usize).clamp(1, legal.len());
    // Partial Fisher-Yates: the first `n` entries become a random sample.
    for i in 0..n {
        let j = i + rng.below(legal.len() - i);
        legal.swap(i, j);
    }
    let best = legal[..n]
        .iter()
        .copied()
        .max_by(|&a, &b| at(a).total_cmp(&at(b)))
        .expect("n >= 1");
    to_move(best)
}

/// Chooses a move the way people of the profile do: at random, weighted by
/// the human net's policy (same layout as in [`pick_move`]). Always taking
/// the top move would be stronger than the rank.
///
/// Never passes while a move is left: the human net can pass too early, so
/// the caller passes when KataGo's normal net does.
pub fn pick_human_move(human_policy: &[f64], size: u8, rng: &mut Rng) -> Move {
    let side = usize::from(size);
    let weights = &human_policy[..human_policy.len().min(side * side)];
    let total: f64 = weights.iter().filter(|w| **w > 0.0).sum();
    if total <= 0.0 {
        return Move::Pass;
    }
    let mut left = rng.unit() * total;
    let mut choice = None;
    for (i, &w) in weights.iter().enumerate().filter(|(_, w)| **w > 0.0) {
        choice = Some(i);
        left -= w;
        if left < 0.0 {
            break;
        }
    }
    choice.map_or(Move::Pass, |i| Move::Play {
        point: Point::new((i % side) as u8, (i / side) as u8),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 9×9 policy where cell `i` has weight proportional to `0.9^i`, so a
    /// lower index is a better move. Pass is unlikely.
    fn ranked_policy() -> Vec<f64> {
        let w: Vec<f64> = (0..81).map(|i| 0.9f64.powi(i)).collect();
        let total: f64 = w.iter().sum::<f64>() * 1.01;
        let mut p: Vec<f64> = w.iter().map(|x| x / total).collect();
        p.push(0.0001);
        p
    }

    fn index(m: Move) -> usize {
        match m {
            Move::Play { point } => usize::from(point.y) * 9 + usize::from(point.x),
            Move::Pass => 81,
        }
    }

    #[test]
    fn fraction_halves_every_five_ranks() {
        assert!((pick_fraction(Rank::Kyu(1)) - 0.6).abs() < 1e-9);
        assert!((pick_fraction(Rank::Kyu(6)) - 0.3).abs() < 1e-9);
        assert!(pick_fraction(Rank::Kyu(20)) < 0.05);
        assert!((pick_fraction(Rank::Dan(9)) - 1.0).abs() < 1e-9);
        let all: Vec<f64> = levels().into_iter().map(pick_fraction).collect();
        for w in all.windows(2) {
            assert!(w[0] < w[1], "every rank is distinct and stronger: {all:?}");
        }
    }

    #[test]
    fn ranks_parse_and_print() {
        for (s, r) in [
            ("15k", Rank::Kyu(15)),
            ("2d", Rank::Dan(2)),
            ("1K", Rank::Kyu(1)),
        ] {
            assert_eq!(s.parse::<Rank>(), Ok(r));
        }
        assert_eq!(Rank::Dan(3).to_string(), "3d");
        for bad in ["0k", "31k", "10d", "5", "d", "abc", ""] {
            assert!(bad.parse::<Rank>().is_err(), "{bad}");
        }
        let json = serde_json::to_string(&AiStrength::Rank { rank: Rank::Dan(2) }).unwrap();
        assert_eq!(json, r#"{"type":"rank","rank":"2d"}"#);
        assert_eq!(
            serde_json::from_str::<AiStrength>(&json).unwrap(),
            AiStrength::Rank { rank: Rank::Dan(2) }
        );
    }

    #[test]
    fn stronger_levels_pick_better_moves_on_average() {
        let policy = ranked_policy();
        let ranks: Vec<Rank> = levels().into_iter().step_by(4).collect(); // 20k 16k … 
        let avg: Vec<f64> = ranks
            .iter()
            .map(|&rank| {
                let mut rng = Rng::new(42);
                let total: usize = (0..2000)
                    .map(|_| index(pick_move(&policy, 9, rank, &mut rng)))
                    .sum();
                total as f64 / 2000.0
            })
            .collect();
        for w in avg.windows(2) {
            assert!(w[0] > w[1], "{ranks:?} must get stronger: {avg:?}");
        }
    }

    #[test]
    fn human_opponents_name_their_profile() {
        let human = |rank: &str, classic| AiStrength::Human {
            rank: rank.parse().unwrap(),
            classic,
        };
        for (s, profile, name) in [
            (human("5k", false), Some("rank_5k"), "Human-like 5k"),
            (
                human("2d", true),
                Some("preaz_2d"),
                "Human-like 2d, classic",
            ),
            (human("25k", false), Some("rank_20k"), "Human-like 25k"),
            (
                AiStrength::Pro { year: 1985 },
                Some("proyear_1985"),
                "Pro style, around 1985",
            ),
            (
                AiStrength::Pro { year: 2040 },
                Some("proyear_2023"),
                "Pro style, around 2040",
            ),
            (AiStrength::Full, None, "KataGo"),
        ] {
            assert_eq!(s.human_profile().as_deref(), profile);
            assert_eq!(s.to_string(), name);
        }
        let json = r#"{"type":"human","rank":"5k"}"#;
        assert_eq!(
            serde_json::from_str::<AiStrength>(json).unwrap(),
            human("5k", false)
        );
    }

    #[test]
    fn human_moves_follow_the_policy_shares() {
        let mut policy = vec![-1.0; 82];
        policy[3] = 0.6;
        policy[40] = 0.2;
        policy[7] = 0.0;
        policy[81] = 0.2; // pass: never picked here
        let mut rng = Rng::new(3);
        let mut count = [0usize; 82];
        for _ in 0..4000 {
            count[index(pick_human_move(&policy, 9, &mut rng))] += 1;
        }
        assert_eq!(count[3] + count[40], 4000, "only legal, likely moves");
        let share = count[3] as f64 / 4000.0;
        assert!((share - 0.75).abs() < 0.03, "{share}");
    }

    #[test]
    fn human_passes_only_without_a_move() {
        let mut rng = Rng::new(3);
        assert_eq!(pick_human_move(&[-1.0; 82], 9, &mut rng), Move::Pass);
        assert_eq!(pick_human_move(&[], 9, &mut rng), Move::Pass);
    }

    #[test]
    fn obvious_move_is_always_played() {
        let mut policy = vec![0.001; 82];
        policy[40] = 0.9;
        let mut rng = Rng::new(1);
        for _ in 0..100 {
            assert_eq!(index(pick_move(&policy, 9, Rank::Kyu(20), &mut rng)), 40);
        }
    }

    #[test]
    fn passes_when_pass_is_the_top_move_and_never_plays_illegal() {
        let mut policy = vec![-1.0; 82];
        policy[3] = 0.1;
        policy[81] = 0.5;
        let mut rng = Rng::new(7);
        let weak = Rank::Kyu(20);
        assert_eq!(pick_move(&policy, 9, weak, &mut rng), Move::Pass);
        policy[81] = 0.01;
        for _ in 0..50 {
            assert_eq!(index(pick_move(&policy, 9, weak, &mut rng)), 3);
        }
        assert_eq!(pick_move(&[-1.0; 82], 9, weak, &mut rng), Move::Pass);
    }

    #[test]
    fn rng_is_deterministic_and_in_range() {
        let (mut a, mut b) = (Rng::new(5), Rng::new(5));
        for _ in 0..100 {
            let x = a.below(7);
            assert_eq!(x, b.below(7));
            assert!(x < 7);
        }
    }
}
