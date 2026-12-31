//! What the user can do to a record, turned into [`Edit`]s.

use super::record::Review;
use super::save::with_comment;
use super::view::DETAILS;
use super::{ReviewError, Source};
use go_core::edit::{Edit, NewNode};
use go_core::markup::{self, Link, Mark, MoveNote, PositionNote, Sequence};
use go_core::sgf::{self, Property, SgfTree};
use go_core::transform::{Transform, transform};
use go_core::{Board, Color, Game, Point};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A change to the record. Each names its node: in a shared review the
/// position on the screen may have moved on meanwhile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Change {
    Mark {
        node: usize,
        point: Point,
        mark: Mark,
    },
    /// The next letter or number.
    Sequence {
        node: usize,
        point: Point,
        kind: Sequence,
    },
    Label {
        node: usize,
        point: Point,
        text: String,
    },
    Link {
        node: usize,
        from: Point,
        to: Point,
        arrow: bool,
    },
    ClearMarkup {
        node: usize,
    },
    Comment {
        node: usize,
        text: String,
    },
    Name {
        node: usize,
        text: String,
    },
    MoveNote {
        node: usize,
        note: Option<MoveNote>,
    },
    PositionNote {
        node: usize,
        note: Option<PositionNote>,
    },
    Hotspot {
        node: usize,
        on: bool,
    },
    /// Places a stone freely, or removes one.
    Stone {
        node: usize,
        point: Point,
        color: Option<Color>,
    },
    ToMove {
        node: usize,
        color: Color,
    },
    /// Game info properties by SGF name; an empty value removes one.
    Info {
        values: BTreeMap<String, String>,
    },
    Delete {
        node: usize,
    },
    /// Deletes every variation that does not lead to the node.
    DeleteOthers {
        node: usize,
    },
    MakeMain {
        node: usize,
    },
    Reorder {
        node: usize,
        index: usize,
    },
    /// Adds a variation from SGF text after the node.
    Paste {
        node: usize,
        text: String,
    },
    /// Turns, mirrors or swaps the colours of the whole record. Not in a
    /// shared review: earlier versions do not know it.
    Transform {
        how: Transform,
    },
}

impl Change {
    /// Whether the board moves on to a node this change adds.
    pub(super) fn follows(&self) -> bool {
        matches!(
            self,
            Change::Stone { .. } | Change::ToMove { .. } | Change::Paste { .. }
        )
    }

    /// The node it changes.
    pub(super) fn node(&self) -> usize {
        match self {
            Change::Info { .. } | Change::Transform { .. } => 0,
            Change::Mark { node, .. }
            | Change::Sequence { node, .. }
            | Change::Label { node, .. }
            | Change::Link { node, .. }
            | Change::ClearMarkup { node }
            | Change::Comment { node, .. }
            | Change::Name { node, .. }
            | Change::MoveNote { node, .. }
            | Change::PositionNote { node, .. }
            | Change::Hotspot { node, .. }
            | Change::Stone { node, .. }
            | Change::ToMove { node, .. }
            | Change::Delete { node }
            | Change::DeleteOthers { node }
            | Change::MakeMain { node }
            | Change::Reorder { node, .. }
            | Change::Paste { node, .. } => *node,
        }
    }

    pub(super) fn edit(&self, r: &Review, source: Source) -> Result<Edit, ReviewError> {
        let (tree, size) = (&r.tree, r.info.size);
        if !tree.is_attached(self.node()) {
            return Err(go_core::edit::EditError::NoNode.into());
        }
        let points: &[Point] = match self {
            Change::Mark { point, .. }
            | Change::Sequence { point, .. }
            | Change::Label { point, .. }
            | Change::Stone { point, .. } => &[*point],
            Change::Link { from, to, .. } => &[*from, *to],
            _ => &[],
        };
        if points.iter().any(|p| p.x >= size || p.y >= size) {
            return Err(go_core::GameError::from(go_core::IllegalMove::OffBoard).into());
        }
        Ok(match self {
            Change::Mark { node, point, mark } => {
                markup::toggle_mark(tree, *node, size, *point, *mark)
            }
            Change::Sequence { node, point, kind } => {
                markup::toggle_sequence(tree, *node, size, *point, *kind)
            }
            Change::Label { node, point, text } => {
                markup::set_label(tree, *node, size, *point, text)
            }
            Change::Link {
                node,
                from,
                to,
                arrow,
            } => markup::toggle_link(
                tree,
                *node,
                size,
                Link {
                    from: *from,
                    to: *to,
                    arrow: *arrow,
                },
            ),
            Change::ClearMarkup { node } => markup::clear(tree, *node),
            Change::Comment { node, text } => {
                let old = tree.nodes[*node].get("C");
                set_text(tree, *node, "C", with_comment(old, text))
            }
            Change::Name { node, text } => {
                let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                set_text(tree, *node, "N", line)
            }
            Change::MoveNote { node, note } => {
                if note.is_some() && r.mv(*node).is_none() {
                    return Err(ReviewError::Other("there is no move to judge here".into()));
                }
                markup::set_move_note(tree, *node, *note)
            }
            Change::PositionNote { node, note } => markup::set_position_note(tree, *node, *note),
            Change::Hotspot { node, on } => markup::set_hotspot(tree, *node, *on),
            Change::Stone { node, point, color } => {
                let before = match tree.nodes[*node].parent {
                    Some(p) => r.game_at(p)?.board().clone(),
                    None => Board::new(size).expect("supported size"),
                };
                if source == Source::Game && *node == 0 {
                    // The start of the game on the play screen stays.
                    let id = match color {
                        Some(Color::Black) => "AB",
                        Some(Color::White) => "AW",
                        None => "AE",
                    };
                    return Ok(Edit::add(0, vec![property(id, sgf::point_to_sgf(*point))]));
                }
                markup::set_stone(tree, *node, &before, *point, *color)
            }
            Change::ToMove { node, .. } if source == Source::Game && *node == 0 => {
                return Err(ReviewError::Other(
                    "the start of your game cannot change".into(),
                ));
            }
            Change::ToMove { node, color } => markup::set_to_move(tree, *node, *color),
            Change::Info { values } => {
                if values.keys().any(|k| !DETAILS.contains(&k.as_str())) {
                    return Err(ReviewError::Other("unknown game info".into()));
                }
                if let Some(k) = values.get("KM").map(|k| k.trim())
                    && !k.is_empty()
                    && !k.parse::<f32>().is_ok_and(|k| k.abs() <= 400.0)
                {
                    return Err(ReviewError::Other(format!("{k:?} is not a komi")));
                }
                Edit::Set {
                    node: 0,
                    props: values
                        .iter()
                        .map(|(id, v)| (id, v.trim()))
                        .filter(|(id, v)| tree.root().get(id).unwrap_or_default().trim() != *v)
                        .map(|(id, v)| Property {
                            id: id.clone(),
                            values: (!v.is_empty()).then(|| v.to_string()).into_iter().collect(),
                        })
                        .collect(),
                }
            }
            Change::Delete { node } => Edit::Remove { node: *node },
            Change::DeleteOthers { node } => {
                let path = tree.path_to(*node);
                let edits = path
                    .windows(2)
                    .flat_map(|w| {
                        tree.nodes[w[0]]
                            .children
                            .iter()
                            .filter(move |c| **c != w[1])
                    })
                    .map(|&node| Edit::Remove { node })
                    .collect();
                Edit::Group { edits }
            }
            Change::MakeMain { node } => Edit::Group {
                edits: tree
                    .path_to(*node)
                    .windows(2)
                    .filter(|w| tree.nodes[w[0]].children.first() != Some(&w[1]))
                    .map(|w| Edit::Reorder {
                        node: w[1],
                        index: 0,
                    })
                    .collect(),
            },
            Change::Reorder { node, index } => Edit::Reorder {
                node: *node,
                index: *index,
            },
            Change::Paste { node, text } => paste(*node, text, size)?,
            Change::Transform { .. } if source == Source::Game => {
                return Err(ReviewError::Other(
                    "the game you play cannot be turned; use \"Start here\" for a copy".into(),
                ));
            }
            Change::Transform { how } => transform(tree, size, *how),
        })
    }
}

fn property(id: &str, value: String) -> Property {
    Property {
        id: id.into(),
        values: vec![value],
    }
}

fn set_text(tree: &SgfTree, node: usize, id: &str, text: String) -> Edit {
    let props = if tree.nodes[node].get(id).unwrap_or_default() == text {
        vec![]
    } else {
        vec![Property {
            id: id.into(),
            values: (!text.is_empty()).then_some(text).into_iter().collect(),
        }]
    };
    Edit::Set { node, props }
}

/// Root properties that describe a file or a game, not a position.
const ROOT_ONLY: [&str; 8] = ["GM", "FF", "CA", "AP", "ST", "SZ", "KM", "HA"];

/// A variation as SGF text that other programs can read, too.
pub(super) fn to_text(tree: &SgfTree, node: usize) -> String {
    let mut copy = SgfTree::default();
    let root = copy.root_mut();
    root.set("GM", vec!["1".into()]);
    root.set("FF", vec!["4".into()]);
    if let Some(size) = tree.root().get("SZ") {
        root.set("SZ", vec![size.to_string()]);
    }
    let edit = Edit::Add {
        parent: 0,
        nodes: tree.copy(node),
        index: None,
    };
    copy.apply(&edit).expect("a copy fits an empty record");
    sgf::write(&[copy])
}

/// A record that starts with the position after `node`, and keeps what
/// follows it. `game` has that position.
pub(super) fn from_here(tree: &SgfTree, node: usize, game: &Game) -> SgfTree {
    /// What the position replaces.
    const POSITION: [&str; 9] = ["B", "W", "AB", "AW", "AE", "PL", "HA", "MN", "KO"];
    let mut copy = SgfTree::default();
    let root = copy.root_mut();
    let own = &tree.nodes[node].props;
    // Of the start only what describes the game, not its comment or signs.
    let about = tree.root().props.iter().filter(|p| {
        let id = p.id.as_str();
        ROOT_ONLY.contains(&id) || DETAILS.contains(&id)
    });
    for p in about.chain(own) {
        if !POSITION.contains(&p.id.as_str()) {
            root.set(&p.id, p.values.clone());
        }
    }
    for (id, color) in [("AB", Color::Black), ("AW", Color::White)] {
        let stones = game.board().points().filter(|(_, c)| *c == Some(color));
        root.set(id, stones.map(|(p, _)| sgf::point_to_sgf(p)).collect());
    }
    root.set("PL", vec![game.to_move().letter().into()]);
    for &child in &tree.nodes[node].children {
        let edit = Edit::Add {
            parent: 0,
            nodes: tree.copy(child),
            index: None,
        };
        copy.apply(&edit).expect("a copy fits an empty record");
    }
    copy
}

/// Everything after the root of the pasted record, or the root itself if it
/// holds a position.
fn paste(parent: usize, text: &str, size: u8) -> Result<Edit, ReviewError> {
    let mut tree = sgf::parse(text.as_bytes())
        .map_err(|_| ReviewError::Other("this text is not SGF".into()))?
        .swap_remove(0);
    if tree.root().get("SZ").is_some() && sgf::board_size(tree.root())? != size {
        return Err(ReviewError::Other(
            "the copied variation is for another board size".into(),
        ));
    }
    tree.root_mut()
        .props
        .retain(|p| !ROOT_ONLY.contains(&p.id.as_str()) && !DETAILS.contains(&p.id.as_str()));
    let add = |nodes: Vec<NewNode>| Edit::Add {
        parent,
        nodes,
        index: None,
    };
    if !tree.root().props.is_empty() {
        return Ok(add(tree.copy(0)));
    }
    let edits: Vec<Edit> = tree
        .root()
        .children
        .iter()
        .map(|&c| add(tree.copy(c)))
        .collect();
    if edits.is_empty() {
        return Err(ReviewError::Other("the clipboard holds no moves".into()));
    }
    Ok(Edit::Group { edits })
}
