//! KataGo's turn: rating the human's move and playing the reply.

use super::*;

/// AI resigns when its winrate drops below this after `RESIGN_MIN_MOVES`.
const RESIGN_WINRATE: f64 = 0.02;
const RESIGN_MIN_MOVES: usize = 30;

/// Seconds between partial results when the cue may fire early.
const PARTIAL_REPORT_SECS: f64 = 0.1;

/// A human move to rate: the move, the background analysis of the position
/// before it if that was ready, and its 1-based move number.
pub(super) type HumanMove = (Move, Option<Response>, usize);

impl Session {
    /// `human_move` is the move to rate (see [`HumanMove`]).
    pub(super) fn spawn_ai_turn(&self, generation: u64, human_move: Option<HumanMove>) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.ai_turn(generation, human_move).await {
                let mut inner = this.inner.lock().await;
                if inner.generation != generation {
                    return; // superseded (undo / new game): stale error
                }
                inner.thinking = false;
                inner.running_query = None;
                inner.hurry = None;
                let state = snapshot(&inner);
                drop(inner);
                this.sink.emit(Event::Error {
                    message: e.to_string(),
                });
                if let Some(s) = state {
                    this.sink.emit(Event::State(Box::new(s)));
                }
            }
        });
    }

    /// Asks the human net how a person of `profile` would play the current
    /// position. `None` if the turn was superseded.
    ///
    /// A query of its own: the human net should see the recent moves, while
    /// the rating of the player's move must not change.
    async fn human_policy(
        &self,
        engine: &Arc<dyn Engine>,
        generation: u64,
        profile: &str,
    ) -> Result<Option<Vec<f64>>, SessionError> {
        let query = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(None);
            }
            inner.query_seq += 1;
            let id = format!("h{}", inner.query_seq);
            let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
            let q = Query::human(id.clone(), game, profile);
            inner.running_query = Some(id);
            q
        };
        let failed = |e: engine::EngineError| SessionError::Engine(e.to_string());
        engine::collect_final(engine.analyze(query).map_err(failed)?)
            .await
            .map_err(failed)?
            .pop()
            .and_then(|r| r.human_policy)
            .map(Some)
            .ok_or_else(|| {
                SessionError::Engine(
                    "the human net is not loaded. Download it under Settings → Engine, \
                     or start a game against KataGo"
                        .into(),
                )
            })
    }

    /// Analyses the position, rates the human's move (`human_move`), and
    /// plays the reply. Stops silently when the turn is superseded.
    async fn ai_turn(
        &self,
        generation: u64,
        human_move: Option<HumanMove>,
    ) -> Result<(), SessionError> {
        let engine = self.engine().await?;
        let Some(mut turn) = self.begin_turn(generation, human_move).await? else {
            return Ok(());
        };
        let Some(Analysed { after, fired }) = self.await_analysis(&*engine, &mut turn).await?
        else {
            return Ok(());
        };

        let mut rated = turn.rate(&after)?;
        if let Some(r) = rated.take_if(|r| r.undone) {
            self.take_back(generation, r).await;
            return Ok(());
        }
        // Instant feedback comes before the AI answers. If the cue already
        // fired on a provisional result, only the stored rating is refined.
        let delayed = turn.feedback.mode == Mode::Delayed;
        if let Some(r) = rated.as_mut() {
            if fired {
                r.cue = None;
            }
            let announce = !delayed && !fired;
            if !self.publish_rating(generation, r, announce).await {
                return Ok(());
            }
        }
        if turn.online {
            self.finish_online(&turn, rated).await;
            return Ok(());
        }

        let Some(reply) = self.choose_reply(&engine, &turn, &after).await? else {
            return Ok(());
        };
        self.wait_to_reply(&mut turn, &after, &reply).await;
        if !self.play_reply(&turn, &after, &reply).await? {
            return Ok(());
        }
        if delayed && let Some(r) = rated {
            self.sink.emit(Event::MoveRated(Box::new(r)));
        }
        self.spawn_ponder(generation);
        Ok(())
    }

    /// Collects what the turn needs and builds its query. `None`: superseded.
    async fn begin_turn(
        &self,
        generation: u64,
        human_move: Option<HumanMove>,
    ) -> Result<Option<Turn>, SessionError> {
        let (human_move, before, move_number) = match human_move {
            Some((mv, before, n)) => (Some(mv), before, Some(n)),
            None => (None, None, None),
        };
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(None);
        }
        inner.query_seq += 1;
        let id = format!("q{}", inner.query_seq);
        let online = inner.online.is_some();
        let game = inner.game.as_ref().ok_or(SessionError::NoGame)?;
        // Online, the friend's reply may already be on the board.
        let n = move_number.unwrap_or_else(|| game.move_count());
        let size = game.size();
        let turns = if human_move.is_some() && before.is_none() {
            vec![n - 1, n]
        } else {
            vec![n]
        };
        let mut query = Query::for_game(id.clone(), game)
            .turns(turns)
            .visits(inner.opts.visits);
        let strength = inner.opts.strength;
        query.include_policy = strength.needs_policy();
        inner.running_query = Some(id);
        let seed = inner.rng.next_u64();
        let longest = Duration::from_secs(u64::from(
            inner.opts.thinking_secs.min(coach::pacing::MAX_SECS),
        ));
        let (tx, hurried) = oneshot::channel();
        if !online && !longest.is_zero() {
            inner.hurry = Some(tx);
        }
        Ok(Some(Turn {
            generation,
            query,
            started: tokio::time::Instant::now(),
            human_move,
            before,
            n,
            size,
            human: inner.opts.human,
            feedback: inner.feedback.clone(),
            strength,
            seed,
            online,
            longest,
            hurried,
        }))
    }

    /// Waits for KataGo's final analyses (no lock held). In instant mode the
    /// cue may fire on a partial result (`fire_on = provisional`, or
    /// `max_wait_ms` ran out); the final result then refines the stored
    /// rating silently. `None`: superseded.
    async fn await_analysis(
        &self,
        engine: &dyn Engine,
        turn: &mut Turn,
    ) -> Result<Option<Analysed>, SessionError> {
        let n = turn.n;
        let feedback = &turn.feedback;
        let early = turn.human_move.is_some()
            && feedback.mode == Mode::Instant
            && (feedback.fire_on == FireOn::Provisional || feedback.max_wait_ms > 0);
        let mut query = turn.query.clone();
        if early {
            query.report_during_search_every = Some(PARTIAL_REPORT_SECS);
        }
        turn.started = tokio::time::Instant::now();
        let deadline = turn.started
            + match feedback.fire_on {
                FireOn::Provisional => Duration::ZERO,
                FireOn::Final => Duration::from_millis(feedback.max_wait_ms),
            };
        let mut stream = engine
            .analyze(query)
            .map_err(|e| SessionError::Engine(e.to_string()))?;
        let mut after: Option<Response> = None;
        let mut fired = false;
        let mut waited = false;
        loop {
            let item = if early && !fired && !waited {
                tokio::select! {
                    biased;
                    it = stream.recv() => Some(it),
                    () = tokio::time::sleep_until(deadline) => None,
                }
            } else {
                Some(stream.recv().await)
            };
            match item {
                None => waited = true,
                Some(None) => break,
                Some(Some(Err(e))) => return Err(SessionError::Engine(e.to_string())),
                Some(Some(Ok(r))) => {
                    let slot = if r.turn_number == n {
                        &mut after
                    } else if turn.human_move.is_some() && r.turn_number + 1 == n {
                        &mut turn.before
                    } else {
                        continue;
                    };
                    // A partial never replaces a final.
                    if slot.as_ref().is_none_or(|old| old.is_during_search) {
                        *slot = Some(r);
                    }
                }
            }
            if early
                && !fired
                && waited
                && let (Some(mv), Some(b), Some(a)) = (turn.human_move, &turn.before, &after)
                && (b.is_during_search || a.is_during_search)
            {
                let r = turn.rate_move(mv, b, a);
                if !self.publish_rating(turn.generation, &r, true).await {
                    return Ok(None);
                }
                fired = true;
            }
        }
        let after = after
            .filter(|a| !a.is_during_search)
            .ok_or_else(|| SessionError::Engine("KataGo returned no analysis".into()))?;
        Ok(Some(Analysed { after, fired }))
    }

    /// Teaching mode: takes the move back, without a reply.
    async fn take_back(&self, generation: u64, rated: RatedMove) {
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return;
        }
        if let Some(g) = inner.game.as_mut() {
            g.undo();
        }
        inner.thinking = false;
        inner.running_query = None;
        inner.hurry = None;
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::MoveRated(Box::new(rated)));
        self.sink.emit(Event::State(Box::new(state)));
        self.spawn_ponder(generation);
    }

    /// Online, the friend replies. A delayed rating waits for that reply.
    async fn finish_online(&self, turn: &Turn, rated: Option<RatedMove>) {
        let mut inner = self.inner.lock().await;
        if inner.generation != turn.generation {
            return;
        }
        inner.running_query = None;
        let replied = inner.game.as_ref().map(Game::move_count) != Some(turn.n);
        if turn.feedback.mode == Mode::Delayed
            && let (Some(o), Some(r)) = (inner.online.as_mut(), rated)
        {
            if replied {
                drop(inner);
                self.sink.emit(Event::MoveRated(Box::new(r)));
            } else {
                o.delayed = Some(r);
            }
        }
    }

    /// The AI's move: KataGo's best one, a policy sample when weakened, or a
    /// move from the human net. KataGo decides when to pass. `None`:
    /// superseded.
    async fn choose_reply(
        &self,
        engine: &Arc<dyn Engine>,
        turn: &Turn,
        after: &Response,
    ) -> Result<Option<Reply>, SessionError> {
        let kata_passes = after
            .best()
            .is_some_and(|m| m.mv.eq_ignore_ascii_case("pass"));
        let human_policy = match turn.strength.human_profile() {
            Some(profile) if !kata_passes => {
                match self.human_policy(engine, turn.generation, &profile).await? {
                    Some(p) => Some(p),
                    None => return Ok(None),
                }
            }
            _ => None,
        };
        let mut rng = ai_styles::Rng::new(turn.seed);
        let gtp = |mv| match mv {
            Move::Play { point } => to_gtp(point, turn.size),
            Move::Pass => "pass".to_string(),
        };
        let mv = match (&human_policy, turn.strength, after.policy.as_deref()) {
            (Some(policy), _, _) => {
                Some(gtp(ai_styles::pick_human_move(policy, turn.size, &mut rng)))
            }
            (None, AiStrength::Rank { rank }, Some(policy)) => {
                Some(gtp(ai_styles::pick_move(policy, turn.size, rank, &mut rng)))
            }
            _ => after.best().map(|m| m.mv.clone()),
        };
        Ok(Some(Reply { mv, human_policy }))
    }

    /// Lets the reply take its time (`coach::pacing`), or until the user
    /// hurries. Computing counts towards the wait: a slow computer never
    /// waits on top.
    async fn wait_to_reply(&self, turn: &mut Turn, after: &Response, reply: &Reply) {
        let think = coach::think_time(
            &turn.feedback.thinking,
            turn.longest,
            coach::obviousness(turn.strength, after, reply.human_policy.as_deref()),
            turn.n,
            turn.size,
            &mut ai_styles::Rng::new(!turn.seed),
        );
        tokio::time::sleep_until(turn.started + self.timing.ai_delay).await;
        if think > self.timing.ai_delay {
            tokio::select! {
                () = tokio::time::sleep_until(turn.started + think) => {}
                _ = &mut turn.hurried => {}
            }
        }
    }

    /// Puts the reply on the board, or resigns. False if superseded.
    async fn play_reply(
        &self,
        turn: &Turn,
        after: &Response,
        reply: &Reply,
    ) -> Result<bool, SessionError> {
        let ai_winrate = match turn.human {
            // `after` is Black-perspective; AI is the opponent.
            Color::Black => 1.0 - after.root_info.winrate,
            Color::White => after.root_info.winrate,
        };
        let mut inner = self.inner.lock().await;
        if inner.generation != turn.generation {
            return Ok(false);
        }
        inner.running_query = None;
        inner.hurry = None;
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        if game.move_count() >= RESIGN_MIN_MOVES && ai_winrate < RESIGN_WINRATE {
            game.resign(turn.human.opponent())?;
        } else {
            match reply.mv.as_deref().map(|m| from_gtp(m, turn.size)) {
                Some(Ok(Some(p))) => {
                    if game.play(p).is_err() {
                        // Should not happen (same rules as KataGo); pass instead
                        // of getting stuck.
                        log::warn!("KataGo suggested illegal move {:?}", reply.mv);
                        game.pass()?;
                    }
                }
                _ => game.pass()?,
            }
        }
        let counted = matches!(game.result(), Some(GameResult::Score { .. }));
        inner.thinking = false;
        if counted {
            inner.count = Some(Count::Running);
        }
        let state = snapshot(&inner).expect("game");
        drop(inner);
        self.sink.emit(Event::State(Box::new(state)));
        if counted {
            self.spawn_count(turn.generation);
        }
        Ok(true)
    }
}

/// One turn of KataGo: what it was asked and under which settings.
struct Turn {
    generation: u64,
    query: Query,
    started: tokio::time::Instant,
    /// The human's move to rate, if this turn answers one.
    human_move: Option<Move>,
    /// Analysis of the position before that move.
    before: Option<Response>,
    /// Moves on the board when the turn began.
    n: usize,
    size: u8,
    human: Color,
    feedback: FeedbackConfig,
    strength: AiStrength,
    seed: u64,
    online: bool,
    longest: Duration,
    hurried: oneshot::Receiver<()>,
}

/// KataGo's final analysis of the position.
struct Analysed {
    after: Response,
    /// The cue already played on a provisional result.
    fired: bool,
}

struct Reply {
    /// GTP vertex or `pass`. `None`: KataGo has no move.
    mv: Option<String>,
    human_policy: Option<Vec<f64>>,
}

impl Turn {
    /// Rates the human's move on the final analysis.
    fn rate(&self, after: &Response) -> Result<Option<RatedMove>, SessionError> {
        let Some(mv) = self.human_move else {
            return Ok(None);
        };
        let before = self
            .before
            .as_ref()
            .filter(|b| !b.is_during_search)
            .ok_or_else(|| SessionError::Engine("missing analysis before move".into()))?;
        let mut r = self.rate_move(mv, before, after);
        // Teaching mode cannot take a move back from a friend.
        r.undone &= !self.online;
        Ok(Some(r))
    }

    /// Rates `mv` and resolves its cue.
    fn rate_move(&self, mv: Move, before: &Response, after: &Response) -> RatedMove {
        let (gtp, point) = match mv {
            Move::Play { point } => (to_gtp(point, self.size), Some(point)),
            Move::Pass => ("pass".to_string(), None),
        };
        let rating = coach::rate(&self.feedback, self.size, self.human, &gtp, before, after);
        RatedMove {
            move_number: self.n,
            point,
            cue: coach::resolve(&self.feedback, rating.grade),
            undone: coach::should_undo(&self.feedback, rating.grade),
            rating,
        }
    }
}
