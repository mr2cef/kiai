//! A review: the game record, KataGo's analyses of its positions, and the
//! position the user looks at.

use super::save::strip_generated;
use super::{ReviewError, Source};
use coach::{FeedbackConfig, MoveRating};
use engine::Response;
use go_core::edit::{Author, Edit, History};
use go_core::sgf::{self, GameInfo, SgfTree};
use go_core::{Color, Game, Move, markup, to_gtp};
use std::collections::BTreeSet;

#[derive(Default, Clone)]
pub(super) struct NodeData {
    pub(super) analysis: Option<Response>,
    /// Bumped when an edit changes the position, so that a running analysis
    /// of the old one is not taken for the new one.
    pub(super) revision: u32,
}

/// Part of a line that KataGo sees as one game. Stones placed freely in the
/// middle of a record start a new part.
pub(super) struct Segment {
    /// The game at the end of this part.
    pub(super) game: Game,
    /// Its nodes, with the number of moves up to each.
    pub(super) nodes: Vec<(usize, usize)>,
}

pub(super) struct Review {
    pub(super) tree: SgfTree,
    /// The other games of the file, before and after this one. They are not
    /// shown, but saving writes them back.
    pub(super) others: [Vec<SgfTree>; 2],
    pub(super) data: Vec<NodeData>,
    pub(super) info: GameInfo,
    pub(super) cursor: usize,
    pub(super) file: Option<String>,
    pub(super) human: Option<Color>,
    pub(super) visits: u32,
    /// Bumped when the review is replaced; older analyses are dropped.
    pub(super) generation: u64,
    pub(super) query_seq: u64,
    /// Ids of running queries.
    pub(super) running: BTreeSet<String>,
    pub(super) main_done: usize,
    pub(super) main_total: usize,
    /// Changed by the user since it was opened or saved.
    pub(super) unsaved: bool,
    /// For [`Source::Game`]: which game, and the nodes of its moves.
    pub(super) game_id: u64,
    pub(super) game_path: Vec<usize>,
    pub(super) history: History,
}

impl Segment {
    /// Whether KataGo accepts the start: every stone needs a liberty.
    pub(super) fn is_playable(&self) -> bool {
        let start = self.game.start();
        start
            .points()
            .all(|(p, stone)| stone.is_none() || start.group(p).1 > 0)
    }
}

impl Review {
    pub(super) fn new(
        tree: SgfTree,
        human: Option<Color>,
        file: Option<String>,
        visits: u32,
    ) -> Result<Self, ReviewError> {
        let info = GameInfo::read(tree.root())?;
        // Validates the setup (stones on the board).
        start(&tree, &info)?;
        let data = vec![NodeData::default(); tree.nodes.len()];
        Ok(Review {
            tree,
            others: Default::default(),
            data,
            info,
            cursor: 0,
            file,
            human,
            visits,
            generation: 0,
            query_seq: 0,
            running: BTreeSet::new(),
            main_done: 0,
            main_total: 0,
            unsaved: false,
            game_id: 0,
            game_path: vec![0],
            history: History::default(),
        })
    }

    pub(super) fn add_move(&mut self, at: usize, color: Color, mv: Move) -> usize {
        self.data.push(NodeData::default());
        self.tree.add_child(at, sgf::move_props(color, mv))
    }

    pub(super) fn child_with(&self, at: usize, color: Color, mv: Move) -> Option<usize> {
        self.tree.nodes[at]
            .children
            .iter()
            .copied()
            .find(|&c| self.mv(c) == Some((color, mv)))
    }

    /// Detaches a node and everything after it. The cursor leaves the branch.
    pub(super) fn detach(&mut self, id: usize, parent: usize) {
        self.tree.nodes[parent].children.retain(|&c| c != id);
        self.tree.nodes[id].parent = None; // no longer written
        if self.tree.path_to(self.cursor).first() != Some(&0) {
            self.cursor = parent;
        }
    }

    pub(super) fn make_first(&mut self, id: usize, parent: usize) {
        let children = &mut self.tree.nodes[parent].children;
        children.retain(|&c| c != id);
        children.insert(0, id);
    }

    /// Brings the review of a running game up to date. The user's variations
    /// stay. Moves the player took back go, unless a variation starts there.
    pub(super) fn follow_game(&mut self, game: &Game) {
        let result = game.result().map(|r| sgf::result_string(&r));
        self.tree
            .root_mut()
            .set("RE", result.clone().into_iter().collect());
        self.info.result = result;

        let moves: Vec<(Color, Move)> = game.moves().collect();
        let same = self.game_path[1..]
            .iter()
            .zip(&moves)
            .take_while(|(id, m)| self.tree.is_attached(**id) && self.mv(**id) == Some(**m))
            .count();
        if same == moves.len() && same + 1 == self.game_path.len() {
            return;
        }
        let at_end = self.cursor == *self.game_path.last().expect("has the root");
        let old = self.game_path.split_off(same + 1);
        if let Some(&first) = old.first()
            && old.iter().all(|&n| self.tree.nodes[n].children.len() <= 1)
            && old
                .last()
                .is_some_and(|&n| self.tree.nodes[n].children.is_empty())
        {
            self.detach(first, self.game_path[same]);
        }
        for &(color, mv) in &moves[same..] {
            let at = *self.game_path.last().expect("has the root");
            let id = match self.child_with(at, color, mv) {
                Some(id) => id,
                None => self.add_move(at, color, mv),
            };
            self.make_first(id, at);
            self.game_path.push(id);
        }
        if at_end {
            self.cursor = *self.game_path.last().expect("has the root");
        }
    }

    pub(super) fn mv(&self, id: usize) -> Option<(Color, Move)> {
        sgf::node_move(&self.tree.nodes[id], self.info.size)
            .ok()
            .flatten()
    }

    /// The parts of the path to `id` that can be played, and whether that is
    /// all of it. It ends early at an illegal move.
    pub(super) fn segments(&self, id: usize) -> (Vec<Segment>, bool) {
        let path = self.tree.path_to(id);
        let Ok(game) = start(&self.tree, &self.info) else {
            return (Vec::new(), false);
        };
        let mut done = Vec::new();
        let mut current = Segment {
            game,
            nodes: vec![(0, 0)],
        };
        for &n in &path[1..] {
            let node = &self.tree.nodes[n];
            if let Some((c, mv)) = self.mv(n) {
                if current.game.apply(c, mv).is_err() {
                    done.push(current);
                    return (done, false);
                }
            } else {
                let stones = markup::placed(node, self.info.size);
                let to_move = markup::to_move(node);
                if !stones.is_empty() || to_move.is_some() {
                    let to_move = to_move.unwrap_or(current.game.to_move());
                    let Ok(game) = current.game.edited(stones, to_move) else {
                        done.push(current);
                        return (done, false);
                    };
                    done.push(std::mem::replace(
                        &mut current,
                        Segment {
                            game,
                            nodes: Vec::new(),
                        },
                    ));
                }
            }
            let turn = current.game.move_count();
            current.nodes.push((n, turn));
        }
        done.push(current);
        (done, true)
    }

    /// The position after `id`. Fails after an illegal move.
    pub(super) fn game_at(&self, id: usize) -> Result<Game, ReviewError> {
        match self.segments(id) {
            (mut parts, true) => Ok(parts.pop().expect("the root is always there").game),
            _ => Err(ReviewError::Other(
                "this position comes after an illegal move".into(),
            )),
        }
    }

    /// The node played last on the way to `id`, for the mark on its stone.
    pub(super) fn last_move(&self, id: usize) -> Option<Move> {
        self.mv(id).map(|(_, mv)| mv).or_else(|| {
            let node = &self.tree.nodes[id];
            let plain = markup::placed(node, self.info.size).is_empty();
            plain.then(|| self.last_move(node.parent?)).flatten()
        })
    }

    /// Applies an edit of `author` and keeps everything else in step.
    /// Returns whether positions changed, so that they need an analysis.
    pub(super) fn edit(&mut self, author: Author, edit: Edit) -> Result<bool, ReviewError> {
        let path = self.tree.path_to(self.cursor);
        self.history.apply(&mut self.tree, author, edit.clone())?;
        Ok(self.edited(&path, &edit))
    }

    pub(super) fn undo(&mut self, author: Author, redo: bool) -> Result<bool, ReviewError> {
        let path = self.tree.path_to(self.cursor);
        let edit = if redo {
            self.history.redo(&mut self.tree, author)?
        } else {
            self.history.undo(&mut self.tree, author)?
        };
        let changed = self.edited(&path, &edit);
        self.show(&edit);
        Ok(changed)
    }

    /// Moves to where an edit happened, so that undo is never invisible.
    fn show(&mut self, edit: &Edit) {
        match edit {
            Edit::Restore { node, .. } | Edit::Set { node, .. } => self.cursor = *node,
            Edit::Group { edits } => edits.iter().take(1).for_each(|e| self.show(e)),
            Edit::Add { .. } | Edit::Remove { .. } | Edit::Reorder { .. } => {}
        }
        debug_assert!(self.tree.is_attached(self.cursor));
    }

    /// `path` led to the cursor before the edit.
    fn edited(&mut self, path: &[usize], edit: &Edit) -> bool {
        self.unsaved = true;
        self.data
            .resize_with(self.tree.nodes.len(), NodeData::default);
        // The cursor leaves a removed variation.
        self.cursor = *path
            .iter()
            .rev()
            .find(|&&n| self.tree.is_attached(n))
            .expect("the root stays");
        if let Ok(info) = GameInfo::read(self.tree.root()) {
            self.info = info;
        }
        self.refresh(edit)
    }

    /// Drops analyses of positions that an edit has changed.
    fn refresh(&mut self, edit: &Edit) -> bool {
        const POSITION: [&str; 9] = ["B", "W", "AB", "AW", "AE", "PL", "KM", "HA", "RU"];
        match edit {
            Edit::Set { node, props } => {
                let changed = props.iter().any(|p| POSITION.contains(&p.id.as_str()));
                if changed {
                    for n in self.tree.subtree(*node) {
                        self.data[n].analysis = None;
                        self.data[n].revision += 1;
                    }
                }
                changed
            }
            Edit::Add { .. } | Edit::Restore { .. } | Edit::Reorder { .. } => true,
            Edit::Remove { .. } => false,
            Edit::Group { edits } => edits.iter().fold(false, |any, e| self.refresh(e) | any),
        }
    }

    /// The line the graph shows: root → cursor, then first children.
    pub(super) fn line(&self) -> Vec<usize> {
        let mut line = self.tree.path_to(self.cursor);
        while let Some(&c) = self.tree.nodes[*line.last().expect("non-empty")]
            .children
            .first()
        {
            line.push(c);
        }
        line
    }

    pub(super) fn rating(&self, cfg: &FeedbackConfig, id: usize) -> Option<MoveRating> {
        let (color, mv) = self.mv(id)?;
        let parent = self.tree.nodes[id].parent?;
        let before = self.data[parent].analysis.as_ref()?;
        let after = self.data[id].analysis.as_ref()?;
        let gtp = match mv {
            Move::Play { point } => to_gtp(point, self.info.size),
            Move::Pass => "pass".into(),
        };
        Some(coach::rate(cfg, self.info.size, color, &gtp, before, after))
    }

    pub(super) fn user_comment(&self, id: usize) -> Option<String> {
        let c = strip_generated(self.tree.nodes[id].get("C")?);
        (!c.trim().is_empty()).then(|| c.to_string())
    }
}

/// The review of the game and of a file, and which one is shown.
#[derive(Default)]
pub(super) struct Reviews {
    pub(super) game: Option<Review>,
    pub(super) file: Option<Review>,
    pub(super) active: Source,
}

impl Reviews {
    pub(super) fn slot(&mut self, source: Source) -> &mut Option<Review> {
        match source {
            Source::Game => &mut self.game,
            Source::File => &mut self.file,
        }
    }

    pub(super) fn active(&self) -> Option<&Review> {
        match self.active {
            Source::Game => self.game.as_ref(),
            Source::File => self.file.as_ref(),
        }
    }

    pub(super) fn active_mut(&mut self) -> Option<&mut Review> {
        self.slot(self.active).as_mut()
    }

    /// The review an analysis belongs to, unless it was replaced.
    pub(super) fn by_generation(&mut self, generation: u64) -> Option<&mut Review> {
        [self.game.as_mut(), self.file.as_mut()]
            .into_iter()
            .flatten()
            .find(|r| r.generation == generation)
    }
}

/// The board and the player to move at the start of a record.
fn start(tree: &SgfTree, info: &GameInfo) -> Result<Game, ReviewError> {
    let setup = sgf::setup(tree.root(), info.size)?;
    Ok(Game::with_setup(info.size, info.komi, setup)?)
}
