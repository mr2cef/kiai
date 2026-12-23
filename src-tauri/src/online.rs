//! Tauri side of online games (ADR 0007): create an invitation, join one,
//! answer an offer. The game itself runs in [`Session::start_online`].

use crate::session::{Event, GameSetup, Invite, Offer, Session};
use crate::{CmdResult, err};
use net::Network::Internet;
use std::sync::Mutex;
use tauri::State;

/// An invitation waiting for the friend, or an offer waiting for an answer.
#[derive(Default)]
pub enum Pending {
    #[default]
    None,
    Hosting(tauri::async_runtime::JoinHandle<()>),
    Offer(Box<Offer>),
}

#[derive(Default)]
pub struct OnlineSlot(Mutex<Pending>);

impl OnlineSlot {
    /// Drops whatever is pending (stops waiting, declines an offer).
    fn clear(&self) {
        match std::mem::take(&mut *self.0.lock().unwrap()) {
            Pending::Hosting(task) => task.abort(),
            Pending::Offer(offer) => {
                tauri::async_runtime::spawn(offer.decline());
            }
            Pending::None => {}
        }
    }
}

/// Creates an invitation and returns its code. When the friend accepts,
/// the game starts and arrives as a `State` event with `online` set.
#[tauri::command]
pub async fn online_invite(
    session: State<'_, Session>,
    slot: State<'_, OnlineSlot>,
    setup: GameSetup,
) -> CmdResult<String> {
    slot.clear();
    let invite = Invite::new(Internet).await.map_err(err)?;
    let code = invite.code().to_string();
    let session = session.inner().clone();
    let task = tauri::async_runtime::spawn(async move {
        let started = match invite.wait(setup.clone()).await {
            Ok(link) => session
                .start_online(link, &setup, true)
                .await
                .map(drop)
                .map_err(err),
            Err(e) => Err(err(e)),
        };
        if let Err(message) = started {
            session.sink().emit(Event::Error { message });
        }
    });
    *slot.0.lock().unwrap() = Pending::Hosting(task);
    Ok(code)
}

/// Stops waiting for a friend, or declines an offer.
#[tauri::command]
pub fn online_cancel(slot: State<'_, OnlineSlot>) {
    slot.clear();
}

/// Connects to the host behind `code` and returns the offered game.
#[tauri::command]
pub async fn online_join(slot: State<'_, OnlineSlot>, code: String) -> CmdResult<GameSetup> {
    slot.clear();
    let offer = Offer::get(&code, Internet).await.map_err(err)?;
    let setup = offer.setup.clone();
    *slot.0.lock().unwrap() = Pending::Offer(Box::new(offer));
    Ok(setup)
}

/// Accepts the offer from `online_join` and starts the game.
#[tauri::command]
pub async fn online_accept(
    session: State<'_, Session>,
    slot: State<'_, OnlineSlot>,
) -> CmdResult<()> {
    let offer = match std::mem::take(&mut *slot.0.lock().unwrap()) {
        Pending::Offer(o) => o,
        other => {
            *slot.0.lock().unwrap() = other;
            return Err("there is no invitation to accept".into());
        }
    };
    let setup = offer.setup.clone();
    let link = offer.accept();
    session
        .start_online(link, &setup, false)
        .await
        .map(drop)
        .map_err(err)
}
