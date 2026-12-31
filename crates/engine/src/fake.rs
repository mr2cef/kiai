//! A scripted engine for tests: no process, deterministic answers.

use crate::{AnalysisStream, Engine, EngineError, Query, Response};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::mpsc;

type Handler = dyn Fn(&Query) -> Result<Vec<Response>, EngineError> + Send + Sync;

/// Answers each query with the responses produced by a closure.
/// Records all queries and terminations for assertions.
///
/// Partial results (`is_during_search`) are sent at once. Final results are
/// sent at once too, or after [`FakeEngine::final_delay`] to mimic a slow
/// search (needs a Tokio runtime). A query terminated before that is answered
/// with [`EngineError::Cancelled`], like by KataGo.
#[derive(Clone)]
pub struct FakeEngine {
    handler: Arc<Handler>,
    queries: Arc<Mutex<Vec<Query>>>,
    terminated: Arc<Mutex<Vec<String>>>,
    final_delay: Duration,
}

impl FakeEngine {
    pub fn new(
        handler: impl Fn(&Query) -> Result<Vec<Response>, EngineError> + Send + Sync + 'static,
    ) -> Self {
        FakeEngine {
            handler: Arc::new(handler),
            queries: Arc::default(),
            terminated: Arc::default(),
            final_delay: Duration::ZERO,
        }
    }

    /// Delays final results by `d`; partial results still arrive at once.
    pub fn final_delay(mut self, d: Duration) -> Self {
        self.final_delay = d;
        self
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
                let (partial, finals): (Vec<_>, Vec<_>) = responses
                    .into_iter()
                    .map(|mut r| {
                        r.id = query.id.clone();
                        r
                    })
                    .partition(|r| r.is_during_search);
                for r in partial {
                    let _ = tx.send(Ok(r));
                }
                if self.final_delay.is_zero() {
                    for r in finals {
                        let _ = tx.send(Ok(r));
                    }
                } else {
                    let delay = self.final_delay;
                    let terminated = self.terminated.clone();
                    tokio::spawn(async move {
                        tokio::time::sleep(delay).await;
                        if terminated.lock().unwrap().contains(&query.id) {
                            let _ = tx.send(Err(EngineError::Cancelled));
                            return;
                        }
                        for r in finals {
                            let _ = tx.send(Ok(r));
                        }
                    });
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
            human_policy: None,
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
    async fn partials_arrive_before_delayed_finals() {
        let e = FakeEngine::new(|_| {
            let mut p = resp(1);
            p.is_during_search = true;
            Ok(vec![resp(1), p])
        })
        .final_delay(Duration::from_millis(20));
        let q = Query::for_game("x", &Game::new(9, 7.0).unwrap());
        let mut s = e.analyze(q).unwrap();
        assert!(s.recv().await.unwrap().unwrap().is_during_search);
        assert!(!s.recv().await.unwrap().unwrap().is_during_search);
        assert!(s.recv().await.is_none());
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
