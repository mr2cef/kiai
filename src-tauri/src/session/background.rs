//! Analyses besides the turn itself: pondering while the human thinks, and
//! counting after two passes.

use super::*;

/// A stone counts as dead when KataGo gives its point to the opponent with
/// at least this ownership.
const DEAD_OWNERSHIP: f64 = 0.5;
/// Visits for the final count (at least; the game's setting if higher).
const COUNT_VISITS: u32 = 400;

impl Session {
    /// Counts a game that ended by two passes: KataGo's ownership decides
    /// which stones are dead, and `go_core` scores without them.
    pub(super) fn spawn_count(&self, generation: u64) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.count(generation).await {
                let mut inner = this.inner.lock().await;
                if inner.generation != generation {
                    return;
                }
                // Keep the plain area score (dead stones counted as alive).
                inner.count = None;
                Self::send_online(
                    &inner,
                    net::Msg::Count {
                        dead: Vec::new(),
                        ownership: Vec::new(),
                    },
                );
                let state = snapshot(&inner);
                drop(inner);
                this.sink.emit(Event::Error {
                    message: format!("Could not count the game: {e}"),
                });
                if let Some(s) = state {
                    this.sink.emit(Event::State(Box::new(s)));
                }
            }
        });
    }

    async fn count(&self, generation: u64) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.query_seq += 1;
            let id = format!("c{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            let mut q = Query::for_game(id.clone(), game)
                .turns(vec![game.move_count()])
                .visits(inner.opts.visits.max(COUNT_VISITS));
            q.include_ownership = true;
            inner.running_query = Some(id);
            q
        };
        let result = engine::collect_final(
            engine
                .analyze(query)
                .map_err(|e| SessionError::Engine(e.to_string()))?,
        )
        .await
        .map_err(|e| SessionError::Engine(e.to_string()))?
        .pop()
        .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;
        let ownership = result
            .ownership
            .ok_or_else(|| SessionError::Engine("KataGo returned no ownership".into()))?;

        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        inner.running_query = None;
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        let dead = dead_stones(game.board(), &ownership);
        game.rescore(&dead);
        Self::send_online(
            &inner,
            net::Msg::Count {
                dead: dead.clone(),
                ownership: ownership.clone(),
            },
        );
        inner.count = Some(Count::Done { ownership, dead });
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state)));
        Ok(())
    }

    /// Analyses the human's position in the background (see [`Ponder`]).
    pub(super) fn spawn_ponder(&self, generation: u64) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.ponder(generation).await {
                // Not fatal: the next rating analyses both positions itself.
                log::warn!("background analysis failed: {e}");
            }
        });
    }

    async fn ponder(&self, generation: u64) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(());
            }
            inner.query_seq += 1;
            let id = format!("p{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            if game.is_over() {
                return Ok(());
            }
            let q = Query::for_game(id.clone(), game)
                .turns(vec![game.move_count()])
                .visits(inner.opts.visits);
            inner.ponder = Some(Ponder {
                query_id: id,
                result: None,
            });
            q
        };
        let id = query.id.clone();
        let result = engine::collect_final(
            engine
                .analyze(query)
                .map_err(|e| SessionError::Engine(e.to_string()))?,
        )
        .await
        .map_err(|e| SessionError::Engine(e.to_string()))?
        .pop()
        .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;

        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        let urgent = coach::is_urgent(&inner.feedback, &result);
        let move_number = result.turn_number;
        let Some(p) = inner.ponder.as_mut().filter(|p| p.query_id == id) else {
            return Ok(());
        };
        p.result = Some(result);
        let cue = urgent
            .then(|| coach::resolve_urgent(&inner.feedback))
            .flatten();
        let state = snapshot(&inner).expect("game");
        drop(inner);
        if let Some(cue) = cue {
            self.sink.emit(Event::Urgent { move_number, cue });
        }
        self.sink.emit(Event::State(Box::new(state)));
        Ok(())
    }
}

/// Stones on points that `ownership` (row-major, +1 = Black) gives to the
/// other color.
pub(super) fn dead_stones(board: &Board, ownership: &[f64]) -> Vec<Point> {
    let size = usize::from(board.size());
    board
        .points()
        .filter_map(|(p, c)| {
            let v = *ownership.get(usize::from(p.y) * size + usize::from(p.x))?;
            match c? {
                Color::Black if v <= -DEAD_OWNERSHIP => Some(p),
                Color::White if v >= DEAD_OWNERSHIP => Some(p),
                _ => None,
            }
        })
        .collect()
}
