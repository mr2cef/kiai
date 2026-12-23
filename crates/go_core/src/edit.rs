//! Changes to a game record as data, with undo.
//!
//! An [`Edit`] is deterministic: applied in the same order to equal trees it
//! gives equal trees, node ids included. That is what keeps the copies of a
//! shared review the same. Nodes are never freed, only detached, so ids stay
//! valid and a removed variation can come back.
//!
//! [`History`] remembers who made which edit. Undo takes back the author's
//! own last one, and refuses if somebody else has built on it since.

use crate::sgf::{Property, SgfNode, SgfTree};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Edits an author can take back.
const MAX_HISTORY: usize = 1000;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum EditError {
    #[error("this position no longer exists")]
    NoNode,
    #[error("the start of the game cannot be moved or removed")]
    Root,
    #[error("the board size of a game cannot change")]
    Size,
    #[error("not a valid change: {0}")]
    Invalid(&'static str),
    #[error("nothing to undo")]
    NothingToUndo,
    #[error("nothing to redo")]
    NothingToRedo,
    #[error("somebody else has changed this since")]
    Conflict,
}

/// A node to add. `parent` counts within the added nodes and must come
/// before the node; the first one has none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewNode {
    pub parent: Option<usize>,
    pub props: Vec<Property>,
}

/// One change to a game record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Edit {
    /// Adds a node with everything after it as a child of `parent`, as the
    /// last variation or at `index`.
    Add {
        parent: usize,
        nodes: Vec<NewNode>,
        index: Option<usize>,
    },
    /// Takes a node and everything after it out of the record.
    Remove { node: usize },
    /// Puts a removed node back.
    Restore {
        node: usize,
        parent: usize,
        index: usize,
    },
    /// Changes the order of the variations: 0 is the main line.
    Reorder { node: usize, index: usize },
    /// Replaces properties of a node. No values: the property is removed.
    Set { node: usize, props: Vec<Property> },
    /// Several edits that belong together, all or none.
    Group { edits: Vec<Edit> },
}

impl Edit {
    /// Adds one node after `parent`.
    pub fn add(parent: usize, props: Vec<Property>) -> Edit {
        Edit::Add {
            parent,
            nodes: vec![NewNode {
                parent: None,
                props,
            }],
            index: None,
        }
    }

    /// Whether it changes nothing.
    pub fn is_empty(&self) -> bool {
        match self {
            Edit::Set { props, .. } => props.is_empty(),
            Edit::Group { edits } => edits.iter().all(Edit::is_empty),
            _ => false,
        }
    }

    pub fn set(node: usize, id: &str, values: Vec<String>) -> Edit {
        Edit::Set {
            node,
            props: vec![Property {
                id: id.into(),
                values,
            }],
        }
    }
}

impl SgfTree {
    /// Whether `node` is part of the record (exists and is not removed).
    pub fn is_attached(&self, node: usize) -> bool {
        node < self.nodes.len() && self.path_to(node)[0] == 0
    }

    /// Whether the links between the nodes fit together, for a tree from
    /// elsewhere.
    pub fn is_consistent(&self) -> bool {
        let n = self.nodes.len();
        n > 0
            && self.nodes[0].parent.is_none()
            && self.nodes.iter().enumerate().all(|(id, node)| {
                let children = &node.children;
                children.iter().enumerate().all(|(i, &c)| {
                    c > id
                        && c < n
                        && self.nodes[c].parent == Some(id)
                        && !children[..i].contains(&c)
                }) && node
                    .parent
                    .is_none_or(|p| p < id && self.nodes[p].children.contains(&id))
            })
    }

    /// The node and everything after it, parents first.
    pub fn subtree(&self, node: usize) -> Vec<usize> {
        let mut out = vec![node];
        let mut i = 0;
        while i < out.len() {
            out.extend(&self.nodes[out[i]].children);
            i += 1;
        }
        out
    }

    /// A copy of the node and everything after it, e.g. for the clipboard.
    pub fn copy(&self, node: usize) -> Vec<NewNode> {
        let ids = self.subtree(node);
        let position = |id| ids.iter().position(|&i| i == id);
        ids.iter()
            .enumerate()
            .map(|(i, &id)| NewNode {
                parent: (i > 0)
                    .then(|| self.nodes[id].parent.and_then(position))
                    .flatten(),
                props: self.nodes[id].props.clone(),
            })
            .collect()
    }

    fn attached(&self, node: usize) -> Result<(), EditError> {
        self.is_attached(node)
            .then_some(())
            .ok_or(EditError::NoNode)
    }

    /// The parent of a node that can be moved, and its place there.
    fn place(&self, node: usize) -> Result<(usize, usize), EditError> {
        self.attached(node)?;
        let parent = self.nodes[node].parent.ok_or(EditError::Root)?;
        let index = self.nodes[parent]
            .children
            .iter()
            .position(|&c| c == node)
            .ok_or(EditError::NoNode)?;
        Ok((parent, index))
    }

    fn insert(&mut self, node: usize, parent: usize, index: usize) {
        self.nodes[node].parent = Some(parent);
        let children = &mut self.nodes[parent].children;
        children.insert(index.min(children.len()), node);
    }

    /// Applies an edit and returns the one that takes it back. On an error
    /// nothing has changed.
    pub fn apply(&mut self, edit: &Edit) -> Result<Edit, EditError> {
        match edit {
            Edit::Group { edits } => {
                let mut back = Vec::with_capacity(edits.len());
                for e in edits {
                    match self.apply(e) {
                        Ok(inverse) => back.push(inverse),
                        Err(error) => {
                            for b in back.iter().rev() {
                                // Taking back what just worked cannot fail.
                                let _ = self.apply(b);
                            }
                            return Err(error);
                        }
                    }
                }
                back.reverse();
                Ok(Edit::Group { edits: back })
            }
            Edit::Add {
                parent,
                nodes,
                index,
            } => {
                self.attached(*parent)?;
                let ordered = nodes.iter().enumerate().all(|(i, n)| match n.parent {
                    None => i == 0,
                    Some(p) => p < i,
                });
                if nodes.is_empty() || !ordered {
                    return Err(EditError::Invalid("broken variation"));
                }
                let first = self.nodes.len();
                for n in nodes {
                    let id = self.nodes.len();
                    let parent = n.parent.map(|p| first + p);
                    self.nodes.push(SgfNode {
                        props: n.props.clone(),
                        parent,
                        children: Vec::new(),
                    });
                    if let Some(p) = parent {
                        self.nodes[p].children.push(id);
                    }
                }
                self.insert(first, *parent, index.unwrap_or(usize::MAX));
                Ok(Edit::Remove { node: first })
            }
            Edit::Remove { node } => {
                let (parent, index) = self.place(*node)?;
                self.nodes[parent].children.remove(index);
                self.nodes[*node].parent = None;
                Ok(Edit::Restore {
                    node: *node,
                    parent,
                    index,
                })
            }
            Edit::Restore {
                node,
                parent,
                index,
            } => {
                self.attached(*parent)?;
                // Parents come before their children, always.
                let detached = *node > *parent
                    && self
                        .nodes
                        .get(*node)
                        .is_some_and(|n: &SgfNode| n.parent.is_none());
                if !detached {
                    return Err(EditError::NoNode);
                }
                self.insert(*node, *parent, *index);
                Ok(Edit::Remove { node: *node })
            }
            Edit::Reorder { node, index } => {
                let (parent, old) = self.place(*node)?;
                self.nodes[parent].children.remove(old);
                self.insert(*node, parent, *index);
                Ok(Edit::Reorder {
                    node: *node,
                    index: old,
                })
            }
            Edit::Set { node, props } => {
                self.attached(*node)?;
                if props.iter().any(|p| p.id == "SZ") {
                    return Err(EditError::Size);
                }
                if props
                    .iter()
                    .any(|p| p.id.is_empty() || !p.id.bytes().all(|b| b.is_ascii_uppercase()))
                {
                    return Err(EditError::Invalid("bad property name"));
                }
                let n = &mut self.nodes[*node];
                let old = props
                    .iter()
                    .map(|p| Property {
                        id: p.id.clone(),
                        values: n.values(&p.id).to_vec(),
                    })
                    .collect();
                for p in props {
                    n.set(&p.id, p.values.clone());
                }
                Ok(Edit::Set {
                    node: *node,
                    props: old,
                })
            }
        }
    }
}

/// Whoever makes changes: 0 is this computer, others are friends in a
/// shared review.
pub type Author = u32;

#[derive(Debug, Clone)]
struct Entry {
    author: Author,
    /// Counts all edits, so it is clear which ones came later.
    seq: u64,
    /// What was done, to see whether two edits get in each other's way.
    done: Edit,
    inverse: Edit,
    undone: bool,
}

/// Who changed what, for undo and redo.
#[derive(Debug, Clone, Default)]
pub struct History {
    entries: Vec<Entry>,
    seq: u64,
}

impl History {
    /// Applies an edit and remembers it.
    pub fn apply(
        &mut self,
        tree: &mut SgfTree,
        author: Author,
        edit: Edit,
    ) -> Result<(), EditError> {
        let inverse = tree.apply(&edit)?;
        // A new change ends the author's chance to redo older ones.
        self.entries.retain(|e| !(e.author == author && e.undone));
        self.seq += 1;
        self.entries.push(Entry {
            author,
            seq: self.seq,
            done: edit,
            inverse,
            undone: false,
        });
        if self.entries.len() > MAX_HISTORY {
            self.entries.remove(0);
        }
        Ok(())
    }

    pub fn can_undo(&self, author: Author) -> bool {
        self.undo_entry(author).is_some()
    }

    pub fn can_redo(&self, author: Author) -> bool {
        self.redo_entry(author).is_some()
    }

    fn undo_entry(&self, author: Author) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|e| e.author == author && !e.undone)
    }

    /// The author's undone entries are always the last ones; redo starts
    /// with the oldest.
    fn redo_entry(&self, author: Author) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.author == author && e.undone)
    }

    /// Takes back the author's last change and returns the edit that did it.
    pub fn undo(&mut self, tree: &mut SgfTree, author: Author) -> Result<Edit, EditError> {
        let i = self.undo_entry(author).ok_or(EditError::NothingToUndo)?;
        self.turn(tree, i)
    }

    /// Repeats the author's last undone change and returns that edit.
    pub fn redo(&mut self, tree: &mut SgfTree, author: Author) -> Result<Edit, EditError> {
        let i = self.redo_entry(author).ok_or(EditError::NothingToRedo)?;
        self.turn(tree, i)
    }

    /// Applies the inverse of entry `i`, which then holds the way back.
    fn turn(&mut self, tree: &mut SgfTree, i: usize) -> Result<Edit, EditError> {
        let entry = &self.entries[i];
        let edit = entry.inverse.clone();
        let conflict = self
            .entries
            .iter()
            .filter(|e| e.seq > entry.seq && e.author != entry.author)
            .any(|e| in_the_way(tree, &edit, &e.done));
        let result = if conflict {
            Err(EditError::Conflict)
        } else {
            tree.apply(&edit)
        };
        match result {
            Ok(inverse) => {
                self.seq += 1;
                let entry = &mut self.entries[i];
                entry.seq = self.seq;
                entry.done = edit.clone();
                entry.inverse = inverse;
                entry.undone = !entry.undone;
                Ok(edit)
            }
            Err(e) => {
                // It will never work; the next undo tries the one before.
                self.entries.remove(i);
                Err(e)
            }
        }
    }
}

/// Whether taking something back with `edit` would destroy `later`.
fn in_the_way(tree: &SgfTree, edit: &Edit, later: &Edit) -> bool {
    if let Edit::Group { edits } = later {
        return edits.iter().any(|l| in_the_way(tree, edit, l));
    }
    match edit {
        Edit::Group { edits } => edits.iter().any(|e| in_the_way(tree, e, later)),
        Edit::Remove { node } => {
            let gone = tree.subtree(*node);
            match later {
                Edit::Add { parent, .. } | Edit::Restore { parent, .. } => gone.contains(parent),
                Edit::Set { node, .. } => gone.contains(node),
                Edit::Remove { .. } | Edit::Reorder { .. } | Edit::Group { .. } => false,
            }
        }
        Edit::Set { node, props } => match later {
            Edit::Set {
                node: n,
                props: theirs,
            } => n == node && theirs.iter().any(|t| props.iter().any(|p| p.id == t.id)),
            _ => false,
        },
        Edit::Add { .. } | Edit::Restore { .. } | Edit::Reorder { .. } => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sgf::{parse, write};

    fn tree(s: &str) -> SgfTree {
        parse(s.as_bytes()).unwrap().remove(0)
    }

    fn text(t: &SgfTree) -> String {
        write(std::slice::from_ref(t))
            .replace("CA[UTF-8]", "")
            .replace('\n', "")
    }

    fn prop(id: &str, v: &str) -> Property {
        Property {
            id: id.into(),
            values: vec![v.into()],
        }
    }

    const T: &str = "(;SZ[9];B[aa](;W[bb]C[x];B[cc])(;W[dd]))";

    #[test]
    fn every_edit_can_be_taken_back() {
        let edits = [
            Edit::add(1, vec![prop("W", "ee")]),
            Edit::Add {
                parent: 1,
                nodes: tree(T).copy(1),
                index: Some(0),
            },
            Edit::Remove { node: 2 },
            Edit::Reorder { node: 4, index: 0 },
            Edit::set(2, "C", vec!["y".into()]),
            Edit::set(2, "C", vec![]),
            Edit::Set {
                node: 0,
                props: vec![prop("PB", "A"), prop("KM", "7")],
            },
            Edit::Group {
                edits: vec![
                    Edit::Remove { node: 2 },
                    Edit::set(4, "C", vec!["y".into()]),
                    Edit::Remove { node: 4 },
                ],
            },
        ];
        for e in edits {
            let mut t = tree(T);
            let before = text(&t);
            let back = t.apply(&e).unwrap();
            let after = text(&t);
            assert_ne!(before, after, "{e:?}");
            let again = t.apply(&back).unwrap();
            assert_eq!(text(&t), before, "{e:?}");
            t.apply(&again).unwrap();
            assert_eq!(text(&t), after, "{e:?}");
        }
    }

    #[test]
    fn copies_a_variation() {
        let mut t = tree(T);
        let copy = t.copy(1);
        assert_eq!(copy.len(), 4);
        t.apply(&Edit::Add {
            parent: 3,
            nodes: copy,
            index: None,
        })
        .unwrap();
        assert_eq!(
            text(&t),
            "(;SZ[9];B[aa](;W[bb]C[x];B[cc];B[aa](;W[bb]C[x];B[cc])(;W[dd]))(;W[dd]))"
        );
    }

    #[test]
    fn bad_edits_change_nothing() {
        let mut t = tree(T);
        let before = t.clone();
        for (e, want) in [
            (Edit::Remove { node: 0 }, EditError::Root),
            (Edit::Remove { node: 9 }, EditError::NoNode),
            (Edit::add(9, vec![]), EditError::NoNode),
            (Edit::Reorder { node: 0, index: 1 }, EditError::Root),
            (Edit::set(0, "SZ", vec!["13".into()]), EditError::Size),
            (
                Edit::Group {
                    edits: vec![
                        Edit::Remove { node: 2 },
                        Edit::set(4, "C", vec!["y".into()]),
                        Edit::set(3, "C", vec!["y".into()]),
                    ],
                },
                EditError::NoNode,
            ),
            (
                Edit::Restore {
                    node: 2,
                    parent: 1,
                    index: 0,
                },
                EditError::NoNode,
            ),
        ] {
            assert_eq!(t.apply(&e), Err(want), "{e:?}");
        }
        for e in [
            Edit::set(1, "c]", vec![]),
            Edit::Add {
                parent: 0,
                nodes: vec![],
                index: None,
            },
            Edit::Add {
                parent: 0,
                nodes: vec![NewNode {
                    parent: Some(0),
                    props: vec![],
                }],
                index: None,
            },
        ] {
            assert!(matches!(t.apply(&e), Err(EditError::Invalid(_))), "{e:?}");
        }
        assert_eq!(t, before);
        // Nothing can be changed or restored inside a removed variation.
        t.apply(&Edit::Remove { node: 2 }).unwrap();
        assert_eq!(t.apply(&Edit::add(3, vec![])), Err(EditError::NoNode));
        assert_eq!(
            t.apply(&Edit::Restore {
                node: 2,
                parent: 3,
                index: 0
            }),
            Err(EditError::NoNode),
            "a loop"
        );
    }

    #[test]
    fn broken_trees_are_noticed() {
        let mut t = tree(T);
        assert!(t.is_consistent());
        t.apply(&Edit::Remove { node: 2 }).unwrap();
        assert!(t.is_consistent());
        let mut bad = t.clone();
        bad.nodes[4].parent = Some(3);
        assert!(!bad.is_consistent());
        t.nodes[1].children.push(99);
        assert!(!t.is_consistent());
        assert!(!SgfTree { nodes: vec![] }.is_consistent());
    }

    #[test]
    fn undo_and_redo_walk_through_the_changes() {
        let mut t = tree(T);
        let mut h = History::default();
        let mut states = vec![text(&t)];
        for e in [
            Edit::add(4, vec![prop("B", "ee")]),
            Edit::set(5, "C", vec!["new".into()]),
            Edit::Remove { node: 4 },
            Edit::Reorder { node: 2, index: 0 },
        ] {
            h.apply(&mut t, 0, e).unwrap();
            states.push(text(&t));
        }
        for want in states.iter().rev().skip(1) {
            h.undo(&mut t, 0).unwrap();
            assert_eq!(&text(&t), want);
        }
        assert_eq!(h.undo(&mut t, 0), Err(EditError::NothingToUndo));
        for want in &states[1..] {
            h.redo(&mut t, 0).unwrap();
            assert_eq!(&text(&t), want);
        }
        assert_eq!(h.redo(&mut t, 0), Err(EditError::NothingToRedo));
        h.undo(&mut t, 0).unwrap();
        h.undo(&mut t, 0).unwrap();
        assert!(h.can_redo(0));
        h.apply(&mut t, 0, Edit::set(0, "PB", vec!["A".into()]))
            .unwrap();
        assert!(!h.can_redo(0), "a new change ends redo");
        h.undo(&mut t, 0).unwrap();
        assert_eq!(text(&t), states[2]);
    }

    #[test]
    fn everybody_takes_back_their_own_changes() {
        let mut t = tree(T);
        let mut h = History::default();
        h.apply(&mut t, 1, Edit::set(2, "C", vec!["one".into()]))
            .unwrap();
        h.apply(&mut t, 2, Edit::set(4, "C", vec!["two".into()]))
            .unwrap();
        h.undo(&mut t, 1).unwrap();
        assert_eq!(t.nodes[2].get("C"), Some("x"));
        assert_eq!(t.nodes[4].get("C"), Some("two"));
        assert!(!h.can_undo(1));
        assert!(h.can_undo(2));
    }

    #[test]
    fn undo_never_destroys_what_others_did() {
        let mut t = tree(T);
        let mut h = History::default();
        // 1 adds a move, 2 goes on from there.
        h.apply(&mut t, 1, Edit::set(0, "PB", vec!["A".into()]))
            .unwrap();
        h.apply(&mut t, 1, Edit::add(4, vec![prop("B", "ee")]))
            .unwrap();
        h.apply(&mut t, 2, Edit::add(5, vec![prop("W", "ff")]))
            .unwrap();
        let before = t.clone();
        assert_eq!(h.undo(&mut t, 1), Err(EditError::Conflict));
        assert_eq!(t, before);
        // The next undo reaches the change before it.
        h.undo(&mut t, 1).unwrap();
        assert_eq!(t.root().get("PB"), None);
        // The same comment, changed by both.
        h.apply(&mut t, 1, Edit::set(2, "C", vec!["one".into()]))
            .unwrap();
        h.apply(&mut t, 2, Edit::set(2, "C", vec!["two".into()]))
            .unwrap();
        assert_eq!(h.undo(&mut t, 1), Err(EditError::Conflict));
        assert_eq!(t.nodes[2].get("C"), Some("two"));
    }

    #[test]
    fn the_same_edits_give_the_same_tree_elsewhere() {
        let mut host = tree(T);
        let mut guest = host.clone();
        let mut h = History::default();
        let mut sent = Vec::new();
        for (who, e) in [
            (1, Edit::add(1, vec![prop("W", "ee")])),
            (2, Edit::Remove { node: 2 }),
            (1, Edit::add(5, vec![prop("B", "ff")])),
        ] {
            h.apply(&mut host, who, e.clone()).unwrap();
            sent.push(e);
        }
        sent.push(h.undo(&mut host, 2).unwrap());
        sent.push(h.undo(&mut host, 1).unwrap());
        sent.push(h.redo(&mut host, 1).unwrap());
        for e in &sent {
            let line = serde_json::to_string(e).unwrap();
            guest.apply(&serde_json::from_str(&line).unwrap()).unwrap();
        }
        assert_eq!(guest, host);
    }
}
