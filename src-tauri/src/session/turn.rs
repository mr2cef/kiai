//! What follows a move, whoever played it: its rating, and the AI's reply.

use super::*;

/// The AI resigns below this winrate, when the player's shows as 100 %, ...
const RESIGN_WINRATE: f64 = 0.005;
/// ... but only in the endgame: from this move on 19×19, and in proportion
/// to the number of points on smaller boards.
const ENDGAME_MOVE: usize = 200;

/// Whether the AI gives up after `moves` moves.
pub(super) fn gives_up(moves: usize, size: u8, winrate: f64) -> bool {
    let points = usize::from(size) * usize::from(size);
    moves >= ENDGAME_MOVE * points / (19 * 19) && winrate < RESIGN_WINRATE
}

/// The AI's reply still to come.
struct Reply {
    /// The longest it may take.
    longest: Duration,
    /// Ends the wait.
    hurried: oneshot::Receiver<()>,
}

impl Session {
    /// The one place that decides how the game goes on after the position
    /// has changed. `rate`: the human has just played.
    pub(super) fn go_on(&self, inner: &mut Inner, rate: bool) {
        let Some(game) = &inner.game else {
            return;
        };
        let (n, generation) = (inner.move_count(), inner.generation);
        let passed_out = matches!(game.result(), Some(GameResult::Score { .. }));
        let replies = inner.online.is_none() && !game.is_over() && !inner.human_to_move();
        let rate = rate && inner.has_feedback();
        let counts = passed_out && !inner.is_guest();
        inner.thinking = replies;
        inner.hurry = None;
        inner.count = passed_out.then_some(Count::Running);
        if inner.analyses_here() && (!game.is_over() || passed_out) {
            // The one before is there already unless something went wrong.
            if rate {
                self.analyse(inner, n - 1);
            }
            self.analyse(inner, n);
        } else if counts {
            self.analyse(inner, n);
        }
        let reply = replies.then(|| {
            let secs = inner.opts.thinking_secs.min(coach::pacing::MAX_SECS);
            let (tx, hurried) = oneshot::channel();
            inner.hurry = (secs > 0).then_some(tx);
            Reply {
                longest: Duration::from_secs(secs.into()),
                hurried,
            }
        });
        self.show(inner);
        if counts {
            self.spawn_count(generation, n);
        }
        if rate || reply.is_some() {
            self.spawn_turn(generation, n, rate, reply);
        } else if inner.done(n).is_some() {
            self.analysed(inner, n);
        }
    }

    fn spawn_turn(&self, generation: u64, n: usize, rate: bool, reply: Option<Reply>) {
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(e) = this.turn(generation, n, rate, reply).await {
                let mut inner = this.inner.lock().await;
                if inner.generation != generation {
                    return; // superseded (undo / new game): stale error
                }
                inner.thinking = false;
                inner.hurry = None;
                this.sink.emit(Event::Error {
                    message: e.to_string(),
                });
                this.show(&inner);
            }
        });
    }

    /// Rates move `n` and plays the reply to it. Stops silently when it is
    /// superseded.
    async fn turn(
        &self,
        generation: u64,
        n: usize,
        rate: bool,
        reply: Option<Reply>,
    ) -> Result<(), SessionError> {
        let started = Instant::now();
        // Feedback comes before the AI answers.
        if rate && !self.rate(generation, n, started).await? {
            return Ok(());
        }
        let Some(reply) = reply else {
            return Ok(());
        };
        let Some(position) = self.position(generation, n).await? else {
            return Ok(());
        };
        let Some((mv, think)) = self.choose(generation, &position, reply.longest).await? else {
            return Ok(());
        };
        // Computing counts towards the wait: a slow computer never waits on
        // top. The user can end it.
        tokio::time::sleep_until(started + self.timing.ai_delay).await;
        if think > self.timing.ai_delay {
            tokio::select! {
                () = tokio::time::sleep_until(started + think) => {}
                _ = reply.hurried => {}
            }
        }
        self.play_reply(generation, &position, mv).await
    }

    /// Waits for the rating of move `n` and announces it. In instant mode a
    /// first guess is announced when the final result takes too long; the
    /// result then only corrects what is shown. False: superseded, or
    /// teaching mode took the move back.
    async fn rate(
        &self,
        generation: u64,
        n: usize,
        started: Instant,
    ) -> Result<bool, SessionError> {
        let deadline = started + self.timing.first_guess;
        let mut announced = false;
        loop {
            let news;
            let waits;
            {
                let mut inner = self.inner.lock().await;
                if inner.generation != generation {
                    return Ok(false);
                }
                let complete = inner.done(n - 1).is_some() && inner.done(n).is_some();
                let guesses = inner.feedback.mode == Mode::Instant && !announced;
                let late = Instant::now() >= deadline;
                if (complete || guesses && late)
                    && let Some(r) = inner.rated(n)
                {
                    let undone = complete && r.undone;
                    if !announced {
                        self.sink.emit(Event::MoveRated(Box::new(r)));
                        announced = true;
                    }
                    if undone {
                        inner.take_back();
                        self.go_on(&mut inner, false);
                        return Ok(false);
                    }
                    self.show(&inner);
                    if complete {
                        return Ok(true);
                    }
                }
                inner.expect(n - 1)?;
                inner.expect(n)?;
                waits = guesses && !late;
                news = self.news.notified();
            }
            if waits {
                tokio::select! {
                    () = news => {}
                    () = tokio::time::sleep_until(deadline) => {}
                }
            } else {
                news.await;
            }
        }
    }

    /// The AI's move and how long it thinks about it (`coach::pacing`):
    /// KataGo's best move, a policy sample when weakened, or a move from the
    /// human net. KataGo decides when to pass. `None`: superseded.
    async fn choose(
        &self,
        generation: u64,
        position: &Response,
        longest: Duration,
    ) -> Result<Option<(Move, Duration)>, SessionError> {
        let (strength, size, n, thinking, seed, human) = {
            let mut inner = self.inner.lock().await;
            if inner.generation != generation {
                return Ok(None);
            }
            let strength = inner.opts.strength;
            let kata_passes = position
                .best()
                .is_some_and(|m| m.mv.eq_ignore_ascii_case("pass"));
            // A query of its own: the human net should see the recent moves,
            // while the rating of the player's move must not change.
            let human = strength
                .human_profile()
                .filter(|_| !kata_passes)
                .and_then(|profile| {
                    let id = inner.next_query('h');
                    let q = Query::human(id.clone(), inner.game.as_ref()?, &profile);
                    inner.running.insert(id, None);
                    Some(q)
                });
            (
                strength,
                inner.opts.size,
                inner.move_count(),
                inner.feedback.thinking.clone(),
                inner.rng.next_u64(),
                human,
            )
        };
        let mut policy = None;
        if let Some(query) = human {
            let take = |_: &mut Inner, r: Response| policy = r.human_policy;
            if !self.ask(generation, query, take).await? {
                return Ok(None);
            }
            if policy.is_none() {
                return Err(SessionError::Engine(
                    "the human net is not loaded. Download it under Settings → Engine, \
                     or start a game against KataGo"
                        .into(),
                ));
            }
        }
        let mut rng = ai_styles::Rng::new(seed);
        let mv = match (&policy, strength, position.policy.as_deref()) {
            (Some(p), _, _) => ai_styles::pick_human_move(p, size, &mut rng),
            (None, AiStrength::Rank { rank }, Some(p)) => {
                ai_styles::pick_move(p, size, rank, &mut rng)
            }
            _ => match position.best().map(|m| from_gtp(&m.mv, size)) {
                Some(Ok(Some(point))) => Move::Play { point },
                _ => Move::Pass,
            },
        };
        let think = coach::think_time(
            &thinking,
            longest,
            coach::obviousness(strength, position, policy.as_deref()),
            n,
            size,
            &mut ai_styles::Rng::new(!seed),
        );
        Ok(Some((mv, think)))
    }

    /// Puts the reply on the board, or resigns.
    async fn play_reply(
        &self,
        generation: u64,
        position: &Response,
        mv: Move,
    ) -> Result<(), SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return Ok(());
        }
        let ai = inner.opts.human.opponent();
        let size = inner.opts.size;
        let winrate = match ai {
            Color::Black => position.root_info.winrate,
            Color::White => 1.0 - position.root_info.winrate,
        };
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        if gives_up(game.move_count(), size, winrate) {
            game.resign(ai)?;
        } else if game.apply(ai, mv).is_err() {
            // Should not happen (same rules as KataGo); pass instead of
            // getting stuck.
            log::warn!("KataGo suggested illegal move {mv:?}");
            game.pass()?;
        }
        self.go_on(&mut inner, false);
        Ok(())
    }
}
