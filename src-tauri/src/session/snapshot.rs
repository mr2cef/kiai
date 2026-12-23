//! What the UI sees of a game.

use super::*;

/// Ratings shown on the board: more of them make it hard to read. The review
/// has them all.
const SHOWN_RATINGS: usize = 3;

pub(super) fn snapshot(inner: &Inner) -> Option<GameState> {
    let game = inner.game.as_ref()?;
    let last = game.last_move().map(|(_, mv)| mv);
    let mut ratings: Vec<RatedMove> = (1..=game.move_count())
        .rev()
        .filter_map(|n| inner.rated(n))
        .take(SHOWN_RATINGS)
        .collect();
    ratings.reverse();
    let last_rating = ratings.last().map(|r| r.rating.clone());
    let winrate = last_rating.as_ref().map(|r| r.winrate_after);
    // A point can be played again after a capture (ko): a rating belongs to
    // the stone, not to the point.
    ratings.retain(|r| {
        r.point
            .is_none_or(|p| game.placed_by(p) == Some(r.move_number))
    });
    let (ownership, dead) = match &inner.count {
        Some(Count::Done { ownership, dead }) => (Some(ownership.clone()), dead.clone()),
        _ => (None, Vec::new()),
    };
    Some(GameState {
        size: game.size(),
        komi: game.komi(),
        stones: game.board().rows(),
        to_move: game.to_move(),
        human: inner.opts.human,
        opponent: inner.opponent(),
        move_number: game.move_count(),
        last_move: last.and_then(Move::point),
        last_was_pass: last == Some(Move::Pass),
        captures_black: game.captures_by(Color::Black),
        captures_white: game.captures_by(Color::White),
        result: game.result(),
        thinking: inner.thinking,
        can_hurry: inner.thinking && inner.hurry.is_some(),
        ratings,
        winrate,
        score_lead: last_rating.map(|r| r.score_lead_after),
        urgent: inner.is_urgent(),
        heartbeat: if game.is_over() || !inner.has_feedback() {
            None
        } else {
            coach::resolve_heartbeat(&inner.feedback, winrate.unwrap_or(0.5))
        },
        stone_sound: coach::resolve_stone_for(&inner.feedback, game.move_count()),
        capture_sound: (game.last_captured() > 0)
            .then(|| coach::resolve_capture(&inner.feedback))
            .flatten(),
        ko: if inner.human_to_move() {
            ko_points(game)
        } else {
            Vec::new()
        },
        counting: matches!(inner.count, Some(Count::Running)),
        ownership,
        dead,
        online: inner.online.as_ref().map(|o| OnlineInfo {
            host: o.host,
            feedback: o.feedback,
            connected: o.connected,
        }),
    })
}

/// Empty points where `game`'s player to move may not play because of ko.
pub(super) fn ko_points(game: &Game) -> Vec<Point> {
    game.board()
        .points()
        .filter(|(p, c)| {
            c.is_none()
                && matches!(
                    game.check(*p),
                    Err(go_core::GameError::Illegal(IllegalMove::Ko))
                )
        })
        .map(|(p, _)| p)
        .collect()
}
