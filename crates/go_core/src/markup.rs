//! Markup and annotations of a node: marks and labels on the board, stones
//! placed freely, judgements. Reading gives what to show; the other
//! functions turn what a user does into an [`Edit`].

use crate::edit::Edit;
use crate::sgf::{Property, SgfNode, SgfTree, point_from_sgf, point_to_sgf, points};
use crate::{Board, Color, Point};
use serde::{Deserialize, Serialize};

/// A symbol on a point. A point has at most one, or a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    Triangle,
    Square,
    Circle,
    Cross,
    /// `SL`, written by some other programs.
    Selected,
}

impl Mark {
    const ALL: [Mark; 5] = [
        Mark::Triangle,
        Mark::Square,
        Mark::Circle,
        Mark::Cross,
        Mark::Selected,
    ];

    fn id(self) -> &'static str {
        match self {
            Mark::Triangle => "TR",
            Mark::Square => "SQ",
            Mark::Circle => "CR",
            Mark::Cross => "MA",
            Mark::Selected => "SL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Marked {
    pub point: Point,
    pub mark: Mark,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub point: Point,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Link {
    pub from: Point,
    pub to: Point,
    pub arrow: bool,
}

/// Everything drawn on the board of a node.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Markup {
    pub marks: Vec<Marked>,
    pub labels: Vec<Label>,
    pub links: Vec<Link>,
    pub black_territory: Vec<Point>,
    pub white_territory: Vec<Point>,
}

/// How good a move was, in the words of SGF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MoveNote {
    VeryGood,
    Good,
    Interesting,
    Doubtful,
    Bad,
    VeryBad,
}

/// Who the position is good for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PositionNote {
    Black,
    White,
    Even,
    Unclear,
}

/// Property and value: `2` means "very"; DO and IT take none.
const MOVE_NOTES: [(MoveNote, &str, &str); 6] = [
    (MoveNote::VeryGood, "TE", "2"),
    (MoveNote::Good, "TE", "1"),
    (MoveNote::Interesting, "IT", ""),
    (MoveNote::Doubtful, "DO", ""),
    (MoveNote::VeryBad, "BM", "2"),
    (MoveNote::Bad, "BM", "1"),
];
const POSITION_NOTES: [(PositionNote, &str, &str); 4] = [
    (PositionNote::Black, "GB", "1"),
    (PositionNote::White, "GW", "1"),
    (PositionNote::Even, "DM", "1"),
    (PositionNote::Unclear, "UC", "1"),
];

/// Everything `clear` removes.
const MARKUP: [&str; 10] = ["TR", "SQ", "CR", "MA", "SL", "LB", "LN", "AR", "TB", "TW"];

/// The points of a list; broken ones are left out.
fn list(node: &SgfNode, id: &str, size: u8) -> Vec<Point> {
    node.values(id)
        .iter()
        .filter_map(|v| points(std::slice::from_ref(v), size).ok())
        .flatten()
        .collect()
}

/// `aa:text` of `LB`, or `aa:bb` of `LN` and `AR`.
fn split(v: &str, size: u8) -> Option<(Point, &str)> {
    let (p, rest) = v.split_once(':')?;
    Some((point_from_sgf(p, size).ok()??, rest))
}

pub fn read(node: &SgfNode, size: u8) -> Markup {
    let mut m = Markup {
        black_territory: list(node, "TB", size),
        white_territory: list(node, "TW", size),
        ..Markup::default()
    };
    for mark in Mark::ALL {
        for point in list(node, mark.id(), size) {
            m.marks.push(Marked { point, mark });
        }
    }
    for v in node.values("LB") {
        if let Some((point, text)) = split(v, size) {
            m.labels.push(Label {
                point,
                text: text.into(),
            });
        }
    }
    for (id, arrow) in [("LN", false), ("AR", true)] {
        for v in node.values(id) {
            if let Some((from, to)) = split(v, size)
                && let Ok(Some(to)) = point_from_sgf(to, size)
            {
                m.links.push(Link { from, to, arrow });
            }
        }
    }
    m
}

pub fn move_note(node: &SgfNode) -> Option<MoveNote> {
    note(node, &MOVE_NOTES)
}

pub fn position_note(node: &SgfNode) -> Option<PositionNote> {
    note(node, &POSITION_NOTES)
}

/// Marked as an important position.
pub fn is_hotspot(node: &SgfNode) -> bool {
    has(node, "HO")
}

fn has(node: &SgfNode, id: &str) -> bool {
    !node.values(id).is_empty()
}

fn note<T: Copy>(node: &SgfNode, all: &[(T, &str, &str)]) -> Option<T> {
    all.iter()
        .find(|(_, id, value)| has(node, id) && (*value != "2" || node.get(id) == Some("2")))
        .map(|(n, ..)| *n)
}

/// Collects the properties of an edit, leaving out what stays the same.
struct Change<'a> {
    node: &'a SgfNode,
    id: usize,
    props: Vec<Property>,
}

impl<'a> Change<'a> {
    fn new(tree: &'a SgfTree, id: usize) -> Self {
        Change {
            node: &tree.nodes[id],
            id,
            props: Vec::new(),
        }
    }

    fn set(&mut self, id: &str, values: Vec<String>) {
        if self.node.values(id) != values {
            self.props.push(Property {
                id: id.into(),
                values,
            });
        }
    }

    fn done(self) -> Edit {
        Edit::Set {
            node: self.id,
            props: self.props,
        }
    }
}

fn write_points(ps: impl IntoIterator<Item = Point>) -> Vec<String> {
    ps.into_iter().map(point_to_sgf).collect()
}

/// Removes every symbol and label on `p`, except the property `keep`.
fn wipe(c: &mut Change, size: u8, p: Point, keep: &str) {
    for mark in Mark::ALL {
        let id = mark.id();
        let old = list(c.node, id, size);
        if id != keep && old.contains(&p) {
            c.set(id, write_points(old.into_iter().filter(|q| *q != p)));
        }
    }
    if keep != "LB" {
        let kept = other_labels(c.node, size, p);
        if kept.len() != c.node.values("LB").len() {
            c.set("LB", kept);
        }
    }
}

fn other_labels(node: &SgfNode, size: u8, p: Point) -> Vec<String> {
    node.values("LB")
        .iter()
        .filter(|v| split(v, size).is_none_or(|(q, _)| q != p))
        .cloned()
        .collect()
}

/// Puts `mark` on a point, or takes it away if it is there already.
pub fn toggle_mark(tree: &SgfTree, node: usize, size: u8, p: Point, mark: Mark) -> Edit {
    let mut c = Change::new(tree, node);
    let mut ps = list(c.node, mark.id(), size);
    let before = ps.len();
    ps.retain(|q| *q != p);
    if ps.len() == before {
        ps.push(p);
        wipe(&mut c, size, p, mark.id());
    }
    c.set(mark.id(), write_points(ps));
    c.done()
}

/// Labels a point. No text removes the label.
pub fn set_label(tree: &SgfTree, node: usize, size: u8, p: Point, text: &str) -> Edit {
    let mut c = Change::new(tree, node);
    let mut labels = other_labels(c.node, size, p);
    // SGF: a label is one line.
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        labels.push(format!("{}:{text}", point_to_sgf(p)));
        wipe(&mut c, size, p, "LB");
    }
    c.set("LB", labels);
    c.done()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Sequence {
    Letters,
    Numbers,
}

/// Puts the next free letter or number on a point, or takes away a label
/// that is there.
pub fn toggle_sequence(tree: &SgfTree, node: usize, size: u8, p: Point, kind: Sequence) -> Edit {
    let labels = read(&tree.nodes[node], size).labels;
    if labels.iter().any(|l| l.point == p) {
        return set_label(tree, node, size, p, "");
    }
    let free = |t: &String| labels.iter().all(|l| l.text != *t);
    let next = match kind {
        Sequence::Letters => ('A'..='Z')
            .chain('a'..='z')
            .map(String::from)
            .find(free)
            .unwrap_or_else(|| "?".into()),
        Sequence::Numbers => (1..=labels.len() + 1)
            .map(|n| n.to_string())
            .find(free)
            .unwrap_or_default(),
    };
    set_label(tree, node, size, p, &next)
}

/// Draws a line or an arrow, or removes the one that is there.
pub fn toggle_link(tree: &SgfTree, node: usize, size: u8, link: Link) -> Edit {
    let mut c = Change::new(tree, node);
    let Link { from, to, arrow } = link;
    let same = |v: &String| {
        let ends = split(v, size).and_then(|(a, b)| Some((a, point_from_sgf(b, size).ok()??)));
        ends == Some((from, to)) || (!arrow && ends == Some((to, from)))
    };
    let id = if arrow { "AR" } else { "LN" };
    let mut links = c.node.values(id).to_vec();
    let before = links.len();
    links.retain(|v| !same(v));
    if links.len() == before && from != to {
        links.push(format!("{}:{}", point_to_sgf(from), point_to_sgf(to)));
    }
    c.set(id, links);
    c.done()
}

/// Removes everything drawn on the board.
pub fn clear(tree: &SgfTree, node: usize) -> Edit {
    let mut c = Change::new(tree, node);
    for id in MARKUP {
        c.set(id, vec![]);
    }
    c.done()
}

pub fn set_move_note(tree: &SgfTree, node: usize, note: Option<MoveNote>) -> Edit {
    set_note(tree, node, note, &MOVE_NOTES)
}

pub fn set_position_note(tree: &SgfTree, node: usize, note: Option<PositionNote>) -> Edit {
    set_note(tree, node, note, &POSITION_NOTES)
}

fn set_note<T: Copy + PartialEq>(
    tree: &SgfTree,
    node: usize,
    to: Option<T>,
    all: &[(T, &str, &str)],
) -> Edit {
    let mut c = Change::new(tree, node);
    if note(c.node, all) == to {
        return c.done();
    }
    let new = all.iter().find(|(n, ..)| Some(*n) == to);
    for (_, id, _) in all {
        match new {
            Some((_, new_id, value)) if new_id == id => {
                if c.props.iter().all(|p| p.id != *id) {
                    c.set(id, vec![value.to_string()]);
                }
            }
            _ => c.set(id, vec![]),
        }
    }
    c.done()
}

pub fn set_hotspot(tree: &SgfTree, node: usize, on: bool) -> Edit {
    let mut c = Change::new(tree, node);
    if on != has(c.node, "HO") {
        c.set("HO", if on { vec!["1".into()] } else { vec![] });
    }
    c.done()
}

/// The stones a node places and removes, in the order SGF defines.
pub fn placed(node: &SgfNode, size: u8) -> Vec<(Point, Option<Color>)> {
    [
        ("AB", Some(Color::Black)),
        ("AW", Some(Color::White)),
        ("AE", None),
    ]
    .into_iter()
    .flat_map(|(id, c)| list(node, id, size).into_iter().map(move |p| (p, c)))
    .collect()
}

/// `PL`: who moves next.
pub fn to_move(node: &SgfNode) -> Option<Color> {
    match node.get("PL")?.trim() {
        "B" | "b" | "1" | "black" => Some(Color::Black),
        "W" | "w" | "2" | "white" => Some(Color::White),
        _ => None,
    }
}

/// Whether the node is a move. SGF does not allow free stones there.
fn is_move(node: &SgfNode) -> bool {
    has(node, "B") || has(node, "W")
}

/// Places or removes a stone freely. `before` is the board in front of the
/// node. After a move the stone starts a new variation, because SGF does not
/// mix the two.
pub fn set_stone(
    tree: &SgfTree,
    node: usize,
    before: &Board,
    p: Point,
    stone: Option<Color>,
) -> Edit {
    let id_of = |c| match c {
        Some(Color::Black) => "AB",
        Some(Color::White) => "AW",
        None => "AE",
    };
    if is_move(&tree.nodes[node]) {
        return Edit::add(
            node,
            vec![Property {
                id: id_of(stone).into(),
                values: write_points([p]),
            }],
        );
    }
    let mut c = Change::new(tree, node);
    let size = before.size();
    for color in [Some(Color::Black), Some(Color::White), None] {
        let mut ps = list(c.node, id_of(color), size);
        ps.retain(|q| *q != p);
        if color == stone && before.get(p) != stone {
            ps.push(p);
        }
        c.set(id_of(color), write_points(ps));
    }
    c.done()
}

/// Sets who moves next, after a move in a new variation.
pub fn set_to_move(tree: &SgfTree, node: usize, color: Color) -> Edit {
    let values = vec![color.letter().to_string()];
    if is_move(&tree.nodes[node]) {
        return Edit::add(
            node,
            vec![Property {
                id: "PL".into(),
                values,
            }],
        );
    }
    Edit::set(node, "PL", values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sgf::parse;

    fn tree(s: &str) -> SgfTree {
        parse(s.as_bytes()).unwrap().remove(0)
    }

    fn p(x: u8, y: u8) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn reads_markup_and_skips_broken_values() {
        let t = tree(
            "(;SZ[9]TR[aa][bb:cc][zz]CR[dd]LB[ee:A][ff:x:y][bad]LN[aa:bb]AR[cc:dd][cc]TB[ii]DO[]GW[2]HO[1])",
        );
        let n = t.root();
        let m = read(n, 9);
        let of = |k| m.marks.iter().filter(|x| x.mark == k).count();
        assert_eq!(of(Mark::Triangle), 5, "one point and a 2x2 list");
        assert_eq!(of(Mark::Circle), 1);
        assert_eq!(m.labels[1].text, "x:y");
        assert_eq!(m.labels.len(), 2);
        assert_eq!(m.links.len(), 2);
        assert!(m.links[1].arrow);
        assert_eq!(m.black_territory, [p(8, 8)]);
        assert_eq!(move_note(n), Some(MoveNote::Doubtful));
        assert_eq!(position_note(n), Some(PositionNote::White));
        assert!(is_hotspot(n));
    }

    #[test]
    fn a_point_has_one_mark_or_label() {
        let mut t = tree("(;SZ[9]TR[aa:ba])");
        t.apply(&toggle_mark(&t, 0, 9, p(0, 0), Mark::Circle))
            .unwrap();
        assert_eq!(t.root().values("TR"), ["ba"]);
        assert_eq!(t.root().values("CR"), ["aa"]);
        t.apply(&set_label(&t, 0, 9, p(0, 0), " two \n words "))
            .unwrap();
        assert!(t.root().values("CR").is_empty());
        assert_eq!(t.root().values("LB"), ["aa:two words"]);
        t.apply(&toggle_mark(&t, 0, 9, p(0, 0), Mark::Cross))
            .unwrap();
        assert!(t.root().values("LB").is_empty());
        t.apply(&toggle_mark(&t, 0, 9, p(0, 0), Mark::Cross))
            .unwrap();
        assert!(t.root().values("MA").is_empty(), "a second click removes");
        t.apply(&clear(&t, 0)).unwrap();
        assert_eq!(read(t.root(), 9), Markup::default());
    }

    #[test]
    fn letters_and_numbers_fill_gaps() {
        let mut t = tree("(;SZ[9]LB[aa:A][ba:C][ca:1])");
        for (x, kind, want) in [
            (3, Sequence::Letters, "da:B"),
            (4, Sequence::Letters, "ea:D"),
            (5, Sequence::Numbers, "fa:2"),
        ] {
            t.apply(&toggle_sequence(&t, 0, 9, p(x, 0), kind)).unwrap();
            assert_eq!(t.root().values("LB").last().unwrap(), want);
        }
        t.apply(&toggle_sequence(&t, 0, 9, p(0, 0), Sequence::Numbers))
            .unwrap();
        assert_eq!(t.root().values("LB").len(), 5, "removed");
    }

    #[test]
    fn lines_have_no_direction_and_arrows_do() {
        let mut t = tree("(;SZ[9])");
        let link = |arrow, back| Link {
            from: p(0, back),
            to: p(0, 1 - back),
            arrow,
        };
        for l in [link(false, 0), link(true, 0), link(true, 1)] {
            t.apply(&toggle_link(&t, 0, 9, l)).unwrap();
        }
        assert_eq!(read(t.root(), 9).links.len(), 3);
        t.apply(&toggle_link(&t, 0, 9, link(false, 1))).unwrap();
        assert!(t.root().values("LN").is_empty());
        assert_eq!(t.root().values("AR").len(), 2);
    }

    #[test]
    fn notes_replace_each_other() {
        let mut t = tree("(;SZ[9]TE[2])");
        let same = set_move_note(&t, 0, Some(MoveNote::VeryGood));
        assert_eq!(
            same,
            Edit::Set {
                node: 0,
                props: vec![]
            }
        );
        for (note, id, value) in [
            (MoveNote::Good, "TE", "1"),
            (MoveNote::VeryGood, "TE", "2"),
            (MoveNote::VeryBad, "BM", "2"),
            (MoveNote::Bad, "BM", "1"),
        ] {
            t.apply(&set_move_note(&t, 0, Some(note))).unwrap();
            assert_eq!(move_note(t.root()), Some(note));
            assert_eq!(t.root().values(id), [value]);
        }
        assert!(t.root().values("TE").is_empty());
        t.apply(&set_move_note(&t, 0, Some(MoveNote::Interesting)))
            .unwrap();
        assert_eq!(move_note(t.root()), Some(MoveNote::Interesting));
        t.apply(&set_position_note(&t, 0, Some(PositionNote::Even)))
            .unwrap();
        t.apply(&set_move_note(&t, 0, None)).unwrap();
        assert_eq!(move_note(t.root()), None);
        assert_eq!(position_note(t.root()), Some(PositionNote::Even));
        t.apply(&set_hotspot(&t, 0, true)).unwrap();
        assert!(is_hotspot(t.root()));
    }

    #[test]
    fn free_stones_change_a_setup_or_start_a_variation() {
        let mut t = tree("(;SZ[9]AB[aa:ba];W[cc])");
        let empty = Board::new(9).unwrap();
        // The root is a setup: changed in place.
        t.apply(&set_stone(&t, 0, &empty, p(0, 0), None)).unwrap();
        assert_eq!(t.root().values("AB"), ["ba"]);
        assert!(t.root().values("AE").is_empty(), "nothing to remove there");
        t.apply(&set_stone(&t, 0, &empty, p(1, 0), Some(Color::White)))
            .unwrap();
        assert!(t.root().values("AB").is_empty());
        assert_eq!(t.root().values("AW"), ["ba"]);
        // After a move: a new node.
        let mut board = empty.clone();
        board.set(p(1, 0), Some(Color::White));
        t.apply(&set_stone(&t, 1, &board, p(4, 4), Some(Color::Black)))
            .unwrap();
        assert_eq!(t.nodes[1].children, [2]);
        // There, a stone from before is removed, and comes back.
        t.apply(&set_stone(&t, 2, &board, p(1, 0), None)).unwrap();
        assert_eq!(t.nodes[2].values("AE"), ["ba"]);
        t.apply(&set_stone(&t, 2, &board, p(1, 0), Some(Color::White)))
            .unwrap();
        assert!(t.nodes[2].values("AE").is_empty());
        assert!(t.nodes[2].values("AW").is_empty());
        assert_eq!(placed(&t.nodes[2], 9), [(p(4, 4), Some(Color::Black))]);
        t.apply(&set_to_move(&t, 2, Color::White)).unwrap();
        assert_eq!(to_move(&t.nodes[2]), Some(Color::White));
    }
}
