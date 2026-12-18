//! Connection check over the internet (WP 5.1).
//!
//!     cargo run -p net --example ping host           # prints a code, waits
//!     cargo run -p net --example ping join <code>    # on another machine
//!
//! `PING_RELAY_ONLY=1` disables direct paths on that side.
//!
//! The guest accepts the offer, both sides exchange one move, and each side
//! prints how long it took.

use go_core::{Color, Move};
use net::{GameSetup, Msg, Network};
use std::time::Instant;

#[tokio::main(flavor = "multi_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let t = Instant::now();
    let network = if std::env::var_os("PING_RELAY_ONLY").is_some() {
        Network::RelayOnly
    } else {
        Network::Internet
    };
    match args.first().map(String::as_str) {
        Some("host") => {
            let invite = net::Invite::new(network).await?;
            println!(
                "code ({:.1}s): {}",
                t.elapsed().as_secs_f32(),
                invite.code()
            );
            let setup = GameSetup {
                size: 9,
                komi: 7.0,
                handicap: 0,
                host: Color::Black,
                feedback: true,
            };
            let mut link = invite.wait(setup).await?;
            println!("guest accepted after {:.1}s", t.elapsed().as_secs_f32());
            let t = Instant::now();
            link.send(Msg::Move {
                number: 1,
                mv: Move::Pass,
            });
            let reply = link.recv().await;
            println!("round trip {:?}: {reply:?}", t.elapsed());
            link.close().await;
        }
        Some("join") => {
            let code = args.get(1).ok_or("usage: ping join <code>")?;
            let offer = net::join(code, network).await?;
            println!(
                "offer after {:.1}s: {:?}",
                t.elapsed().as_secs_f32(),
                offer.setup
            );
            let mut link = offer.accept().await?;
            let mv = link.recv().await;
            println!("got {mv:?}");
            link.send(Msg::Move {
                number: 2,
                mv: Move::Pass,
            });
            // Wait for the host to close.
            let _ = link.recv().await;
        }
        _ => return Err("usage: ping host | ping join <code>".into()),
    }
    Ok(())
}
