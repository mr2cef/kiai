//! A scripted engine for tests: no process, deterministic answers.

use crate::{AnalysisStream, Engine, EngineError, Query, Response};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

type Handler = dyn Fn(&Query) -> Result<Vec<Response>, EngineError> + Send + Sync;

/// Answers each query with the responses produced by a closure.
/// Records all queries and terminations for assertions.
#[derive(Clone)]
pub struct FakeEngine {
    handler: Arc<Handler>,
    queries: Arc<Mutex<Vec<Query>>>,
    terminated: Arc<Mutex<Vec<String>>>,
}

impl FakeEngine {
    pub fn new(
        handler: impl Fn(&Query) -> Result<Vec<Response>, EngineError> + Send + Sync + 'static,
    ) -> Self {
        FakeEngine {
            handler: Arc::new(handler),
            queries: Arc::default(),
            terminated: Arc::default(),
        }
    }

    /// All queries received so far.
    pub fn queries(&self) -> Vec<Query> {
        self.queries.lock().unwrap().clone()
    }

    /// Ids passed to [`Engine::terminate`].
    pub fn terminated(&self) -> Vec<String> {
        self.terminated.lock().unwrap().clone()
    }
}

impl Engine for FakeEngine {
    fn analyze(&self, query: Query) -> Result<AnalysisStream, EngineError> {
        self.queries.lock().unwrap().push(query.clone());
        let (tx, rx) = mpsc::unbounded_channel();
        match (self.handler)(&query) {
            Ok(responses) => {
                for mut r in responses {
                    r.id = query.id.clone();
                    let _ = tx.send(Ok(r));
                }
            }
            Err(e) => {
                let _ = tx.send(Err(e));
            }
        }
        Ok(rx)
    }

    fn terminate(&self, id: &str) {
        self.terminated.lock().unwrap().push(id.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RootInfo, collect_final};
    use go_core::Game;

    fn resp(turn: usize) -> Response {
        Response {
            id: String::new(),
            turn_number: turn,
            is_during_search: false,
            move_infos: vec![],
            root_info: RootInfo {
                winrate: 0.5,
                score_lead: 0.0,
                visits: 1,
                current_player: "B".into(),
            },
            policy: None,
            ownership: None,
        }
    }

    #[tokio::test]
    async fn returns_scripted_responses_sorted() {
        let e = FakeEngine::new(|_| Ok(vec![resp(2), resp(1)]));
        let q = Query::for_game("x", &Game::new(9, 7.0).unwrap());
        let out = collect_final(e.analyze(q).unwrap()).await.unwrap();
        assert_eq!(
            out.iter().map(|r| r.turn_number).collect::<Vec<_>>(),
            [1, 2]
        );
        assert_eq!(out[0].id, "x");
        assert_eq!(e.queries().len(), 1);
    }

    #[tokio::test]
    async fn propagates_errors() {
        let e = FakeEngine::new(|_| Err(EngineError::Died));
        let q = Query::for_game("x", &Game::new(9, 7.0).unwrap());
        assert_eq!(
            collect_final(e.analyze(q).unwrap()).await,
            Err(EngineError::Died)
        );
    }
}
