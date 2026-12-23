//! A game against a friend over a [`net::Link`] (ADR 0007).

use super::*;

pub(super) struct Online {
    /// Tells messages of an earlier online game apart.
    pub(super) id: u64,
    pub(super) tx: net::Sender,
    pub(super) host: bool,
    pub(super) feedback: bool,
    pub(super) connected: bool,
    /// Feedback mode `delayed`: the rating waits for the friend's reply.
    pub(super) delayed: Option<RatedMove>,
    /// Dropping it closes the link.
    pub(super) _stop: oneshot::Sender<()>,
}

impl Session {
    /// Starts a game against a friend on `link`. `host` is the side that
    /// made the invitation; it plays `setup.host`.
    pub async fn start_online(
        &self,
        link: net::Link,
        setup: &net::GameSetup,
        host: bool,
        visits: u32,
    ) -> Result<GameState, SessionError> {
        let opts = NewGame {
            size: setup.size,
            komi: setup.komi,
            human: if host {
                setup.host
            } else {
                setup.host.opponent()
            },
            visits,
            strength: AiStrength::Full,
            handicap: setup.handicap,
            thinking_secs: 0,
        };
        let game = Game::with_handicap(opts.size, opts.komi, usize::from(opts.handicap))?;
        let (stop_tx, stop_rx) = oneshot::channel();
        let (state, generation, id, my_turn) = {
            let mut inner = self.inner.lock().await;
            self.cancel_running(&mut inner).await;
            inner.generation += 1;
            inner.online_seq += 1;
            let id = inner.online_seq;
            inner.game = Some(game);
            inner.game_id += 1;
            inner.opts = opts.clone();
            inner.ratings.clear();
            inner.count = None;
            inner.thinking = false;
            inner.online = Some(Online {
                id,
                tx: link.sender(),
                host,
                feedback: setup.feedback,
                connected: true,
                delayed: None,
                _stop: stop_tx,
            });
            let my_turn = game_to_move(&inner) == opts.human;
            (
                snapshot(&inner).expect("game set"),
                inner.generation,
                id,
                my_turn,
            )
        };
        self.spawn_reader(id, link, stop_rx);
        self.sink.emit(Event::State(Box::new(state.clone())));
        if my_turn && setup.feedback {
            self.spawn_ponder(generation);
        }
        Ok(state)
    }

    /// Feeds the friend's messages into the game until the link closes or
    /// the game is replaced.
    fn spawn_reader(&self, id: u64, mut link: net::Link, mut stop: oneshot::Receiver<()>) {
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    _ = &mut stop => break,
                    msg = link.recv() => match msg {
                        Some(msg) => {
                            if let Err(e) = this.remote(id, msg).await {
                                log::warn!("bad message from the friend: {e}");
                                this.remote_gone(id, Some(e.to_string())).await;
                                break;
                            }
                        }
                        None => {
                            this.remote_gone(id, None).await;
                            break;
                        }
                    }
                }
            }
            link.close().await;
        });
    }

    /// Applies one message from the friend.
    async fn remote(&self, id: u64, msg: net::Msg) -> Result<(), SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.online.as_ref().is_none_or(|o| o.id != id) {
            return Ok(());
        }
        let human = inner.opts.human;
        let generation = inner.generation;
        let host = inner.online.as_ref().is_some_and(|o| o.host);
        let feedback = inner.online.as_ref().is_some_and(|o| o.feedback);
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        let mut after_move = None;
        match msg {
            net::Msg::Move { number, mv } => {
                if game.is_over() || game.to_move() == human || number != game.move_count() + 1 {
                    return Err(SessionError::Engine(format!("move {number} out of turn")));
                }
                match mv {
                    Move::Play { point } => {
                        game.play(point)?;
                    }
                    Move::Pass => game.pass()?,
                }
                let over = game.is_over();
                if over {
                    inner.count = Some(Count::Running);
                }
                after_move = Some(over);
            }
            net::Msg::Resign { color } if color != human => {
                if !game.is_over() {
                    game.resign(color)?;
                }
            }
            net::Msg::Count { dead, ownership } if !host => {
                if matches!(inner.count, Some(Count::Running)) {
                    let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
                    if ownership.is_empty() {
                        inner.count = None;
                    } else {
                        game.rescore(&dead);
                        inner.count = Some(Count::Done { ownership, dead });
                    }
                }
            }
            other => {
                return Err(SessionError::Engine(format!(
                    "unexpected message {other:?}"
                )));
            }
        }
        let delayed = match after_move {
            Some(_) => inner.online.as_mut().and_then(|o| o.delayed.take()),
            None => None,
        };
        let state = snapshot(&inner).expect("game");
        drop(inner);
        if let Some(r) = delayed {
            self.sink.emit(Event::MoveRated(Box::new(r)));
        }
        self.sink.emit(Event::State(Box::new(state)));
        match after_move {
            Some(true) if host => self.spawn_count(generation),
            Some(false) if feedback => self.spawn_ponder(generation),
            _ => {}
        }
        Ok(())
    }

    /// The link closed (`error`: because of a bad message).
    async fn remote_gone(&self, id: u64, error: Option<String>) {
        let mut inner = self.inner.lock().await;
        let Some(online) = inner.online.as_mut().filter(|o| o.id == id) else {
            return;
        };
        online.connected = false;
        let over = inner.game.as_ref().is_none_or(Game::is_over);
        let counting = matches!(inner.count, Some(Count::Running));
        if counting {
            inner.count = None; // the host's count will not come
        }
        let state = snapshot(&inner);
        drop(inner);
        if !over || counting || error.is_some() {
            self.sink.emit(Event::Error {
                message: match error {
                    Some(e) => format!("The game with your friend was stopped: {e}"),
                    None => "The connection to your friend is lost.".into(),
                },
            });
        }
        if let Some(s) = state {
            self.sink.emit(Event::State(Box::new(s)));
        }
    }

    /// Sends `msg` to the friend if this is an online game.
    pub(super) fn send_online(inner: &Inner, msg: net::Msg) {
        if let Some(o) = &inner.online {
            o.tx.send(msg);
        }
    }
}
