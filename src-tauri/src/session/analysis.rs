//! Asking KataGo. Every position of a game is analysed once, right after it
//! arises; the rating of a move, the urgent cue, the AI's reply, the final
//! count and later the review all read the same result.

use super::*;

/// A stone counts as dead when KataGo gives its point to the opponent with
/// at least this ownership.
const DEAD_OWNERSHIP: f64 = 0.5;
/// Visits for the final count (at least; the user's setting if higher).
const COUNT_VISITS: u32 = 400;
/// Seconds between partial results, for a first guess when KataGo is slow.
const PARTIAL_REPORT_SECS: f64 = 0.2;

impl Session {
    /// Starts the analysis of the position after `turn` moves, unless it is
    /// done or under way.
    pub(super) fn analyse(&self, inner: &mut Inner, turn: usize) {
        if inner.done(turn).is_some() || inner.is_running(turn) {
            return;
        }
        let id = inner.next_query('p');
        let Some(game) = &inner.game else {
            return;
        };
        let counts = turn == game.move_count() && game.is_over();
        let visits = inner.visits.max(if counts { COUNT_VISITS } else { 0 });
        let mut query = Query::for_game(id.clone(), game)
            .turns(vec![turn])
            .visits(visits);
        query.include_policy = inner.opts.strength.needs_policy();
        query.include_ownership = true;
        query.report_during_search_every = Some(PARTIAL_REPORT_SECS);
        inner.running.insert(id, Some(turn));
        inner.failed = None;
        let generation = inner.generation;
        let this = self.clone();
        tokio::spawn(async move {
            let store = |inner: &mut Inner, result| {
                inner.analyses.insert(turn, Analysis { result, visits });
            };
            let done = this.ask(generation, query, store).await;
            let mut inner = this.inner.lock().await;
            if inner.generation != generation {
                return;
            }
            match done {
                Ok(_) => {
                    if let Some(a) = inner.analyses.get(&turn).filter(|_| inner.shares()) {
                        inner.tell(Msg::Analysis {
                            turn,
                            visits,
                            analysis: engine::Compact::of(&a.result),
                        });
                    }
                    this.analysed(&inner, turn);
                }
                Err(e) => {
                    log::warn!("analysis failed: {e}");
                    inner.failed = Some(e);
                    this.show(&inner);
                }
            }
            drop(inner);
            this.news.notify_waiters();
        });
    }

    /// Sends a query and passes its results to `take`. False: superseded.
    pub(super) async fn ask(
        &self,
        generation: u64,
        query: Query,
        mut take: impl FnMut(&mut Inner, Response) + Send,
    ) -> Result<bool, SessionError> {
        let id = query.id.clone();
        let fail = |e: engine::EngineError| SessionError::Engine(e.to_string());
        let result = async {
            let mut stream = self.engine().await?.analyze(query).map_err(fail)?;
            let mut complete = false;
            while let Some(item) = stream.recv().await {
                let r = item.map_err(fail)?;
                complete |= !r.is_during_search;
                let mut inner = self.inner.lock().await;
                if inner.generation != generation {
                    return Ok(());
                }
                take(&mut inner, r);
                drop(inner);
                self.news.notify_waiters();
            }
            complete
                .then_some(())
                .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))
        }
        .await;
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(false);
        }
        inner.running.remove(&id);
        result.map(|()| true)
    }

    /// Waits for the final analysis of a position. `None`: superseded.
    pub(super) async fn position(
        &self,
        generation: u64,
        turn: usize,
    ) -> Result<Option<Response>, SessionError> {
        loop {
            let news;
            {
                let inner = self.inner.lock().await;
                if inner.generation != generation {
                    return Ok(None);
                }
                if let Some(r) = inner.done(turn) {
                    return Ok(Some(r.clone()));
                }
                inner.expect(turn)?;
                news = self.news.notified();
            }
            news.await;
        }
    }

    /// A position has its final analysis: if the human has to move in it,
    /// they hear when it is urgent. An open review of the game takes it over
    /// with the state.
    pub(super) fn analysed(&self, inner: &Inner, turn: usize) {
        let over = inner.game.as_ref().is_none_or(Game::is_over);
        if !inner.has_feedback() || turn != inner.move_count() || !(over || inner.human_to_move()) {
            return;
        }
        if inner.is_urgent()
            && let Some(cue) = coach::resolve_urgent(&inner.feedback)
        {
            let move_number = turn;
            self.sink.emit(Event::Urgent { move_number, cue });
        }
        self.show(inner);
    }

    /// Counts a game that ended by two passes: KataGo's ownership decides
    /// which stones are dead, and `go_core` scores without them. Without
    /// KataGo the plain area score stays (dead stones counted as alive).
    pub(super) fn spawn_count(&self, generation: u64, turn: usize) {
        let this = self.clone();
        tokio::spawn(async move {
            let ownership = match this.position(generation, turn).await {
                Ok(None) => return,
                Ok(Some(r)) => r
                    .ownership
                    .ok_or_else(|| SessionError::Engine("KataGo returned no ownership".into())),
                Err(e) => Err(e),
            };
            let mut inner = this.inner.lock().await;
            if inner.generation != generation {
                return;
            }
            let (dead, ownership) = match (ownership, &inner.game) {
                (Ok(o), Some(game)) => (dead_stones(game.board(), &o), o),
                (Err(e), _) => {
                    this.sink.emit(Event::Error {
                        message: format!("Could not count the game: {e}"),
                    });
                    Default::default()
                }
                (_, None) => return,
            };
            inner.counted(dead.clone(), ownership.clone());
            inner.tell(Msg::Count { dead, ownership });
            this.show(&inner);
        });
    }
}

impl Inner {
    /// The final analysis of the position after `turn` moves.
    pub(super) fn done(&self, turn: usize) -> Option<&Response> {
        let r = &self.analyses.get(&turn)?.result;
        (!r.is_during_search).then_some(r)
    }

    fn is_running(&self, turn: usize) -> bool {
        self.running.values().any(|t| *t == Some(turn))
    }

    /// An error if the analysis of a position will never come.
    pub(super) fn expect(&self, turn: usize) -> Result<(), SessionError> {
        if self.done(turn).is_some() || self.is_running(turn) || self.is_guest() {
            return Ok(());
        }
        Err(self
            .failed
            .clone()
            .unwrap_or_else(|| SessionError::Engine("KataGo is not available".into())))
    }

    pub(super) fn is_urgent(&self) -> bool {
        self.human_to_move()
            && self.has_feedback()
            && self
                .done(self.move_count())
                .is_some_and(|r| coach::is_urgent(&self.feedback, r))
    }

    /// The result of the final count. No ownership: it did not work.
    pub(super) fn counted(&mut self, dead: Vec<Point>, ownership: Vec<f64>) {
        self.count = None;
        if let Some(game) = self.game.as_mut().filter(|_| !ownership.is_empty()) {
            game.rescore(&dead);
            self.count = Some(Count::Done { ownership, dead });
        }
    }

    /// Rates move `n` if the human played it and KataGo has seen the
    /// positions before and after it.
    pub(super) fn rated(&self, n: usize) -> Option<RatedMove> {
        let game = self.game.as_ref()?;
        let (color, mv) = game.moves().nth(n.checked_sub(1)?)?;
        if color != self.opts.human {
            return None;
        }
        let before = &self.analyses.get(&(n - 1))?.result;
        let after = &self.analyses.get(&n)?.result;
        let size = game.size();
        let rating = coach::rate(&self.feedback, size, color, &mv.to_gtp(size), before, after);
        Some(RatedMove {
            move_number: n,
            point: mv.point(),
            cue: coach::resolve(&self.feedback, rating.grade),
            // Nothing is taken back from a friend, or once the game is over.
            undone: coach::should_undo(&self.feedback, rating.grade)
                && self.online.is_none()
                && !game.is_over(),
            rating,
        })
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
