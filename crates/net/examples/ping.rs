//! Connection check over the internet (WP 5.1).
//!
//!     cargo run -p net --example ping host           # prints a code, waits
//!     cargo run -p net --example ping join <code>    # on another machine
//!
//! `PING_RELAY_ONLY=1` disables direct paths on that side.
//!
//! Both sides exchange a message and print how long it took.

use net::{Guest, Network, Purpose, Room, RoomEvent};
use std::time::Instant;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut t = Instant::now();
    let network = if std::env::var_os("PING_RELAY_ONLY").is_some() {
        Network::RelayOnly
    } else {
        Network::Internet
    };
    match args.first().map(String::as_str) {
        Some("host") => {
            let mut room = Room::<String, String>::open(Purpose::Game, network).await?;
            println!("code ({:.1}s): {}", t.elapsed().as_secs_f32(), room.code());
            while let Some(event) = room.next().await {
                println!("{:?}: {event:?}", t.elapsed());
                match event {
                    RoomEvent::Joined { guest, .. } => {
                        t = Instant::now();
                        room.sender().send(guest, "ping".into());
                    }
                    RoomEvent::Message { .. } => break,
                    RoomEvent::Left { .. } => {}
                }
            }
            room.close().await;
        }
        Some("join") => {
            let code = args.get(1).ok_or("usage: ping join <code>")?;
            let (mut guest, first) =
                Guest::<String, String>::join(Purpose::Game, code, "ping", network).await?;
            println!("{first} after {:.1}s", t.elapsed().as_secs_f32());
            guest.sender()("pong".into());
            // Wait for the host to close.
            let _ = guest.recv().await;
        }
        _ => return Err("usage: ping host | ping join <code>".into()),
    }
    Ok(())
}
