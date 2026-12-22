//! Typed KataGo analysis-engine queries and responses.
//!
//! Protocol reference: KataGo `docs/Analysis_Engine.md`. One JSON object per
//! line on stdin (queries) and stdout (responses). Field names are camelCase.

use go_core::{Color, Game, Move, to_gtp};
use serde::{Deserialize, Serialize};

/// Rules object sent to KataGo. Matches `go_core`: area scoring, positional
/// superko, no suicide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RulesSpec {
    pub ko: String,
    pub scoring: String,
    pub tax: String,
    pub suicide: bool,
    pub has_button: bool,
    pub white_handicap_bonus: String,
}

impl Default for RulesSpec {
    fn default() -> Self {
        RulesSpec {
            ko: "POSITIONAL".into(),
            scoring: "AREA".into(),
            tax: "NONE".into(),
            suicide: false,
            has_button: false,
            white_handicap_bonus: "0".into(),
        }
    }
}

/// One analysis query.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub id: String,
    /// `[["B","Q16"],["W","D4"],["B","pass"]]`
    pub moves: Vec<[String; 2]>,
    /// Setup / handicap stones, `[["B","D4"],["B","Q16"]]`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub initial_stones: Vec<[String; 2]>,
    /// Who moves first when that is not Black (handicap games).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub initial_player: Option<String>,
    pub rules: RulesSpec,
    pub komi: f32,
    pub board_x_size: u8,
    pub board_y_size: u8,
    /// Which positions to analyse: turn `n` is the position after `n` moves.
    /// `None` = only the final position.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub analyze_turns: Option<Vec<usize>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_visits: Option<u32>,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub include_policy: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub include_ownership: bool,
    /// Seconds between partial results (`isDuringSearch: true`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub report_during_search_every: Option<f64>,
    /// Per-query config overrides, e.g. `{"wideRootNoise": 0.04}`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub override_settings: Option<serde_json::Value>,
}

impl Query {
    /// Builds a query for the moves of `game` (from an empty board).
    pub fn for_game(id: impl Into<String>, game: &Game) -> Self {
        let size = game.size();
        let moves = game
            .moves()
            .map(|(c, m)| {
                let v = match m {
                    Move::Play { point } => to_gtp(point, size),
                    Move::Pass => "pass".to_string(),
                };
                [c.letter().to_string(), v]
            })
            .collect();
        let setup = game.setup();
        let initial_stones = setup
            .black
            .iter()
            .map(|&p| (Color::Black, p))
            .chain(setup.white.iter().map(|&p| (Color::White, p)))
            .map(|(c, p)| [c.letter().to_string(), to_gtp(p, size)])
            .collect();
        let initial_player =
            (setup.first != Color::Black).then(|| setup.first.letter().to_string());
        Query {
            id: id.into(),
            moves,
            initial_stones,
            initial_player,
            rules: RulesSpec::default(),
            komi: game.komi(),
            board_x_size: size,
            board_y_size: size,
            analyze_turns: None,
            max_visits: None,
            include_policy: false,
            include_ownership: false,
            report_during_search_every: None,
            override_settings: None,
        }
    }

    pub fn turns(mut self, turns: Vec<usize>) -> Self {
        self.analyze_turns = Some(turns);
        self
    }

    pub fn visits(mut self, v: u32) -> Self {
        self.max_visits = Some(v);
        self
    }

    /// Asks for `humanPolicy`: how a person with `profile` (e.g. `rank_5k`)
    /// would play the last position of `game`.
    ///
    /// Unlike in an analysis, the recent moves count: people answer them.
    pub fn human(id: impl Into<String>, game: &Game, profile: &str) -> Self {
        let mut q = Query::for_game(id, game)
            .turns(vec![game.move_count()])
            .visits(1);
        q.include_policy = true;
        q.override_settings = Some(serde_json::json!({
            "humanSLProfile": profile,
            "ignorePreRootHistory": false,
            "rootNumSymmetriesToSample": 2,
        }));
        q
    }

    /// Number of final responses KataGo will send for this query.
    pub fn expected_responses(&self) -> usize {
        self.analyze_turns.as_ref().map_or(1, |t| t.len().max(1))
    }
}

/// One candidate move. Values are from the perspective set by
/// `reportAnalysisWinratesAs` (Kiai uses `BLACK`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveInfo {
    /// GTP vertex or `"pass"`.
    #[serde(rename = "move")]
    pub mv: String,
    pub visits: u32,
    pub winrate: f64,
    pub score_lead: f64,
    pub prior: f64,
    /// 0 = KataGo's best move.
    pub order: u32,
    #[serde(default)]
    pub pv: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RootInfo {
    pub winrate: f64,
    pub score_lead: f64,
    pub visits: u32,
    /// `"B"` or `"W"`.
    pub current_player: String,
}

impl RootInfo {
    pub fn to_move(&self) -> Color {
        if self.current_player == "W" {
            Color::White
        } else {
            Color::Black
        }
    }
}

/// Analysis of one position (one turn of a query).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Response {
    pub id: String,
    pub turn_number: usize,
    #[serde(default)]
    pub is_during_search: bool,
    pub move_infos: Vec<MoveInfo>,
    pub root_info: RootInfo,
    /// Row-major, length N*N, then one entry for pass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<Vec<f64>>,
    /// Like `policy`, from the human net at the query's `humanSLProfile`
    /// (needs `-human-model` and `includePolicy`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human_policy: Option<Vec<f64>>,
    /// Row-major, length N*N, +1 = Black owns (with `BLACK` perspective).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ownership: Option<Vec<f64>>,
}

impl Response {
    /// KataGo's best move (`order == 0`).
    pub fn best(&self) -> Option<&MoveInfo> {
        self.move_infos.iter().min_by_key(|m| m.order)
    }

    /// Candidates sorted best first.
    pub fn ranked(&self) -> Vec<&MoveInfo> {
        let mut v: Vec<&MoveInfo> = self.move_infos.iter().collect();
        v.sort_by_key(|m| m.order);
        v
    }

    /// Info for a specific move, if KataGo searched it.
    pub fn find(&self, gtp: &str) -> Option<&MoveInfo> {
        self.move_infos
            .iter()
            .find(|m| m.mv.eq_ignore_ascii_case(gtp))
    }
}

/// Anything KataGo can print on stdout.
#[derive(Debug, Clone, PartialEq)]
pub enum EngineMessage {
    Analysis(Box<Response>),
    /// Query rejected or failed. `id` is missing for unparseable input.
    Error {
        id: Option<String>,
        message: String,
    },
    Warning {
        id: Option<String>,
        message: String,
    },
    /// Query ended without results (e.g. terminated before it started).
    NoResults {
        id: String,
        turn_number: Option<usize>,
    },
    /// Acknowledgement of an action such as `terminate`.
    Ack,
}

impl EngineMessage {
    pub fn parse(line: &str) -> Result<Self, serde_json::Error> {
        let v: serde_json::Value = serde_json::from_str(line)?;
        let id = v.get("id").and_then(|i| i.as_str()).map(str::to_string);
        let text = |k: &str| v.get(k).map(|e| e.as_str().unwrap_or_default().to_string());
        if let Some(message) = text("error") {
            return Ok(EngineMessage::Error { id, message });
        }
        if let Some(message) = text("warning") {
            return Ok(EngineMessage::Warning { id, message });
        }
        if v.get("action").is_some() {
            return Ok(EngineMessage::Ack);
        }
        if v.get("noResults").and_then(|b| b.as_bool()) == Some(true) {
            return Ok(EngineMessage::NoResults {
                id: id.unwrap_or_default(),
                turn_number: v
                    .get("turnNumber")
                    .and_then(|t| t.as_u64())
                    .map(|t| t as usize),
            });
        }
        Ok(EngineMessage::Analysis(Box::new(serde_json::from_value(
            v,
        )?)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use go_core::Point;

    #[test]
    fn handicap_game_sends_initial_stones_and_player() {
        let mut g = Game::with_handicap(19, 0.5, 2).unwrap();
        g.play(Point::new(16, 16)).unwrap(); // W R3
        let v = serde_json::to_value(Query::for_game("h", &g)).unwrap();
        assert_eq!(
            v["initialStones"],
            serde_json::json!([["B", "D4"], ["B", "Q16"]])
        );
        assert_eq!(v["initialPlayer"], "W");
        assert_eq!(v["moves"], serde_json::json!([["W", "R3"]]));
        let even = serde_json::to_value(Query::for_game("e", &Game::new(9, 7.0).unwrap())).unwrap();
        assert!(even.get("initialStones").is_none() && even.get("initialPlayer").is_none());
    }

    #[test]
    fn query_for_game_serializes_like_katago_expects() {
        let mut g = Game::new(19, 7.5).unwrap();
        g.play(Point::new(15, 3)).unwrap(); // Q16
        g.pass().unwrap();
        let q = Query::for_game("q1", &g).turns(vec![1, 2]).visits(100);
        let v: serde_json::Value = serde_json::to_value(&q).unwrap();
        assert_eq!(v["moves"], serde_json::json!([["B", "Q16"], ["W", "pass"]]));
        assert_eq!(v["boardXSize"], 19);
        assert_eq!(v["analyzeTurns"], serde_json::json!([1, 2]));
        assert_eq!(v["maxVisits"], 100);
        assert_eq!(v["rules"]["ko"], "POSITIONAL");
        assert!(v.get("includePolicy").is_none());
        assert_eq!(q.expected_responses(), 2);
    }

    #[test]
    fn parse_error_warning_ack_noresults() {
        assert_eq!(
            EngineMessage::parse(r#"{"error":"bad","id":"a","field":"x"}"#).unwrap(),
            EngineMessage::Error {
                id: Some("a".into()),
                message: "bad".into()
            }
        );
        assert!(matches!(
            EngineMessage::parse(r#"{"warning":"w","id":"a"}"#).unwrap(),
            EngineMessage::Warning { .. }
        ));
        assert_eq!(
            EngineMessage::parse(r#"{"action":"terminate","id":"t","terminateId":"a"}"#).unwrap(),
            EngineMessage::Ack
        );
        assert_eq!(
            EngineMessage::parse(
                r#"{"id":"a","isDuringSearch":false,"noResults":true,"turnNumber":3}"#
            )
            .unwrap(),
            EngineMessage::NoResults {
                id: "a".into(),
                turn_number: Some(3)
            }
        );
    }
}
