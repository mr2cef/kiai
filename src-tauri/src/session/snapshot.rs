//! What the UI sees of a game.

use super::*;

/// Ratings shown on the board: more of them make it hard to read. The review
/// has them all.
const SHOWN_RATINGS: usize = 3;

pub(super) fn snapshot(inner: &Inner) -> Option<GameState> {
    let game = inner.game.as_ref()?;
    let (last_move, last_was_pass) = match game.last_move() {
        Some((_, Move::Play { point })) => (Some(point), false),
        Some((_, Move::Pass)) => (None, true),
        None => (None, false),
    };
    let last_rating = inner.ratings.last().map(|r| &r.rating);
    let human_turn = !game.is_over() && game.to_move() == inner.opts.human;
    let urgent = human_turn
        && inner
            .ponder
            .as_ref()
            .and_then(|p| p.result.as_ref())
            .is_some_and(|r| coach::is_urgent(&inner.feedback, r));
    let winrate = last_rating.map(|r| r.winrate_after);
    let no_feedback = inner.online.as_ref().is_some_and(|o| !o.feedback);
    let urgent = urgent && !no_feedback;
    let heartbeat = if game.is_over() || no_feedback {
        None
    } else {
        coach::resolve_heartbeat(&inner.feedback, winrate.unwrap_or(0.5))
    };
    Some(GameState {
        size: game.size(),
        komi: game.komi(),
        stones: game.board().rows(),
        to_move: game.to_move(),
        human: inner.opts.human,
        opponent: inner.opts.strength.to_string(),
        move_number: game.move_count(),
        last_move,
        last_was_pass,
        captures_black: game.captures_by(Color::Black),
        captures_white: game.captures_by(Color::White),
        result: game.result(),
        thinking: inner.thinking,
        can_hurry: inner.thinking && inner.hurry.is_some(),
        // A point can be played again after a capture (ko): a rating belongs
        // to the stone, not to the point.
        ratings: inner
            .ratings
            .iter()
            .skip(inner.ratings.len().saturating_sub(SHOWN_RATINGS))
            .filter(|r| {
                r.point
                    .is_none_or(|p| game.placed_by(p) == Some(r.move_number))
            })
            .cloned()
            .collect(),
        winrate,
        score_lead: last_rating.map(|r| r.score_lead_after),
        urgent,
        heartbeat,
        stone_sound: coach::resolve_stone_for(&inner.feedback, game.move_count()),
        capture_sound: (game.last_captured() > 0)
            .then(|| coach::resolve_capture(&inner.feedback))
            .flatten(),
        ko: if human_turn {
            ko_points(game)
        } else {
            Vec::new()
        },
        counting: matches!(inner.count, Some(Count::Running)),
        ownership: match &inner.count {
            Some(Count::Done { ownership, .. }) => Some(ownership.clone()),
            _ => None,
        },
        dead: match &inner.count {
            Some(Count::Done { dead, .. }) => dead.clone(),
            _ => Vec::new(),
        },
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
