//! Play a friend over the internet, peer to peer (ADR 0007).
//!
//! The host creates an [`Invite`] and shares its code. The guest pastes the
//! code, the apps connect directly (iroh: QUIC with hole punching, a public
//! relay as fallback) and exchange [`Msg`]s as JSON lines on one stream.
//!
//! Handshake: guest → `Hello` (token, version), host → `Setup`, guest →
//! `Accept` or `Decline`. Then both sides send their moves. Both apps check
//! every move with `go_core`; this crate only carries messages.
//!
//! A [`Room`] connects several friends for a shared review (ADR 0011).

mod room;

pub use room::{Guest, MAX_GUESTS, Room, RoomEvent, RoomSender};

use go_core::{Color, Move, Point};
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr};
use iroh_tickets::Ticket;
use iroh_tickets::endpoint::EndpointTicket;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

/// QUIC application protocol name. Bump the suffix on breaking changes.
pub const ALPN: &[u8] = b"kiai/game/1";
/// Protocol version inside `Hello`.
pub const PROTOCOL_VERSION: u32 = 1;
/// How long an invitation waits for a relay before handing out the code.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(8);
/// Longest accepted message line (a `Count` on 19×19 is a few KB).
const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("this is not a Kiai invitation code")]
    BadCode,
    #[error("could not reach your friend: {0}")]
    Connect(String),
    #[error("the connection was lost")]
    Closed,
    #[error("your friend declined the game")]
    Declined,
    #[error("your friend uses a different Kiai version (protocol {0}); please both update")]
    Version(u32),
    #[error("this review is full")]
    Full,
    #[error("unexpected message from the other app")]
    Protocol,
    #[error("network error: {0}")]
    Io(String),
}

type Result<T> = std::result::Result<T, NetError>;

/// The game the host offers. The guest plays the other color.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameSetup {
    pub size: u8,
    pub komi: f32,
    pub handicap: u8,
    /// The host's color.
    pub host: Color,
    /// Both players may get live feedback from their own KataGo.
    pub feedback: bool,
}

/// One message on the wire.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Msg {
    Hello {
        token: String,
        version: u32,
    },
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
    /// The host's count after two passes: stones KataGo judged dead and
    /// the ownership (row-major, +1 = Black). Both empty when KataGo could
    /// not count; the plain area score stands then.
    Count {
        dead: Vec<Point>,
        ownership: Vec<f64>,
    },
}

/// What the host shares: its address and a one-time token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    addr: EndpointAddr,
    token: [u8; 16],
}

impl Ticket for Code {
    const KIND: &'static str = "kiai";

    fn encode_bytes(&self) -> Vec<u8> {
        let mut out = self.token.to_vec();
        out.extend(EndpointTicket::new(self.addr.clone()).encode_bytes());
        out
    }

    fn decode_bytes(bytes: &[u8]) -> std::result::Result<Self, iroh_tickets::ParseError> {
        let bad = || iroh_tickets::ParseError::verification_failed("too short");
        let token: [u8; 16] = bytes
            .get(..16)
            .ok_or_else(bad)?
            .try_into()
            .map_err(|_| bad())?;
        let ticket = EndpointTicket::decode_bytes(&bytes[16..])?;
        Ok(Code {
            addr: ticket.endpoint_addr().clone(),
            token,
        })
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.encode_string())
    }
}

impl FromStr for Code {
    type Err = NetError;
    fn from_str(s: &str) -> Result<Self> {
        let s: String = s
            .split_whitespace()
            .collect::<String>()
            .to_ascii_lowercase();
        Code::decode_string(&s).map_err(|_| NetError::BadCode)
    }
}

impl Code {
    fn token_hex(&self) -> String {
        self.token.iter().map(|b| format!("{b:02x}")).collect()
    }
}

/// How endpoints reach each other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Network {
    /// Direct connection, n0's public relays as fallback (the app).
    #[default]
    Internet,
    /// Only direct addresses, no relay or address lookup (tests).
    Local,
    /// Only the relay, no direct path: what a connection between two
    /// strict NATs falls back to (diagnostics).
    RelayOnly,
}

async fn bind(network: Network, alpns: Vec<Vec<u8>>) -> Result<Endpoint> {
    let builder = match network {
        Network::Internet => Endpoint::builder(presets::N0),
        Network::Local => Endpoint::builder(presets::Minimal).relay_mode(iroh::RelayMode::Disabled),
        Network::RelayOnly => Endpoint::builder(presets::N0).clear_ip_transports(),
    };
    builder
        .alpns(alpns)
        .bind()
        .await
        .map_err(|e| NetError::Io(e.to_string()))
}

/// An endpoint that waits for friends, and the code that leads to it.
async fn listen(network: Network, alpn: &[u8]) -> Result<(Endpoint, Code)> {
    let endpoint = bind(network, vec![alpn.to_vec()]).await?;
    if network != Network::Local {
        // The code should carry a relay URL; go on without one after a while.
        let _ = tokio::time::timeout(ONLINE_TIMEOUT, endpoint.online()).await;
    }
    let code = Code {
        addr: endpoint.addr(),
        token: random_token(),
    };
    Ok((endpoint, code))
}

fn random_token() -> [u8; 16] {
    // iroh's secret key generator is a CSPRNG; reuse it instead of adding `rand`.
    let key = iroh::SecretKey::generate();
    let mut t = [0; 16];
    t.copy_from_slice(&key.to_bytes()[..16]);
    t
}

/// The host's side: an endpoint waiting for the guest.
pub struct Invite {
    endpoint: Endpoint,
    code: Code,
}

impl Invite {
    pub async fn new(network: Network) -> Result<Self> {
        let (endpoint, code) = listen(network, ALPN).await?;
        Ok(Invite { endpoint, code })
    }

    /// The code to share with the friend.
    pub fn code(&self) -> String {
        self.code.to_string()
    }

    /// Waits for a guest with the right token, offers `setup` and returns the
    /// link once they accept. Connections with a wrong token are dropped.
    pub async fn wait(self, setup: GameSetup) -> Result<Link> {
        loop {
            let incoming = self.endpoint.accept().await.ok_or(NetError::Closed)?;
            let conn = match incoming.accept() {
                Ok(a) => match a.await {
                    Ok(c) => c,
                    Err(e) => {
                        log::info!("incoming connection failed: {e}");
                        continue;
                    }
                },
                Err(e) => {
                    log::info!("incoming connection refused: {e}");
                    continue;
                }
            };
            let Ok((send, recv)) = conn.accept_bi().await else {
                continue;
            };
            let mut wire = Wire::new(send, recv);
            match wire.read().await? {
                Msg::Hello { token, version } if token == self.code.token_hex() => {
                    if version != PROTOCOL_VERSION {
                        conn.close(1u32.into(), b"version");
                        return Err(NetError::Version(version));
                    }
                }
                _ => {
                    log::warn!("connection with a wrong token dropped");
                    conn.close(2u32.into(), b"token");
                    continue;
                }
            }
            wire.write(&Msg::Setup(setup.clone())).await?;
            return match wire.read().await? {
                Msg::Accept => Ok(Link::start(self.endpoint, conn, wire)),
                Msg::Decline => Err(NetError::Declined),
                _ => Err(NetError::Protocol),
            };
        }
    }

    /// Stops waiting.
    pub async fn close(self) {
        self.endpoint.close().await;
    }
}

/// The guest's side after connecting: the host's offer, not yet answered.
pub struct Offer {
    endpoint: Endpoint,
    conn: Connection,
    wire: Wire,
    pub setup: GameSetup,
}

/// Connects to the host behind `code` and reads its offer.
pub async fn join(code: &str, network: Network) -> Result<Offer> {
    let code: Code = code.parse()?;
    let endpoint = bind(network, Vec::new()).await?;
    let conn = endpoint
        .connect(code.addr.clone(), ALPN)
        .await
        .map_err(|e| NetError::Connect(e.to_string()))?;
    let (send, recv) = conn
        .open_bi()
        .await
        .map_err(|e| NetError::Connect(e.to_string()))?;
    let mut wire = Wire::new(send, recv);
    wire.write(&Msg::Hello {
        token: code.token_hex(),
        version: PROTOCOL_VERSION,
    })
    .await?;
    match wire.read().await {
        Ok(Msg::Setup(setup)) => Ok(Offer {
            endpoint,
            conn,
            wire,
            setup,
        }),
        Ok(_) => Err(NetError::Protocol),
        Err(NetError::Closed) => match conn.close_reason() {
            Some(r) if r.to_string().contains("version") => {
                Err(NetError::Version(PROTOCOL_VERSION))
            }
            _ => Err(NetError::Closed),
        },
        Err(e) => Err(e),
    }
}

impl Offer {
    pub async fn accept(mut self) -> Result<Link> {
        self.wire.write(&Msg::Accept).await?;
        Ok(Link::start(self.endpoint, self.conn, self.wire))
    }

    pub async fn decline(mut self) {
        let _ = self.wire.write(&Msg::Decline).await;
        let _ = self.wire.send.finish();
        // Give the message a moment to leave before the endpoint goes.
        let _ = tokio::time::timeout(Duration::from_secs(2), self.conn.closed()).await;
        self.endpoint.close().await;
    }
}

/// JSON lines on one QUIC stream.
struct Wire {
    send: SendStream,
    reader: Reader,
}

struct Reader {
    recv: BufReader<RecvStream>,
    line: String,
}

impl Wire {
    fn new(send: SendStream, recv: RecvStream) -> Self {
        Wire {
            send,
            reader: Reader {
                recv: BufReader::new(recv),
                line: String::new(),
            },
        }
    }

    async fn write<M: Serialize>(&mut self, msg: &M) -> Result<()> {
        write_msg(&mut self.send, msg).await
    }

    async fn read<M: DeserializeOwned>(&mut self) -> Result<M> {
        self.reader.read(MAX_LINE).await
    }
}

async fn write_msg<M: Serialize>(send: &mut SendStream, msg: &M) -> Result<()> {
    let mut bytes = serde_json::to_vec(msg).map_err(|e| NetError::Io(e.to_string()))?;
    bytes.push(b'\n');
    send.write_all(&bytes).await.map_err(|_| NetError::Closed)?;
    send.flush().await.map_err(|_| NetError::Closed)
}

impl Reader {
    /// The next message, at most `max` bytes long.
    async fn read<M: DeserializeOwned>(&mut self, max: usize) -> Result<M> {
        self.line.clear();
        let n = (&mut self.recv)
            .take(max as u64)
            .read_line(&mut self.line)
            .await
            .map_err(|_| NetError::Closed)?;
        if n == 0 || !self.line.ends_with('\n') {
            return Err(NetError::Closed);
        }
        serde_json::from_str(self.line.trim_end()).map_err(|e| {
            let start: String = self.line.chars().take(200).collect();
            log::warn!("bad message {start:?}: {e}");
            NetError::Protocol
        })
    }
}

/// An established game connection. Messages to the peer go through
/// [`Link::send`]; [`Link::recv`] returns `None` once the connection is gone.
/// Dropping the link closes the connection.
pub struct Link {
    tx: mpsc::UnboundedSender<Msg>,
    rx: mpsc::UnboundedReceiver<Msg>,
    endpoint: Endpoint,
    conn: Connection,
}

impl Link {
    fn start(endpoint: Endpoint, conn: Connection, wire: Wire) -> Self {
        let (tx, mut out) = mpsc::unbounded_channel::<Msg>();
        let (inc, rx) = mpsc::unbounded_channel::<Msg>();
        let Wire {
            mut send,
            mut reader,
        } = wire;
        tokio::spawn(async move {
            while let Some(msg) = out.recv().await {
                if write_msg(&mut send, &msg).await.is_err() {
                    break;
                }
            }
            let _ = send.finish();
        });
        tokio::spawn(async move {
            while let Ok(msg) = reader.read(MAX_LINE).await {
                if inc.send(msg).is_err() {
                    break;
                }
            }
        });
        Link {
            tx,
            rx,
            endpoint,
            conn,
        }
    }

    /// Sends `msg` (queued; errors show up as a closed link on `recv`).
    pub fn send(&self, msg: Msg) {
        let _ = self.tx.send(msg);
    }

    /// A handle for sending from elsewhere.
    pub fn sender(&self) -> Sender {
        Sender(self.tx.clone())
    }

    /// The next message, or `None` once the connection is closed.
    pub async fn recv(&mut self) -> Option<Msg> {
        self.rx.recv().await
    }

    /// Closes the connection and the endpoint.
    pub async fn close(self) {
        self.conn.close(0u32.into(), b"bye");
        let _ = tokio::time::timeout(Duration::from_secs(2), self.endpoint.close()).await;
    }
}

/// Sends messages on a [`Link`] from another task.
#[derive(Clone)]
pub struct Sender(mpsc::UnboundedSender<Msg>);

impl Sender {
    pub fn send(&self, msg: Msg) {
        let _ = self.0.send(msg);
    }
}

impl fmt::Debug for Sender {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Sender")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> GameSetup {
        GameSetup {
            size: 9,
            komi: 7.0,
            handicap: 0,
            host: Color::Black,
            feedback: true,
        }
    }

    #[test]
    fn code_round_trips_and_ignores_whitespace() {
        let addr = EndpointAddr::new(iroh::SecretKey::generate().public());
        let code = Code {
            addr,
            token: [7; 16],
        };
        let s = code.to_string();
        assert!(s.starts_with("kiai"));
        let spaced = format!("  {}\n{} ", &s[..10], s[10..].to_ascii_uppercase());
        assert_eq!(spaced.parse::<Code>().unwrap(), code);
        assert!(matches!("hello".parse::<Code>(), Err(NetError::BadCode)));
    }

    #[test]
    fn messages_are_json_lines() {
        let m = Msg::Move {
            number: 3,
            mv: Move::Play {
                point: Point { x: 2, y: 3 },
            },
        };
        let s = serde_json::to_string(&m).unwrap();
        assert!(!s.contains('\n'));
        assert_eq!(serde_json::from_str::<Msg>(&s).unwrap(), m);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn host_and_guest_play_moves() {
        let invite = Invite::new(Network::Local).await.unwrap();
        let code = invite.code();
        let host = tokio::spawn(invite.wait(setup()));
        let offer = join(&code, Network::Local).await.unwrap();
        assert_eq!(offer.setup, setup());
        let mut guest = offer.accept().await.unwrap();
        let mut host = host.await.unwrap().unwrap();

        let mv = Msg::Move {
            number: 1,
            mv: Move::Pass,
        };
        host.send(mv.clone());
        assert_eq!(guest.recv().await, Some(mv));
        guest.sender().send(Msg::Resign {
            color: Color::White,
        });
        assert_eq!(
            host.recv().await,
            Some(Msg::Resign {
                color: Color::White
            })
        );

        guest.close().await;
        assert_eq!(host.recv().await, None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn wrong_token_is_dropped_and_decline_is_reported() {
        let invite = Invite::new(Network::Local).await.unwrap();
        let mut forged: Code = invite.code().parse().unwrap();
        forged.token = [0; 16];
        let code = invite.code();
        let host = tokio::spawn(invite.wait(setup()));

        assert!(join(&forged.to_string(), Network::Local).await.is_err());
        let offer = join(&code, Network::Local).await.unwrap();
        offer.decline().await;
        assert!(matches!(host.await.unwrap(), Err(NetError::Declined)));
    }
}
