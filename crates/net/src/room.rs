//! Several friends in one place, e.g. a shared review (ADR 0011).
//!
//! Everybody is connected to the host, who puts all messages in order. The
//! code can be used by several friends, and again after a lost connection.
//! What the messages mean is up to the app (`Up`: guest → host, `Down`:
//! host → guest); this module only carries them as JSON lines.

use crate::{
    Code, Endpoint, NetError, Network, PROTOCOL_VERSION, Reader, Result, Wire, bind, listen,
    write_msg,
};
use iroh::endpoint::{Connection, SendStream};
use iroh_tickets::Ticket;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};

const ALPN: &[u8] = b"kiai/review/1";
/// Friends besides the host.
pub const MAX_GUESTS: usize = 7;
/// A guest must introduce itself within this time.
const HELLO_TIMEOUT: Duration = Duration::from_secs(10);
/// Longest message to a guest: a whole record with its analyses.
const MAX_DOWN: usize = 32 * 1024 * 1024;
/// Longest message from a guest, e.g. a pasted variation.
const MAX_UP: usize = 1024 * 1024;
const MAX_NAME: usize = 30;

const CLOSE_BYE: u32 = 0;
const CLOSE_VERSION: u32 = 1;
const CLOSE_TOKEN: u32 = 2;
const CLOSE_FULL: u32 = 3;

/// Like a [`Code`], but not to be mixed up with one for a game.
struct RoomCode(Code);

impl Ticket for RoomCode {
    const KIND: &'static str = "kiaireview";

    fn encode_bytes(&self) -> Vec<u8> {
        self.0.encode_bytes()
    }

    fn decode_bytes(bytes: &[u8]) -> std::result::Result<Self, iroh_tickets::ParseError> {
        Code::decode_bytes(bytes).map(RoomCode)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Hello {
    token: String,
    version: u32,
    name: String,
}

/// What happens in a room, as the host sees it. Guests are numbered from 1
/// and numbers are not used twice.
#[derive(Debug, PartialEq)]
pub enum RoomEvent<Up> {
    Joined { guest: u32, name: String },
    Message { guest: u32, msg: Up },
    Left { guest: u32 },
}

struct Peer<Down> {
    tx: mpsc::UnboundedSender<Arc<Down>>,
    conn: Connection,
}

type Peers<Down> = Arc<Mutex<BTreeMap<u32, Peer<Down>>>>;

/// The host's side. Dropping it closes the room.
pub struct Room<Up, Down> {
    code: String,
    events: mpsc::UnboundedReceiver<RoomEvent<Up>>,
    peers: Peers<Down>,
    endpoint: Endpoint,
    _stop: oneshot::Sender<()>,
}

/// Sends to the guests of a [`Room`] from anywhere.
pub struct RoomSender<Down>(Peers<Down>);

impl<Down> Clone for RoomSender<Down> {
    fn clone(&self) -> Self {
        RoomSender(self.0.clone())
    }
}

impl<Down> fmt::Debug for RoomSender<Down> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RoomSender")
    }
}

impl<Down> RoomSender<Down> {
    pub fn send(&self, guest: u32, msg: Down) {
        if let Some(p) = self.0.lock().unwrap().get(&guest) {
            let _ = p.tx.send(Arc::new(msg));
        }
    }

    pub fn send_all(&self, msg: Down) {
        let msg = Arc::new(msg);
        for p in self.0.lock().unwrap().values() {
            let _ = p.tx.send(msg.clone());
        }
    }
}

impl<Up, Down> Room<Up, Down>
where
    Up: DeserializeOwned + Send + 'static,
    Down: Serialize + Send + Sync + 'static,
{
    pub async fn open(network: Network) -> Result<Self> {
        let (endpoint, code) = listen(network, ALPN).await?;
        let token = code.token_hex();
        let peers: Peers<Down> = Arc::default();
        let (tx, events) = mpsc::unbounded_channel();
        let (stop, mut stopped) = oneshot::channel::<()>();
        let (accepting, room) = (endpoint.clone(), peers.clone());
        tokio::spawn(async move {
            let mut next = 1;
            loop {
                let incoming = tokio::select! {
                    i = accepting.accept() => i,
                    _ = &mut stopped => None,
                };
                let Some(incoming) = incoming else { break };
                let guest = next;
                next += 1;
                // Each in its own task: a slow guest holds up nobody.
                let (token, room, tx) = (token.clone(), room.clone(), tx.clone());
                tokio::spawn(async move {
                    let conn = match incoming.accept() {
                        Ok(a) => a.await.map_err(|e| e.to_string()),
                        Err(e) => Err(e.to_string()),
                    };
                    match conn {
                        Ok(conn) => welcome(conn, guest, &token, room, tx).await,
                        Err(e) => log::info!("incoming connection failed: {e}"),
                    }
                });
            }
            for (_, p) in std::mem::take(&mut *room.lock().unwrap()) {
                p.conn.close(CLOSE_BYE.into(), b"bye");
            }
            accepting.close().await;
        });
        Ok(Room {
            code: RoomCode(code).encode_string(),
            events,
            peers,
            endpoint,
            _stop: stop,
        })
    }

    /// The code to share. It works for every friend.
    pub fn code(&self) -> &str {
        &self.code
    }

    pub fn sender(&self) -> RoomSender<Down> {
        RoomSender(self.peers.clone())
    }

    /// What happens next. Never ends while the room is open.
    pub async fn next(&mut self) -> Option<RoomEvent<Up>> {
        self.events.recv().await
    }

    /// Says goodbye to everybody.
    pub async fn close(self) {
        for (_, p) in std::mem::take(&mut *self.peers.lock().unwrap()) {
            p.conn.close(CLOSE_BYE.into(), b"bye");
        }
        let _ = tokio::time::timeout(Duration::from_secs(2), self.endpoint.close()).await;
    }
}

/// Checks a new guest, then passes on its messages until it leaves.
async fn welcome<Up, Down>(
    conn: Connection,
    guest: u32,
    token: &str,
    room: Peers<Down>,
    tx: mpsc::UnboundedSender<RoomEvent<Up>>,
) where
    Up: DeserializeOwned + Send + 'static,
    Down: Serialize + Send + Sync + 'static,
{
    let hello = tokio::time::timeout(HELLO_TIMEOUT, async {
        let (send, recv) = conn.accept_bi().await.map_err(|_| NetError::Closed)?;
        let mut wire = Wire::new(send, recv);
        let hello: Hello = wire.read().await?;
        Ok::<_, NetError>((hello, wire))
    })
    .await;
    let Ok(Ok((hello, wire))) = hello else {
        conn.close(CLOSE_TOKEN.into(), b"token");
        return;
    };
    if hello.token != token {
        log::warn!("connection with a wrong token dropped");
        conn.close(CLOSE_TOKEN.into(), b"token");
        return;
    }
    if hello.version != PROTOCOL_VERSION {
        conn.close(CLOSE_VERSION.into(), b"version");
        return;
    }
    let Wire { send, mut reader } = wire;
    let (out, outbox) = mpsc::unbounded_channel();
    {
        // `Joined` goes out under the lock, before anything to this guest.
        let mut peers = room.lock().unwrap();
        if peers.len() >= MAX_GUESTS {
            conn.close(CLOSE_FULL.into(), b"full");
            return;
        }
        let name: String = hello
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME)
            .collect();
        peers.insert(
            guest,
            Peer {
                tx: out,
                conn: conn.clone(),
            },
        );
        let _ = tx.send(RoomEvent::Joined {
            guest,
            name: name.trim().to_string(),
        });
    }
    tokio::spawn(write_all(send, outbox));
    while let Ok(msg) = reader.read(MAX_UP).await {
        if tx.send(RoomEvent::Message { guest, msg }).is_err() {
            break;
        }
    }
    room.lock().unwrap().remove(&guest);
    conn.close(CLOSE_BYE.into(), b"bye");
    let _ = tx.send(RoomEvent::Left { guest });
}

async fn write_all<M: Serialize>(
    mut send: SendStream,
    mut outbox: mpsc::UnboundedReceiver<Arc<M>>,
) {
    while let Some(msg) = outbox.recv().await {
        if write_msg(&mut send, &*msg).await.is_err() {
            break;
        }
    }
    let _ = send.finish();
}

/// A guest's side. Dropping it leaves the room.
pub struct Guest<Up, Down> {
    tx: mpsc::UnboundedSender<Arc<Up>>,
    reader: Reader,
    conn: Connection,
    endpoint: Endpoint,
    _down: std::marker::PhantomData<fn() -> Down>,
}

impl<Up, Down> Guest<Up, Down>
where
    Up: Serialize + Send + Sync + 'static,
    Down: DeserializeOwned,
{
    /// Joins the room behind `code`. The first message says whether it
    /// worked: an unwelcome guest gets [`NetError`] instead.
    pub async fn join(code: &str, name: &str, network: Network) -> Result<(Self, Down)> {
        let code: String = code
            .split_whitespace()
            .collect::<String>()
            .to_ascii_lowercase();
        let RoomCode(code) = RoomCode::decode_string(&code).map_err(|_| NetError::BadCode)?;
        let endpoint = bind(network, Vec::new()).await?;
        let connect = |e: String| NetError::Connect(e);
        let conn = endpoint
            .connect(code.addr.clone(), ALPN)
            .await
            .map_err(|e| connect(e.to_string()))?;
        let (send, recv) = conn.open_bi().await.map_err(|e| connect(e.to_string()))?;
        let mut wire = Wire::new(send, recv);
        wire.write(&Hello {
            token: code.token_hex(),
            version: PROTOCOL_VERSION,
            name: name.to_string(),
        })
        .await?;
        let Wire { send, mut reader } = wire;
        let first = match reader.read(MAX_DOWN).await {
            Err(NetError::Closed) => {
                return Err(match conn.close_reason() {
                    Some(iroh::endpoint::ConnectionError::ApplicationClosed(c)) => {
                        match u64::from(c.error_code) {
                            v if v == u64::from(CLOSE_VERSION) => {
                                NetError::Version(PROTOCOL_VERSION)
                            }
                            v if v == u64::from(CLOSE_TOKEN) => NetError::BadCode,
                            v if v == u64::from(CLOSE_FULL) => NetError::Full,
                            _ => NetError::Closed,
                        }
                    }
                    _ => NetError::Closed,
                });
            }
            r => r?,
        };
        let (tx, outbox) = mpsc::unbounded_channel();
        tokio::spawn(write_all(send, outbox));
        Ok((
            Guest {
                tx,
                reader,
                conn,
                endpoint,
                _down: std::marker::PhantomData,
            },
            first,
        ))
    }

    /// For sending from elsewhere.
    pub fn sender(&self) -> impl Fn(Up) + Send + Sync + use<Up, Down> {
        let tx = self.tx.clone();
        move |msg| {
            let _ = tx.send(Arc::new(msg));
        }
    }

    /// The next message, or `None` once the connection is gone. Not
    /// cancel-safe: do not drop the future halfway.
    pub async fn recv(&mut self) -> Option<Down> {
        self.reader.read(MAX_DOWN).await.ok()
    }

    pub async fn close(self) {
        self.conn.close(CLOSE_BYE.into(), b"bye");
        let _ = tokio::time::timeout(Duration::from_secs(2), self.endpoint.close()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestRoom = Room<String, String>;

    async fn join(room: &mut TestRoom, name: &str) -> (Guest<String, String>, u32) {
        let code = room.code().to_string();
        let name = name.to_string();
        let guest =
            tokio::spawn(async move { Guest::join(&code, &name, Network::Local).await.unwrap() });
        let Some(RoomEvent::Joined { guest: id, .. }) = room.next().await else {
            panic!("nobody joined");
        };
        room.sender().send(id, "welcome".into());
        let (guest, first) = guest.await.unwrap();
        assert_eq!(first, "welcome");
        (guest, id)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn everybody_talks_through_the_host() {
        let mut room = TestRoom::open(Network::Local).await.unwrap();
        let (mut a, ida) = join(&mut room, "A").await;
        let (mut b, idb) = join(&mut room, "B").await;
        assert_ne!(ida, idb);
        a.sender()("hi".into());
        assert_eq!(
            room.next().await,
            Some(RoomEvent::Message {
                guest: ida,
                msg: "hi".into()
            })
        );
        let long = "x".repeat(MAX_UP * 2);
        room.sender().send_all(long.clone());
        assert_eq!(a.recv().await.unwrap(), long);
        assert_eq!(b.recv().await.unwrap(), long);
        a.close().await;
        assert_eq!(room.next().await, Some(RoomEvent::Left { guest: ida }));
        // The same code works again.
        let (_c, _) = join(&mut room, "A").await;
        room.close().await;
        assert_eq!(b.recv().await, None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unwelcome_guests_learn_why() {
        let mut room = TestRoom::open(Network::Local).await.unwrap();
        let mut guests = Vec::new();
        for _ in 0..MAX_GUESTS {
            guests.push(join(&mut room, "G").await);
        }
        let code = room.code().to_string();
        let full = Guest::<String, String>::join(&code, "one more", Network::Local).await;
        assert!(matches!(full.err(), Some(NetError::Full)));

        let RoomCode(mut forged) = RoomCode::decode_string(&code).unwrap();
        forged.token = [0; 16];
        let forged = RoomCode(forged).encode_string();
        let bad = Guest::<String, String>::join(&forged, "x", Network::Local).await;
        assert!(matches!(bad.err(), Some(NetError::BadCode)));
        assert!(code.parse::<Code>().is_err(), "not a code for a game");
    }
}
