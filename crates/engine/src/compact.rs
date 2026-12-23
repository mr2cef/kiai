//! An analysis without what other people's screens do not need, for sending.

use crate::{MoveInfo, Response, RootInfo};
use serde::{Deserialize, Serialize};

/// How much of the best move's line is sent on.
const LINE: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Compact {
    root: RootInfo,
    moves: Vec<MoveInfo>,
    /// Percent, +100 = Black.
    ownership: Option<Vec<i8>>,
}

impl Compact {
    pub fn of(r: &Response) -> Self {
        let round = |v: f64, by: f64| (v * by).round() / by;
        let mut moves = r.move_infos.clone();
        moves.sort_by_key(|m| m.order);
        for m in &mut moves {
            // Only the best line is shown.
            m.pv.truncate(if m.order == 0 { LINE } else { 0 });
            m.winrate = round(m.winrate, 1e4);
            m.score_lead = round(m.score_lead, 1e3);
            m.prior = round(m.prior, 1e4);
        }
        Compact {
            root: r.root_info.clone(),
            moves,
            ownership: r
                .ownership
                .as_ref()
                .map(|o| o.iter().map(|v| (v * 100.0).round() as i8).collect()),
        }
    }

    pub fn into_response(self) -> Response {
        Response {
            id: String::new(),
            turn_number: 0,
            is_during_search: false,
            move_infos: self.moves,
            root_info: self.root,
            policy: None,
            human_policy: None,
            ownership: self
                .ownership
                .map(|o| o.into_iter().map(|v| f64::from(v) / 100.0).collect()),
        }
    }
}
