//! Friends over the internet, peer to peer (ADR 0007, 0012).
//!
//! The host opens a [`Room`] and shares its code. Guests paste the code, the
//! apps connect directly (iroh: QUIC with hole punching, a public relay as
//! fallback) and exchange messages as JSON lines on one stream. A game is a
//! room for one guest, a shared review one for several.
//!
//! What the messages mean is up to the app; this crate only carries them.

mod room;

pub use room::{Guest, Room, RoomEvent, RoomSender};

use iroh::endpoint::{RecvStream, SendStream, presets};
use iroh::{Endpoint, EndpointAddr};
use iroh_tickets::Ticket;
use iroh_tickets::endpoint::EndpointTicket;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::fmt;
use std::str::FromStr;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

/// QUIC application protocol name. Bump the suffix on breaking changes.
const ALPN: &[u8] = b"kiai/2";
/// Protocol version inside `Hello`.
const PROTOCOL_VERSION: u32 = 2;
/// How long an invitation waits for a relay before handing out the code.
const ONLINE_TIMEOUT: Duration = Duration::from_secs(8);
/// Longest accepted introduction of a guest.
const MAX_LINE: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum NetError {
    #[error("this is not an invitation code of this Kiai version")]
    BadCode,
    #[error("this code is for a game: use New game… → Friend online")]
    GameCode,
    #[error("this code is for a review: use Review → Together…")]
    ReviewCode,
    #[error("could not reach your friend: {0}")]
    Connect(String),
    #[error("the connection was lost")]
    Closed,
    #[error("your friend declined the game")]
    Declined,
    #[error("your friend uses a different Kiai version (protocol {0}); please both update")]
    Version(u32),
    #[error("nobody else can join with this code")]
    Full,
    #[error("unexpected message from the other app")]
    Protocol,
    #[error("network error: {0}")]
    Io(String),
}

type Result<T> = std::result::Result<T, NetError>;

/// What friends meet for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Game,
    Review,
}

impl Purpose {
    /// Friends besides the host.
    pub fn max_guests(self) -> usize {
        match self {
            Purpose::Game => 1,
            Purpose::Review => 7,
        }
    }
}

/// What the host shares: what it is for, its address and a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Code {
    purpose: Purpose,
    addr: EndpointAddr,
    token: [u8; 16],
}

impl Ticket for Code {
    const KIND: &'static str = "kiai";

    fn encode_bytes(&self) -> Vec<u8> {
        let mut out = vec![self.purpose as u8];
        out.extend(self.token);
        out.extend(EndpointTicket::new(self.addr.clone()).encode_bytes());
        out
    }

    fn decode_bytes(bytes: &[u8]) -> std::result::Result<Self, iroh_tickets::ParseError> {
        let bad = || iroh_tickets::ParseError::verification_failed("too short");
        let purpose = match bytes.first() {
            Some(0) => Purpose::Game,
            Some(1) => Purpose::Review,
            _ => {
                return Err(iroh_tickets::ParseError::verification_failed(
                    "unknown purpose",
                ));
            }
        };
        let token: [u8; 16] = bytes
            .get(1..17)
            .ok_or_else(bad)?
            .try_into()
            .map_err(|_| bad())?;
        let ticket = EndpointTicket::decode_bytes(&bytes[17..])?;
        Ok(Code {
            purpose,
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
async fn listen(network: Network, purpose: Purpose) -> Result<(Endpoint, Code)> {
    let endpoint = bind(network, vec![ALPN.to_vec()]).await?;
    if network != Network::Local {
        // The code should carry a relay URL; go on without one after a while.
        let _ = tokio::time::timeout(ONLINE_TIMEOUT, endpoint.online()).await;
    }
    let code = Code {
        purpose,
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
            // Its text may be private; warnings end up in bug reports.
            log::warn!("bad message: {e}");
            log::debug!("the message: {start:?}");
            NetError::Protocol
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_round_trips_and_ignores_whitespace() {
        let addr = EndpointAddr::new(iroh::SecretKey::generate().public());
        let code = Code {
            purpose: Purpose::Game,
            addr,
            token: [7; 16],
        };
        let s = code.to_string();
        assert!(s.starts_with("kiai"));
        let spaced = format!("  {}\n{} ", &s[..10], s[10..].to_ascii_uppercase());
        assert_eq!(spaced.parse::<Code>().unwrap(), code);
        assert!(matches!("hello".parse::<Code>(), Err(NetError::BadCode)));
    }
}
