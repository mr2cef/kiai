//! Tauri side of online games (ADR 0007): create an invitation, join one,
//! answer an offer. The game itself runs in [`Session::start_online`].

use crate::session::{Event, GameState, Session};
use go_core::Color;
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::State;

/// What the host offers, as chosen in the invite form.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteOptions {
    pub size: u8,
    pub komi: f32,
    pub handicap: u8,
    /// The host's color.
    pub color: Color,
    pub feedback: bool,
    pub visits: u32,
}

/// An offer as the guest sees it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfferInfo {
    pub size: u8,
    pub komi: f32,
    pub handicap: u8,
    /// The guest's color.
    pub you: Color,
    pub feedback: bool,
}

/// An invitation waiting for the friend, or an offer waiting for an answer.
#[derive(Default)]
pub enum Pending {
    #[default]
    None,
    Hosting(tauri::async_runtime::JoinHandle<()>),
    Offer(Box<net::Offer>),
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

type CmdResult<T> = Result<T, String>;

/// Creates an invitation and returns its code. When the friend accepts,
/// the game starts and arrives as a `State` event with `online` set.
#[tauri::command]
pub async fn online_invite(
    session: State<'_, Session>,
    slot: State<'_, OnlineSlot>,
    options: InviteOptions,
) -> CmdResult<String> {
    slot.clear();
    let setup = net::GameSetup {
        size: options.size,
        komi: options.komi,
        handicap: options.handicap,
        host: options.color,
        feedback: options.feedback,
    };
    let invite = net::Invite::new(net::Network::Internet)
        .await
        .map_err(|e| e.to_string())?;
    let code = invite.code();
    let session = session.inner().clone();
    let task = tauri::async_runtime::spawn(async move {
        let started = match invite.wait(setup.clone()).await {
            Ok(link) => session
                .start_online(link, &setup, true, options.visits)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string()),
            Err(e) => Err(e.to_string()),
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
pub async fn online_join(slot: State<'_, OnlineSlot>, code: String) -> CmdResult<OfferInfo> {
    slot.clear();
    let offer = net::join(&code, net::Network::Internet)
        .await
        .map_err(|e| e.to_string())?;
    let s = &offer.setup;
    let info = OfferInfo {
        size: s.size,
        komi: s.komi,
        handicap: s.handicap,
        you: s.host.opponent(),
        feedback: s.feedback,
    };
    *slot.0.lock().unwrap() = Pending::Offer(Box::new(offer));
    Ok(info)
}

/// Accepts the offer from `online_join` and starts the game.
#[tauri::command]
pub async fn online_accept(
    session: State<'_, Session>,
    slot: State<'_, OnlineSlot>,
    visits: u32,
) -> CmdResult<GameState> {
    let offer = match std::mem::take(&mut *slot.0.lock().unwrap()) {
        Pending::Offer(o) => o,
        other => {
            *slot.0.lock().unwrap() = other;
            return Err("there is no invitation to accept".into());
        }
    };
    let setup = offer.setup.clone();
    let link = offer.accept().await.map_err(|e| e.to_string())?;
    session
        .start_online(link, &setup, false, visits)
        .await
        .map_err(|e| e.to_string())
}
