//! Reviewing a finished (or loaded) game: KataGo analyses every position,
//! both players' moves are rated, and the user can try variations.
//!
//! The [`SgfTree`] is the review tree, so comments, unknown properties and
//! variations of a loaded file survive a save. Next to it, each node keeps
//! KataGo's analysis of the position after it. Ratings are not stored: they
//! are computed from the analyses with the *current* feedback config, so
//! changed thresholds apply at once.
//!
//! Analysis runs per line (root → node), one KataGo query asking only for
//! the positions that are still missing. Nodes without a move (comments
//! only) share the position, and so the analysis, of their parent. Stones
//! placed freely in the middle of a record start a new query.
//!
//! Every change is a [`go_core::edit::Edit`], so it can be undone.

mod analysis;
mod change;
mod record;
mod save;
mod shared;
#[cfg(test)]
mod shared_tests;
#[cfg(test)]
mod tests;
mod view;

pub use change::Change;
pub use view::ReviewState;

use crate::session::{Event, Session, SessionError};
use go_core::Move;
use go_core::edit::{Author, EditError};
use go_core::sgf::{self, SgfTree};
use record::{Review, Reviews};
use save::{tree_from_game, write_file};
use serde::{Deserialize, Serialize};
use shared::{Action, Update};
use std::path::Path;
use std::sync::Arc;
use tokio::sync::Mutex;

/// Whoever uses this computer.
const ME: Author = 0;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReviewError {
    #[error("no game to review")]
    NoReview,
    #[error(transparent)]
    Sgf(#[from] sgf::SgfError),
    #[error(transparent)]
    Game(#[from] go_core::GameError),
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error("{0}")]
    Other(String),
}

impl From<SessionError> for ReviewError {
    fn from(e: SessionError) -> Self {
        ReviewError::Other(e.to_string())
    }
}

/// What a review looks at. Both are kept side by side, so switching between
/// the game and a file loses nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Source {
    /// The game on the play screen.
    #[default]
    Game,
    /// An SGF file.
    File,
    /// A friend's review.
    Shared,
}

/// Reviews with variations that are not in a file yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Unsaved {
    pub game: bool,
    pub file: bool,
    pub shared: bool,
}

/// The review, shared between Tauri commands and analysis tasks.
#[derive(Clone)]
pub struct Reviewer {
    inner: Arc<Mutex<Reviews>>,
    session: Session,
    generation: Arc<std::sync::atomic::AtomicU64>,
    /// Analyses spawned but not finished (counted before they start, so
    /// the state never shows "idle" in between).
    queued: Arc<std::sync::atomic::AtomicUsize>,
}

impl Reviewer {
    pub fn new(session: Session) -> Self {
        Reviewer {
            inner: Arc::default(),
            session,
            generation: Arc::default(),
            queued: Arc::default(),
        }
    }

    async fn emit(&self) {
        if let Ok(s) = self.state().await {
            self.session.sink().emit(Event::Review(Box::new(s)));
        }
    }

    pub async fn state(&self) -> Result<ReviewState, ReviewError> {
        let cfg = self.session.feedback().await;
        let game_id = self.session.game_id().await;
        let inner = self.inner.lock().await;
        let review = inner.active().ok_or(ReviewError::NoReview)?;
        let shared = inner.shared.as_ref().filter(|s| s.source == inner.active);
        let mut s = review.state(shared.and_then(|s| s.config()).unwrap_or(&cfg));
        if let Some(shared) = shared {
            if shared.hides_analysis() {
                s.hide_analysis();
            }
            let view = shared.view();
            if !view.alone && !view.host && view.connected {
                let me = view.people.iter().find(|p| p.id == view.me);
                s.can_undo = me.is_some_and(|p| p.can_undo);
                s.can_redo = me.is_some_and(|p| p.can_redo);
            }
            s.shared = Some(view);
        }
        s.source = inner.active;
        s.sharing = inner
            .shared
            .as_ref()
            .filter(|s| s.connected)
            .map(|s| s.source);
        s.has_file = inner.file.is_some();
        s.has_shared = inner.joined.is_some();
        s.open_file = inner.file.as_ref().and_then(|r| r.file.clone());
        s.unsaved = Unsaved {
            // Variations of an earlier game are not asked about again.
            game: inner
                .game
                .as_ref()
                .is_some_and(|r| r.unsaved && r.game_id == game_id),
            file: inner.file.as_ref().is_some_and(|r| r.unsaved),
            shared: inner.joined.as_ref().is_some_and(|r| r.unsaved),
        };
        s.progress.running |= self.queued.load(std::sync::atomic::Ordering::SeqCst) > 0;
        Ok(s)
    }

    /// Starts reviewing `tree` as a file (replacing the last one) and
    /// analyses its main line.
    #[cfg(test)]
    async fn open(
        &self,
        tree: SgfTree,
        human: Option<go_core::Color>,
        file: Option<String>,
        visits: u32,
    ) -> Result<ReviewState, ReviewError> {
        self.put(Review::new(tree, human, file, visits)?, Source::File)
            .await
    }

    fn next_generation(&self) -> u64 {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1
    }

    async fn put(&self, mut review: Review, source: Source) -> Result<ReviewState, ReviewError> {
        let generation = self.next_generation();
        let config = self.session.feedback().await;
        review.generation = generation;
        let main_end = *review.tree.main_line().last().expect("non-empty");
        let old = {
            let mut inner = self.inner.lock().await;
            inner.active = source;
            let old = inner.slot(source).replace(review);
            inner.replaced(source, &config);
            old
        };
        if let Some(old) = old
            && let Ok(e) = self.session.engine().await
        {
            for id in &old.running {
                e.terminate(id);
            }
        }
        self.spawn_analysis(generation, main_end, true);
        let s = self.state().await?;
        self.session.sink().emit(Event::Review(Box::new(s.clone())));
        Ok(s)
    }

    /// Shows the review of the game in progress (or just finished). A review
    /// that exists already follows the game and keeps its variations.
    pub async fn open_current_game(&self, visits: u32) -> Result<ReviewState, ReviewError> {
        let current = self
            .session
            .current_game()
            .await
            .ok_or(ReviewError::NoReview)?;
        let follow = {
            let mut inner = self.inner.lock().await;
            match inner.game.as_mut().filter(|r| r.game_id == current.id) {
                Some(r) => {
                    r.visits = visits;
                    let edits = r.follow_game(&current.game)?;
                    let cursor = r.cursor;
                    inner.active = Source::Game;
                    if let Some(s) = inner.shared.as_ref().filter(|s| s.source == Source::Game) {
                        for edit in edits {
                            s.tell(Update::Edit { edit, cursor: None });
                        }
                        s.tell(Update::Cursor { node: cursor });
                    }
                    true
                }
                None => false,
            }
        };
        if follow {
            return self.resume().await;
        }
        let tree = tree_from_game(&current.game, current.human, &current.opponent);
        let mut review = Review::new(tree, Some(current.human), None, visits)?;
        review.game_id = current.id;
        review.game_path = review.tree.main_line();
        if current.game.result().is_none() {
            // A running game opens at the latest move.
            review.cursor = *review.game_path.last().expect("has the root");
        }
        self.put(review, Source::Game).await
    }

    /// Shows the opened file again.
    pub async fn show_file(&self) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            if inner.file.is_none() {
                return Err(ReviewError::NoReview);
            }
            inner.active = Source::File;
        }
        self.resume().await
    }

    /// Analyses what is still missing in the shown review, e.g. new moves of
    /// a running game, or everything if KataGo was not ready before.
    async fn resume(&self) -> Result<ReviewState, ReviewError> {
        let (generation, main_end, idle) = {
            let inner = self.inner.lock().await;
            let r = inner.active().ok_or(ReviewError::NoReview)?;
            let end = *r.tree.main_line().last().expect("non-empty");
            (r.generation, end, r.running.is_empty())
        };
        if idle {
            self.spawn_analysis(generation, main_end, true);
        }
        self.emit().await;
        self.state().await
    }

    /// Shows the friends' review again.
    pub async fn show_shared(&self) -> Result<ReviewState, ReviewError> {
        {
            let mut inner = self.inner.lock().await;
            if inner.joined.is_none() {
                return Err(ReviewError::NoReview);
            }
            inner.active = Source::Shared;
        }
        self.emit().await;
        self.state().await
    }

    /// Opens a record from text, e.g. a pasted one. Returns the state and
    /// how many games it holds.
    pub async fn open_text(
        &self,
        text: &str,
        visits: u32,
    ) -> Result<(ReviewState, usize), ReviewError> {
        let games = sgf::parse(text.as_bytes())
            .map_err(|_| ReviewError::Other("this text is not SGF".into()))?;
        self.open_games(games, None, visits).await
    }

    /// Opens the first game of an SGF file. Returns the state and how many
    /// games the file holds.
    pub async fn open_file(
        &self,
        path: &str,
        visits: u32,
    ) -> Result<(ReviewState, usize), ReviewError> {
        let bytes = std::fs::read(path).map_err(|e| ReviewError::Other(format!("{path}: {e}")))?;
        self.open_games(sgf::parse(&bytes)?, Some(path.to_string()), visits)
            .await
    }

    async fn open_games(
        &self,
        mut games: Vec<SgfTree>,
        path: Option<String>,
        visits: u32,
    ) -> Result<(ReviewState, usize), ReviewError> {
        let count = games.len();
        let after = games.split_off(1);
        let tree = games.remove(0);
        let mut review = Review::new(tree, None, path, visits)?;
        review.unsaved = review.file.is_none();
        review.others = [games, after];
        Ok((self.put(review, Source::File).await?, count))
    }

    pub async fn save(&self, path: &str) -> Result<ReviewState, ReviewError> {
        let cfg = self.session.feedback().await;
        {
            let mut inner = self.inner.lock().await;
            let r = inner.active_mut().ok_or(ReviewError::NoReview)?;
            let text = r.write_sgf(&cfg);
            write_file(Path::new(path), &text)
                .map_err(|e| ReviewError::Other(format!("{path}: {e}")))?;
            r.file = Some(path.to_string());
            r.unsaved = false;
        }
        self.emit().await;
        self.state().await
    }

    pub async fn goto(&self, node: usize) -> Result<ReviewState, ReviewError> {
        self.act(Action::Goto { node }).await
    }

    /// Plays a move at the cursor: follows an existing child with that move
    /// or adds a new variation, then analyses it.
    pub async fn play(&self, mv: Move) -> Result<ReviewState, ReviewError> {
        let node = {
            let inner = self.inner.lock().await;
            inner.active().ok_or(ReviewError::NoReview)?.cursor
        };
        self.act(Action::Play { node, mv }).await
    }

    /// Removes a variation (a node and everything after it). The root
    /// cannot be removed.
    pub async fn delete(&self, node: usize) -> Result<ReviewState, ReviewError> {
        self.change(Change::Delete { node }).await
    }

    /// Makes the line to `node` the main line.
    pub async fn promote(&self, node: usize) -> Result<ReviewState, ReviewError> {
        self.change(Change::MakeMain { node }).await
    }

    /// Changes the record the user looks at.
    pub async fn change(&self, change: Change) -> Result<ReviewState, ReviewError> {
        self.act(Action::Change { change }).await
    }

    pub async fn undo(&self) -> Result<ReviewState, ReviewError> {
        self.act(Action::Undo).await
    }

    pub async fn redo(&self) -> Result<ReviewState, ReviewError> {
        self.act(Action::Redo).await
    }

    /// The SGF text of a variation, for the clipboard.
    pub async fn copy(&self, node: usize) -> Result<String, ReviewError> {
        let inner = self.inner.lock().await;
        let r = inner.active().ok_or(ReviewError::NoReview)?;
        if !r.tree.is_attached(node) {
            return Err(EditError::NoNode.into());
        }
        Ok(change::to_text(&r.tree, node))
    }

    /// Starts an empty record.
    pub async fn new_record(
        &self,
        size: u8,
        komi: f32,
        visits: u32,
    ) -> Result<ReviewState, ReviewError> {
        let mut tree = SgfTree::default();
        sgf::GameInfo {
            size,
            komi,
            date: Some(save::today()),
            ..Default::default()
        }
        .write_to(tree.root_mut(), save::APP);
        self.put(Review::new(tree, None, None, visits)?, Source::File)
            .await
    }

    /// Shows another game of the opened file.
    pub async fn show_game(&self, index: usize) -> Result<ReviewState, ReviewError> {
        let review = {
            let mut inner = self.inner.lock().await;
            let old = inner.file.as_mut().ok_or(ReviewError::NoReview)?;
            let mut games: Vec<SgfTree> = old.others[0]
                .iter()
                .chain([&old.tree])
                .chain(&old.others[1])
                .cloned()
                .collect();
            if index >= games.len() {
                return Err(ReviewError::Other(format!("no game {}", index + 1)));
            }
            let after = games.split_off(index + 1);
            let tree = games.pop().expect("index is in range");
            let mut new = Review::new(tree, None, old.file.clone(), old.visits)?;
            new.others = [games, after];
            new.unsaved = old.unsaved;
            new
        };
        self.put(review, Source::File).await
    }
}
