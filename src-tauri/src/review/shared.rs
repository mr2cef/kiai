//! A review shared with friends (ADR 0011). Everybody sees the same
//! position, and everybody may move on and change things.
//!
//! The host's app puts all actions in order, applies them and tells the
//! guests what came out: guests never change their copy on their own. Edits
//! are deterministic, so all copies stay the same. KataGo runs at the host.
//!
//! Whoever wants to try something alone gets a private copy
//! ([`Shared::alone`]), while the shared review goes on.

use super::record::{Review, Reviews};
use super::{Change, ME, ReviewError, ReviewState, Reviewer, Source, change};
use crate::session::Event;
use coach::FeedbackConfig;
use engine::{MoveInfo, Response, RootInfo};
use go_core::Move;
use go_core::edit::{Author, Edit, EditError};
use go_core::sgf::SgfTree;
use net::{Network, RoomEvent, RoomSender};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

/// What somebody does. Guests send it to the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Action {
    Goto {
        node: usize,
    },
    /// A move after `node`, the position the player saw.
    Play {
        node: usize,
        #[serde(rename = "move")]
        mv: Move,
    },
    Change {
        change: Change,
    },
    Undo,
    Redo,
    /// Is writing the comment of a node; nobody else can meanwhile.
    Writing {
        node: Option<usize>,
    },
    /// Is trying something alone.
    Away {
        on: bool,
    },
}

/// What the host tells its guests.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum Update {
    /// The whole review: for a new guest, or when the host opens another
    /// record.
    Welcome(Box<Welcome>),
    /// `cursor` is missing while more edits follow.
    Edit {
        edit: Edit,
        cursor: Option<usize>,
    },
    Cursor {
        node: usize,
    },
    Analysis {
        node: usize,
        analysis: Compact,
    },
    People {
        people: Vec<Person>,
    },
    ShowAnalysis {
        on: bool,
    },
    Did {
        did: Did,
    },
    /// An action of this guest did not work.
    Refused {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Welcome {
    you: Author,
    people: Vec<Person>,
    tree: SgfTree,
    cursor: usize,
    analyses: Vec<(usize, Compact)>,
    show_analysis: bool,
    /// Everybody sees the same grades: those of the host's thresholds.
    grading: Grading,
}

/// The part of the feedback settings that decides about grades.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Grading {
    thresholds: coach::config::Thresholds,
    board_scale: std::collections::BTreeMap<String, f64>,
    soften_when_decided: bool,
    decided_margin: f64,
    urgent_gap: f64,
}

impl Grading {
    fn of(c: &FeedbackConfig) -> Self {
        Grading {
            thresholds: c.thresholds.clone(),
            board_scale: c.board_scale.clone(),
            soften_when_decided: c.soften_when_decided,
            decided_margin: c.decided_margin,
            urgent_gap: c.urgent_gap,
        }
    }

    fn into_config(self) -> FeedbackConfig {
        FeedbackConfig {
            thresholds: self.thresholds,
            board_scale: self.board_scale,
            soften_when_decided: self.soften_when_decided,
            decided_margin: self.decided_margin,
            urgent_gap: self.urgent_gap,
            ..FeedbackConfig::default()
        }
    }
}

/// Who did what last, for the line under the names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Did {
    pub id: Author,
    /// They may have left since.
    pub name: String,
    pub what: What,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum What {
    Joined,
    Left,
    Moved,
    Played,
    Stone,
    Drew,
    Wrote,
    Judged,
    Added,
    Deleted,
    Changed,
    Undid,
    Redid,
}

impl Action {
    /// `None` for what the names show already.
    fn what(&self) -> Option<What> {
        Some(match self {
            Action::Goto { .. } => What::Moved,
            Action::Play { .. } => What::Played,
            Action::Undo => What::Undid,
            Action::Redo => What::Redid,
            Action::Writing { .. } | Action::Away { .. } => return None,
            Action::Change { change } => match change {
                Change::Mark { .. }
                | Change::Sequence { .. }
                | Change::Label { .. }
                | Change::Link { .. }
                | Change::ClearMarkup { .. } => What::Drew,
                Change::Comment { .. } | Change::Name { .. } => What::Wrote,
                Change::MoveNote { .. } | Change::PositionNote { .. } | Change::Hotspot { .. } => {
                    What::Judged
                }
                Change::Stone { .. } => What::Stone,
                Change::Paste { .. } => What::Added,
                Change::Delete { .. } | Change::DeleteOthers { .. } => What::Deleted,
                Change::ToMove { .. }
                | Change::Info { .. }
                | Change::MakeMain { .. }
                | Change::Reorder { .. } => What::Changed,
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    /// 0 is the host.
    pub id: Author,
    pub name: String,
    /// Trying something alone.
    pub away: bool,
    pub writing: Option<usize>,
    pub can_undo: bool,
    pub can_redo: bool,
}

impl Person {
    fn new(id: Author, name: &str) -> Self {
        let name = name.trim();
        Person {
            id,
            name: match (name, id) {
                ("", 0) => "Host".into(),
                ("", n) => format!("Friend {n}"),
                (name, _) => name.into(),
            },
            away: false,
            writing: None,
            can_undo: false,
            can_redo: false,
        }
    }
}

/// How much of a move's line is sent on.
const LINE: usize = 10;

/// An analysis without what a review does not show, for sending.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Compact {
    root: RootInfo,
    moves: Vec<MoveInfo>,
    /// Percent, +100 = Black.
    ownership: Option<Vec<i8>>,
}

impl Compact {
    pub(super) fn of(r: &Response) -> Self {
        let round = |v: f64, by: f64| (v * by).round() / by;
        let mut moves = r.move_infos.clone();
        moves.sort_by_key(|m| m.order);
        for m in &mut moves {
            // Only the best line is shown.
            m.pv.truncate(if m.order == 0 { LINE } else { 0 });
            m.winrate = round(m.winrate, 1e4);
            m.score_lead = round(m.score_lead, 1e3);
            m.prior = round(m.prior, 1e4);
        }
        Compact {
            root: r.root_info.clone(),
            moves,
            ownership: r
                .ownership
                .as_ref()
                .map(|o| o.iter().map(|v| (v * 100.0).round() as i8).collect()),
        }
    }

    fn into_response(self) -> Response {
        Response {
            id: String::new(),
            turn_number: 0,
            is_during_search: false,
            move_infos: self.moves,
            root_info: self.root,
            policy: None,
            human_policy: None,
            ownership: self
                .ownership
                .map(|o| o.into_iter().map(|v| f64::from(v) / 100.0).collect()),
        }
    }
}

enum Role {
    Host {
        guests: RoomSender<Update>,
        code: String,
    },
    Guest {
        send: Box<dyn Fn(Action) + Send + Sync>,
    },
}

/// A running shared review.
pub(super) struct Shared {
    /// Tells a later shared review from this one.
    id: u64,
    /// Which review is shared.
    pub(super) source: Source,
    me: Author,
    role: Role,
    people: Vec<Person>,
    pub(super) connected: bool,
    show_analysis: bool,
    did: Option<Did>,
    /// The host's grading, at a guest.
    config: Option<FeedbackConfig>,
    pub(super) alone: Option<Alone>,
    /// Dropping it ends the connection.
    _stop: oneshot::Sender<()>,
}

/// A private copy to try something.
pub(super) struct Alone {
    pub(super) review: Review,
    /// Nodes with a smaller id are also in the shared review.
    fork: usize,
}

/// How the screen shows a shared review.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SharedView {
    pub host: bool,
    pub me: Author,
    pub people: Vec<Person>,
    pub connected: bool,
    /// Trying something alone right now.
    pub alone: bool,
    pub show_analysis: bool,
    pub did: Option<Did>,
    /// The invitation code, at the host.
    pub code: Option<String>,
}

impl Shared {
    pub(super) fn view(&self) -> SharedView {
        SharedView {
            host: matches!(self.role, Role::Host { .. }),
            me: self.me,
            people: self.people.clone(),
            connected: self.connected,
            alone: self.alone.is_some(),
            show_analysis: self.show_analysis,
            did: self.did.clone(),
            code: match &self.role {
                Role::Host { code, .. } => Some(code.clone()),
                Role::Guest { .. } => None,
            },
        }
    }

    /// Without KataGo's opinion, to think for yourselves first.
    pub(super) fn hides_analysis(&self) -> bool {
        self.connected && !self.show_analysis
    }

    pub(super) fn config(&self) -> Option<&FeedbackConfig> {
        self.config.as_ref()
    }

    pub(super) fn tell(&self, update: Update) {
        if let Role::Host { guests, .. } = &self.role {
            guests.send_all(update);
        }
    }

    /// Remembers what somebody did, and tells the guests.
    fn note(&mut self, id: Author, what: What) {
        let Some(name) = self.person(id).map(|p| p.name.clone()) else {
            return;
        };
        let did = Did { id, name, what };
        self.did = Some(did.clone());
        self.tell(Update::Did { did });
    }

    fn person(&mut self, id: Author) -> Option<&mut Person> {
        self.people.iter_mut().find(|p| p.id == id)
    }

    /// Whoever else is writing this comment.
    fn writer(&self, node: usize, author: Author) -> Option<&Person> {
        self.people
            .iter()
            .find(|p| p.id != author && p.writing == Some(node))
    }

    /// Everything a guest needs to see the same.
    fn welcome(&self, r: &Review, you: Author, config: &FeedbackConfig) -> Update {
        Update::Welcome(Box::new(Welcome {
            you,
            people: self.people.clone(),
            tree: r.tree.clone(),
            cursor: r.cursor,
            analyses: r
                .data
                .iter()
                .enumerate()
                .filter_map(|(n, d)| Some((n, Compact::of(d.analysis.as_ref()?))))
                .collect(),
            show_analysis: self.show_analysis,
            grading: Grading::of(config),
        }))
    }
}

impl Reviews {
    /// The shared review is on the screen, not a private copy or another
    /// record: whatever happens now concerns everybody.
    fn is_shared(&self) -> bool {
        self.shared
            .as_ref()
            .is_some_and(|s| s.connected && s.alone.is_none() && s.source == self.active)
    }

    /// Tells the guests who may undo.
    fn update_people(&mut self) {
        let Some(s) = self.shared.as_ref() else {
            return;
        };
        if !matches!(s.role, Role::Host { .. }) {
            return;
        }
        let source = s.source;
        let mut people = s.people.clone();
        if let Some(r) = self.slot(source) {
            for p in &mut people {
                p.can_undo = r.history.can_undo(p.id);
                p.can_redo = r.history.can_redo(p.id);
            }
        }
        if let Some(s) = self.shared.as_mut()
            && s.people != people
        {
            s.people = people.clone();
            s.tell(Update::People { people });
        }
    }

    /// The host shows another record in the shared place: guests follow.
    pub(super) fn replaced(&mut self, source: Source, config: &FeedbackConfig) {
        if self.shared.as_ref().is_none_or(|s| s.source != source) {
            return;
        }
        if let Some(s) = self.shared.as_mut() {
            s.alone = None;
            for p in &mut s.people {
                p.writing = None;
                p.can_undo = false;
                p.can_redo = false;
            }
        }
        let review = match source {
            Source::Game => self.game.as_ref(),
            Source::File => self.file.as_ref(),
            Source::Shared => self.joined.as_ref(),
        };
        if let (Some(s), Some(r)) = (&self.shared, review)
            && let Role::Host { guests, .. } = &s.role
        {
            for p in s.people.iter().filter(|p| p.id != ME) {
                guests.send(p.id, s.welcome(r, p.id, config));
            }
        }
    }
}

/// What to analyse after an action: generation, node, and whether the main
/// line changed.
type Work = Option<(u64, usize, bool)>;

impl Reviewer {
    /// Something the user of this computer does to the shown review.
    pub(super) async fn act(&self, action: Action) -> Result<ReviewState, ReviewError> {
        let work = {
            let mut inner = self.inner.lock().await;
            let shared = inner.is_shared();
            if shared
                && let Some(s) = &inner.shared
                && let Role::Guest { send } = &s.role
            {
                // The host answers with what came out of it.
                send(action);
                None
            } else {
                let source = inner.active;
                inner.perform(source, ME, action, shared)?
            }
        };
        self.analyse(work);
        self.emit().await;
        self.state().await
    }

    fn analyse(&self, work: Work) {
        if let Some((generation, node, main)) = work {
            self.spawn_analysis(generation, node, main);
        }
    }

    /// Invites friends to the shown review and returns the code for them.
    pub async fn share(&self, name: &str, network: Network) -> Result<String, ReviewError> {
        if self.inner.lock().await.active().is_none() {
            return Err(ReviewError::NoReview);
        }
        let mut room = net::Room::<Action, Update>::open(network)
            .await
            .map_err(|e| ReviewError::Other(e.to_string()))?;
        let code = room.code().to_string();
        let (stop, mut stopped) = oneshot::channel::<()>();
        let id = {
            let mut inner = self.inner.lock().await;
            // The user may be back from a private copy or have left.
            inner.end_shared();
            inner.shared_seq += 1;
            let source = inner.active;
            inner.shared = Some(Shared {
                id: inner.shared_seq,
                source,
                me: ME,
                role: Role::Host {
                    guests: room.sender(),
                    code: code.clone(),
                },
                people: vec![Person::new(ME, name)],
                connected: true,
                show_analysis: true,
                did: None,
                config: None,
                alone: None,
                _stop: stop,
            });
            inner.update_people();
            inner.shared_seq
        };
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                let event = tokio::select! {
                    e = room.next() => e,
                    _ = &mut stopped => None,
                };
                let Some(event) = event else { break };
                if !this.on_room(id, event).await {
                    break;
                }
            }
            room.close().await;
        });
        self.emit().await;
        Ok(code)
    }

    /// The host's side: what a guest did. False once the review has ended.
    async fn on_room(&self, id: u64, event: RoomEvent<Action>) -> bool {
        let config = self.session.feedback().await;
        let work = {
            let mut inner = self.inner.lock().await;
            let Some(s) = inner.shared.as_mut().filter(|s| s.id == id) else {
                return false;
            };
            let source = s.source;
            let mut work = None;
            match event {
                RoomEvent::Joined { guest, name } => {
                    s.people.push(Person::new(guest, &name));
                    let people = s.people.clone();
                    let review = inner.slot(source).take();
                    if let (Some(s), Some(r)) = (&inner.shared, &review)
                        && let Role::Host { guests, .. } = &s.role
                    {
                        guests.send(guest, s.welcome(r, guest, &config));
                        s.tell(Update::People { people });
                    }
                    *inner.slot(source) = review;
                    if let Some(s) = inner.shared.as_mut() {
                        s.note(guest, What::Joined);
                    }
                }
                RoomEvent::Left { guest } => {
                    s.note(guest, What::Left);
                    s.people.retain(|p| p.id != guest);
                    s.tell(Update::People {
                        people: s.people.clone(),
                    });
                }
                RoomEvent::Message { guest, msg } => {
                    match inner.perform(source, guest, msg, true) {
                        Ok(w) => work = w,
                        Err(e) => {
                            if let Some(Shared {
                                role: Role::Host { guests, .. },
                                ..
                            }) = &inner.shared
                            {
                                guests.send(
                                    guest,
                                    Update::Refused {
                                        message: e.to_string(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
            work
        };
        self.analyse(work);
        self.emit().await;
        true
    }

    /// Joins a friend's review.
    pub async fn join(
        &self,
        code: &str,
        name: &str,
        network: Network,
    ) -> Result<ReviewState, ReviewError> {
        let (mut guest, first) = net::Guest::<Action, Update>::join(code, name, network)
            .await
            .map_err(|e| ReviewError::Other(e.to_string()))?;
        let Update::Welcome(welcome) = first else {
            return Err(ReviewError::Other(net::NetError::Protocol.to_string()));
        };
        let (stop, mut stopped) = oneshot::channel::<()>();
        let id = {
            let mut inner = self.inner.lock().await;
            inner.end_shared();
            inner.shared_seq += 1;
            let id = inner.shared_seq;
            inner.shared = Some(Shared {
                id,
                source: Source::Shared,
                me: welcome.you,
                role: Role::Guest {
                    send: Box::new(guest.sender()),
                },
                people: Vec::new(),
                connected: true,
                show_analysis: true,
                did: None,
                config: None,
                alone: None,
                _stop: stop,
            });
            let generation = self.next_generation();
            inner.on_welcome(*welcome, generation)?;
            inner.active = Source::Shared;
            id
        };
        let this = self.clone();
        tokio::spawn(async move {
            loop {
                let update = tokio::select! {
                    u = guest.recv() => u,
                    _ = &mut stopped => break,
                };
                if !this.on_update(id, update).await {
                    break;
                }
            }
            guest.close().await;
        });
        self.emit().await;
        self.state().await
    }

    /// The guest's side: what the host says. False once it is over.
    async fn on_update(&self, id: u64, update: Option<Update>) -> bool {
        let mut refused = None;
        let goes_on = {
            let mut inner = self.inner.lock().await;
            if inner.shared.as_ref().is_none_or(|s| s.id != id) {
                return false;
            }
            let result = match update {
                None => Err(ReviewError::Other("the connection was lost".into())),
                Some(Update::Refused { message }) => {
                    refused = Some(message);
                    Ok(())
                }
                Some(Update::Welcome(w)) => {
                    let generation = self.next_generation();
                    inner.on_welcome(*w, generation)
                }
                Some(u) => inner.on_change(u),
            };
            if let Err(e) = &result {
                log::warn!("the shared review ended: {e}");
                refused = Some("The shared review has ended. You keep your copy.".into());
                if let Some(s) = inner.shared.as_mut() {
                    s.connected = false;
                }
            }
            result.is_ok()
        };
        if let Some(message) = refused {
            self.session.sink().emit(Event::Error { message });
        }
        self.emit().await;
        goes_on
    }

    /// Ends the shared review for everybody (host), or leaves it.
    pub async fn leave(&self) -> Result<ReviewState, ReviewError> {
        self.inner.lock().await.end_shared();
        self.emit().await;
        self.state().await
    }

    /// Steps aside with a private copy, or comes back. The copy is dropped
    /// then, unless `share_line` puts its line into the shared review.
    pub async fn alone(&self, on: bool, share_line: bool) -> Result<ReviewState, ReviewError> {
        let work = {
            let mut inner = self.inner.lock().await;
            let generation = self.next_generation();
            let s = inner.shared.as_ref().filter(|s| s.connected);
            let source = s
                .ok_or_else(|| ReviewError::Other("no shared review".into()))?
                .source;
            inner.active = source;
            let mut line = None;
            if on {
                let review = inner.slot(source).as_ref().ok_or(ReviewError::NoReview)?;
                let copy = review.private_copy(generation);
                if let Some(s) = inner.shared.as_mut().filter(|s| s.alone.is_none()) {
                    s.alone = Some(Alone {
                        fork: copy.tree.nodes.len(),
                        review: copy,
                    });
                }
            } else if let Some(alone) = inner.shared.as_mut().and_then(|s| s.alone.take())
                && share_line
            {
                line = alone.line();
            }
            let mut actions = vec![Action::Away { on }];
            actions.extend(line.map(|change| Action::Change { change }));
            let mut work = None;
            for action in actions {
                match inner.shared.as_ref().map(|s| &s.role) {
                    Some(Role::Guest { send }) => send(action),
                    _ => work = inner.perform(source, ME, action, true)?.or(work),
                }
            }
            work
        };
        self.analyse(work);
        self.emit().await;
        self.state().await
    }

    /// Shows or hides KataGo's opinion for everybody. Only the host can.
    pub async fn show_analysis(&self, on: bool) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            match inner.shared.as_mut() {
                Some(s) if matches!(s.role, Role::Host { .. }) => {
                    s.show_analysis = on;
                    s.tell(Update::ShowAnalysis { on });
                }
                _ => {
                    return Err(ReviewError::Other(
                        "only the host can show or hide the analysis".into(),
                    ));
                }
            }
        }
        self.emit().await;
        self.state().await
    }

    /// The user starts or stops writing a comment.
    pub async fn writing(&self, node: Option<usize>) -> Result<(), ReviewError> {
        if self.inner.lock().await.is_shared() {
            self.act(Action::Writing { node }).await?;
        }
        Ok(())
    }
}

impl Alone {
    /// The change that adds what was tried to the shared review.
    fn line(&self) -> Option<Change> {
        let path = self.review.tree.path_to(self.review.cursor);
        let at = path.iter().position(|&n| n >= self.fork)?;
        Some(Change::Paste {
            node: path[at - 1],
            text: change::to_text(&self.review.tree, path[at]),
        })
    }
}

impl Reviews {
    /// Passes a new analysis on, if it belongs to the shared review.
    pub(super) fn tell_analysis(&mut self, generation: u64, nodes: &[usize], r: &Response) {
        let Some(source) = self.shared.as_ref().map(|s| s.source) else {
            return;
        };
        let is_shared = self
            .slot(source)
            .as_ref()
            .is_some_and(|r| r.generation == generation);
        if let Some(s) = self.shared.as_ref().filter(|_| is_shared) {
            for &node in nodes {
                let analysis = Compact::of(r);
                s.tell(Update::Analysis { node, analysis });
            }
        }
    }

    fn end_shared(&mut self) {
        self.shared = None;
    }

    /// Does `action` to a review and tells the guests, if it is shared.
    fn perform(
        &mut self,
        source: Source,
        author: Author,
        action: Action,
        shared: bool,
    ) -> Result<Work, ReviewError> {
        match &action {
            Action::Writing { node } => {
                let Some(s) = self.shared.as_mut() else {
                    return Ok(None);
                };
                if let Some(n) = node
                    && let Some(p) = s.writer(*n, author)
                {
                    return Err(busy(p));
                }
                if let Some(p) = s.person(author) {
                    p.writing = *node;
                }
                s.tell(Update::People {
                    people: s.people.clone(),
                });
                return Ok(None);
            }
            Action::Away { on } => {
                if let Some(s) = self.shared.as_mut() {
                    if let Some(p) = s.person(author) {
                        p.away = *on;
                        p.writing = None;
                    }
                    s.tell(Update::People {
                        people: s.people.clone(),
                    });
                }
                return Ok(None);
            }
            Action::Change {
                change: Change::Comment { node, .. },
            } if shared => {
                if let Some(p) = self.shared.as_ref().and_then(|s| s.writer(*node, author)) {
                    return Err(busy(p));
                }
            }
            _ => {}
        }
        let what = action.what();
        let review = if shared {
            self.slot(source).as_mut()
        } else {
            self.active_mut()
        };
        let r = review.ok_or(ReviewError::NoReview)?;
        let (edit, positions) = r.perform(source, author, action)?;
        let cursor = r.cursor;
        let work = (r.generation, cursor, r.tree.main_line().contains(&cursor));
        if shared {
            if let Some(s) = self.shared.as_mut() {
                s.tell(match edit {
                    Some(edit) => Update::Edit {
                        edit,
                        cursor: Some(cursor),
                    },
                    None => Update::Cursor { node: cursor },
                });
                if let Some(what) = what {
                    s.note(author, what);
                }
            }
            self.update_people();
        }
        Ok(positions.then_some(work))
    }

    fn on_welcome(&mut self, w: Welcome, generation: u64) -> Result<(), ReviewError> {
        let bad = || ReviewError::Other("the other app sent a broken record".into());
        if !w.tree.is_consistent() || !w.tree.is_attached(w.cursor) {
            return Err(bad());
        }
        let mut review = Review::new(w.tree, None, None, 0)?;
        review.generation = generation;
        review.cursor = w.cursor;
        for (n, a) in w.analyses {
            review.data.get_mut(n).ok_or_else(bad)?.analysis = Some(a.into_response());
        }
        review.unsaved = true;
        self.joined = Some(review);
        if let Some(s) = self.shared.as_mut() {
            s.me = w.you;
            s.people = w.people;
            s.show_analysis = w.show_analysis;
            s.config = Some(w.grading.into_config());
            s.alone = None;
        }
        Ok(())
    }

    /// Follows the host.
    fn on_change(&mut self, update: Update) -> Result<(), ReviewError> {
        let (Some(s), Some(r)) = (self.shared.as_mut(), self.joined.as_mut()) else {
            return Err(ReviewError::NoReview);
        };
        match update {
            Update::Edit { edit, cursor } => {
                r.follow(&edit)?;
                if let Some(node) = cursor {
                    r.go(node)?;
                }
            }
            Update::Cursor { node } => r.go(node)?,
            Update::Analysis { node, analysis } => {
                r.data.get_mut(node).ok_or(EditError::NoNode)?.analysis =
                    Some(analysis.into_response());
            }
            Update::People { people } => s.people = people,
            Update::ShowAnalysis { on } => s.show_analysis = on,
            Update::Did { did } => s.did = Some(did),
            Update::Welcome(_) | Update::Refused { .. } => {}
        }
        Ok(())
    }
}

fn busy(p: &Person) -> ReviewError {
    ReviewError::Other(format!("{} is writing this comment", p.name))
}
