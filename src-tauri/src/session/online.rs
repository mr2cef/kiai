//! A game against a friend (ADR 0007, 0012). Both apps check every move
//! with `go_core`. KataGo runs at the host, who sends its analyses along:
//! each app rates its own player's moves from them.

use super::*;
use net::{Guest, NetError, Network, Purpose, Room, RoomEvent};
use tokio::sync::mpsc;

/// The game the host offers. The guest plays the other color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSetup {
    pub size: u8,
    pub komi: f32,
    pub handicap: u8,
    /// The host's color.
    pub host: Color,
    /// Both players get live feedback, from the host's KataGo.
    pub feedback: bool,
}

/// What the two apps tell each other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Msg {
    /// The host's first message; the guest answers it.
    Setup(GameSetup),
    Accept,
    Decline,
    /// `number` is the 1-based move number this move gets.
    Move {
        number: usize,
        #[serde(rename = "move")]
        mv: Move,
    },
    Resign {
        color: Color,
    },
    /// From the host: the position after `turn` moves.
    Analysis {
        turn: usize,
        visits: u32,
        analysis: engine::Compact,
    },
    /// The host's count after two passes: stones KataGo judged dead and
    /// the ownership (row-major, +1 = Black). Both empty when KataGo could
    /// not count; the plain area score stands then.
    Count {
        dead: Vec<Point>,
        ownership: Vec<f64>,
    },
}

type Send_ = Box<dyn Fn(Msg) + Send + Sync>;

/// A connection to the friend. Dropping it closes the connection.
pub struct Link {
    send: Send_,
    messages: mpsc::UnboundedReceiver<Msg>,
    stop: oneshot::Sender<()>,
}

/// The host's side: a room for one friend.
pub struct Invite(Room<Msg, Msg>);

impl Invite {
    pub async fn new(network: Network) -> Result<Self, NetError> {
        Ok(Invite(Room::open(Purpose::Game, network).await?))
    }

    /// The code to share with the friend.
    pub fn code(&self) -> &str {
        self.0.code()
    }

    /// Waits for the friend, offers `setup` and returns the link once they
    /// accept.
    pub async fn wait(self, setup: GameSetup) -> Result<Link, NetError> {
        let Invite(mut room) = self;
        let guest = loop {
            match room.next().await.ok_or(NetError::Closed)? {
                RoomEvent::Joined { guest, .. } => {
                    room.sender().send(guest, Msg::Setup(setup.clone()));
                }
                RoomEvent::Message { guest, msg } => match msg {
                    Msg::Accept => break guest,
                    Msg::Decline => return Err(NetError::Declined),
                    _ => return Err(NetError::Protocol),
                },
                RoomEvent::Left { .. } => {} // the code still works
            }
        };
        let sender = room.sender();
        let send: Send_ = Box::new(move |msg| sender.send(guest, msg));
        let (tx, messages) = mpsc::unbounded_channel();
        let (stop, mut stopped) = oneshot::channel();
        tokio::spawn(async move {
            loop {
                let event = tokio::select! {
                    e = room.next() => e,
                    _ = &mut stopped => None,
                };
                let Some(RoomEvent::Message { msg, .. }) = event else {
                    break;
                };
                if tx.send(msg).is_err() {
                    break;
                }
            }
            drop(tx);
            room.close().await;
        });
        Ok(Link {
            send,
            messages,
            stop,
        })
    }
}

/// The guest's side: the host's offer, not yet answered.
pub struct Offer {
    guest: Guest<Msg, Msg>,
    pub setup: GameSetup,
}

impl Offer {
    /// Connects to the host behind `code` and reads its offer.
    pub async fn get(code: &str, network: Network) -> Result<Self, NetError> {
        match Guest::join(Purpose::Game, code, "", network).await? {
            (guest, Msg::Setup(setup)) => Ok(Offer { guest, setup }),
            _ => Err(NetError::Protocol),
        }
    }

    pub fn accept(self) -> Link {
        let mut guest = self.guest;
        let send: Send_ = Box::new(guest.sender());
        send(Msg::Accept);
        let (tx, messages) = mpsc::unbounded_channel();
        let (stop, mut stopped) = oneshot::channel();
        tokio::spawn(async move {
            loop {
                let msg = tokio::select! {
                    m = guest.recv() => m,
                    _ = &mut stopped => None,
                };
                let Some(msg) = msg else { break };
                if tx.send(msg).is_err() {
                    break;
                }
            }
            drop(tx);
            guest.close().await;
        });
        Link {
            send,
            messages,
            stop,
        }
    }

    pub async fn decline(mut self) {
        self.guest.sender()(Msg::Decline);
        // The host hangs up once it has read this.
        let _ = tokio::time::timeout(Duration::from_secs(2), self.guest.recv()).await;
        self.guest.close().await;
    }
}

pub(super) struct Online {
    send: Send_,
    pub(super) host: bool,
    pub(super) feedback: bool,
    pub(super) connected: bool,
    /// Dropping it closes the link.
    _stop: oneshot::Sender<()>,
}

impl Session {
    /// Starts a game against a friend on `link`. `host` is the side that
    /// made the invitation; it plays `setup.host`.
    pub async fn start_online(
        &self,
        link: Link,
        setup: &GameSetup,
        host: bool,
    ) -> Result<GameState, SessionError> {
        let opts = NewGame {
            size: setup.size,
            komi: setup.komi,
            human: if host {
                setup.host
            } else {
                setup.host.opponent()
            },
            handicap: setup.handicap,
            ..NewGame::default()
        };
        let Link {
            send,
            mut messages,
            stop,
        } = link;
        let online = Online {
            send,
            host,
            feedback: setup.feedback,
            connected: true,
            _stop: stop,
        };
        let (state, id) = self.start(opts, Some(online)).await?;
        // The friend's messages, until the link closes. After another game
        // has started they are ignored.
        let this = self.clone();
        tokio::spawn(async move {
            let mut error = None;
            while let Some(msg) = messages.recv().await {
                if let Err(e) = this.remote(id, msg).await {
                    log::warn!("bad message from the friend: {e}");
                    error = Some(e.to_string());
                    break;
                }
            }
            this.remote_gone(id, error).await;
        });
        Ok(state)
    }

    /// Applies one message from the friend.
    async fn remote(&self, id: u64, msg: Msg) -> Result<(), SessionError> {
        let mut inner = self.inner.lock().await;
        if inner.game_id != id {
            return Ok(());
        }
        let friend = inner.opts.human.opponent();
        let guest = inner.is_guest();
        let game = inner.game.as_mut().ok_or(SessionError::NoGame)?;
        match msg {
            Msg::Move { number, mv } => {
                if game.to_move() != friend || number != game.move_count() + 1 {
                    return Err(SessionError::Engine(format!("move {number} out of turn")));
                }
                game.apply(friend, mv)?;
                self.go_on(&mut inner, false);
            }
            Msg::Resign { color } if color == friend => {
                if !game.is_over() {
                    game.resign(friend)?;
                }
                self.show(&inner);
            }
            Msg::Analysis {
                turn,
                visits,
                analysis,
            } if guest && turn <= game.move_count() => {
                let result = analysis.into_response();
                inner.analyses.insert(turn, Analysis { result, visits });
                self.analysed(&inner, turn);
                self.news.notify_waiters();
            }
            Msg::Count { dead, ownership } if guest => {
                if matches!(inner.count, Some(Count::Running)) {
                    inner.counted(dead, ownership);
                    self.show(&inner);
                }
            }
            other => {
                return Err(SessionError::Engine(format!(
                    "unexpected message {other:?}"
                )));
            }
        }
        Ok(())
    }

    /// The link closed (`error`: because of a bad message).
    async fn remote_gone(&self, id: u64, error: Option<String>) {
        let mut inner = self.inner.lock().await;
        if inner.game_id != id {
            return;
        }
        if let Some(online) = inner.online.as_mut() {
            online.connected = false;
        }
        let over = inner.game.as_ref().is_none_or(Game::is_over);
        // The host's count will not come.
        let counting = inner.is_guest() && matches!(inner.count, Some(Count::Running));
        if counting {
            inner.count = None;
        }
        if !over || counting || error.is_some() {
            self.sink.emit(Event::Error {
                message: match error {
                    Some(e) => format!("The game with your friend was stopped: {e}"),
                    None => "The connection to your friend is lost.".into(),
                },
            });
        }
        self.show(&inner);
    }
}

impl Inner {
    /// Sends `msg` to the friend if this is an online game.
    pub(super) fn tell(&self, msg: Msg) {
        if let Some(o) = &self.online {
            (o.send)(msg);
        }
    }

    /// Somebody else's KataGo analyses this game.
    pub(super) fn is_guest(&self) -> bool {
        self.online.as_ref().is_some_and(|o| !o.host)
    }

    /// KataGo's analyses go to the friend, too.
    pub(super) fn shares(&self) -> bool {
        self.online.as_ref().is_some_and(|o| o.host && o.feedback)
    }

    /// This app's KataGo looks at every position.
    pub(super) fn analyses_here(&self) -> bool {
        self.online.is_none() || self.shares()
    }

    /// Friends can agree to play without live feedback.
    pub(super) fn has_feedback(&self) -> bool {
        self.online.as_ref().is_none_or(|o| o.feedback)
    }
}
