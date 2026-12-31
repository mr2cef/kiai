//! Turning, mirroring and swapping the colours of a whole record.

use crate::edit::Edit;
use crate::sgf::{Property, SgfNode, SgfTree, point_from_sgf, point_to_sgf, points, setup};
use crate::{Color, Point};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Transform {
    TurnRight,
    TurnLeft,
    /// Left and right change places.
    MirrorSides,
    /// Top and bottom change places.
    MirrorTop,
    SwapColors,
}

/// Properties whose values are single points or rectangles of points.
const POINTS: [&str; 13] = [
    "AB", "AW", "AE", "TR", "SQ", "CR", "MA", "SL", "TB", "TW", "DD", "VW", "KO",
];
/// Properties that belong to one player, and the same for the other.
const PAIRS: [(&str, &str); 10] = [
    ("B", "W"),
    ("AB", "AW"),
    ("TB", "TW"),
    ("GB", "GW"),
    ("BL", "WL"),
    ("OB", "OW"),
    ("PB", "PW"),
    ("BR", "WR"),
    ("BT", "WT"),
    ("BS", "WS"),
];

impl Transform {
    fn point(self, p: Point, size: u8) -> Point {
        let last = size - 1;
        match self {
            Transform::TurnRight => Point::new(last - p.y, p.x),
            Transform::TurnLeft => Point::new(p.y, last - p.x),
            Transform::MirrorSides => Point::new(last - p.x, p.y),
            Transform::MirrorTop => Point::new(p.x, last - p.y),
            Transform::SwapColors => p,
        }
    }

    /// One point; a pass or something broken stays as it is.
    fn value(self, v: &str, size: u8) -> String {
        match point_from_sgf(v, size) {
            Ok(Some(p)) => point_to_sgf(self.point(p, size)),
            _ => v.into(),
        }
    }
}

/// The edit that changes every position of the record.
pub fn transform(tree: &SgfTree, size: u8, t: Transform) -> Edit {
    let edits = tree
        .subtree(0)
        .into_iter()
        .map(|node| Edit::Set {
            node,
            props: match t {
                Transform::SwapColors => swapped(&tree.nodes[node], node == 0, size),
                _ => moved(&tree.nodes[node], size, t),
            },
        })
        .filter(|e| !e.is_empty())
        .collect();
    Edit::Group { edits }
}

fn moved(node: &SgfNode, size: u8, t: Transform) -> Vec<Property> {
    node.props
        .iter()
        .filter_map(|p| {
            let one = |v: &String| t.value(v, size);
            let values: Vec<String> = match p.id.as_str() {
                "B" | "W" => p.values.iter().map(one).collect(),
                id if POINTS.contains(&id) => p
                    .values
                    .iter()
                    .flat_map(|v| match points(std::slice::from_ref(v), size) {
                        // An empty list has a meaning, e.g. for DD.
                        Ok(ps) if !ps.is_empty() => ps
                            .into_iter()
                            .map(|q| point_to_sgf(t.point(q, size)))
                            .collect(),
                        _ => vec![v.clone()],
                    })
                    .collect(),
                "LB" => p
                    .values
                    .iter()
                    .map(|v| match v.split_once(':') {
                        Some((at, text)) => format!("{}:{text}", t.value(at, size)),
                        None => v.clone(),
                    })
                    .collect(),
                "LN" | "AR" => p
                    .values
                    .iter()
                    .map(|v| match v.split_once(':') {
                        Some((a, b)) => format!("{}:{}", t.value(a, size), t.value(b, size)),
                        None => v.clone(),
                    })
                    .collect(),
                _ => return None,
            };
            (values != p.values).then(|| Property {
                id: p.id.clone(),
                values,
            })
        })
        .collect()
}

fn swapped(node: &SgfNode, root: bool, size: u8) -> Vec<Property> {
    let mut props = Vec::new();
    let mut set = |id: &str, values: Vec<String>| {
        if node.values(id) != values {
            props.push(Property {
                id: id.into(),
                values,
            });
        }
    };
    for (a, b) in PAIRS {
        set(a, node.values(b).to_vec());
        set(b, node.values(a).to_vec());
    }
    // Numbers that count for one side: komi and the value of a position.
    for id in ["KM", "V"] {
        if let Some(n) = node.get(id).and_then(|v| v.trim().parse::<f32>().ok())
            && n != 0.0
        {
            set(id, vec![(-n).to_string()]);
        }
    }
    // SGF knows a handicap for Black only; the stones are there anyway.
    set("HA", vec![]);
    if let Some(result) = node.get("RE") {
        let other = match result.split_at_checked(1) {
            Some(("B", rest)) if rest.starts_with('+') => format!("W{rest}"),
            Some(("W", rest)) if rest.starts_with('+') => format!("B{rest}"),
            _ => result.into(),
        };
        set("RE", vec![other]);
    }
    let first = match crate::markup::to_move(node) {
        // Without PL the stones decide, or it is Black: now say who.
        None if root => setup(node, size).ok().map(|s| s.first),
        c => c,
    };
    if let Some(c) = first {
        set("PL", vec![Color::opponent(c).letter().to_string()]);
    }
    props
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sgf::{node_move, parse};
    use Transform::*;

    const RECORD: &str = "(;SZ[9]KM[6.5]RE[B+2.5]PB[Anna]PW[Ben]AB[aa:ba]AW[ii]LB[ab:x:y]\
        ;W[ca]TR[ca][zz]AR[aa:ib]C[left top](;B[])(;B[ai]GB[1];W[tt]))";

    fn record() -> SgfTree {
        parse(RECORD.as_bytes()).unwrap().remove(0)
    }

    fn after(t: Transform) -> SgfTree {
        let mut tree = record();
        let edit = transform(&tree, 9, t);
        tree.apply(&edit).unwrap();
        tree
    }

    #[test]
    fn turning_moves_everything_on_the_board() {
        let t = after(TurnRight);
        assert_eq!(
            t.root().values("AB"),
            ["ia", "ib"],
            "a rectangle is spelled out"
        );
        assert_eq!(t.root().values("AW"), ["ai"]);
        assert_eq!(t.root().values("LB"), ["ha:x:y"]);
        assert_eq!(t.nodes[1].get("W"), Some("ic"));
        assert_eq!(t.nodes[1].values("TR"), ["ic", "zz"], "broken values stay");
        assert_eq!(t.nodes[1].values("AR"), ["ia:hi"]);
        assert_eq!(t.nodes[1].get("C"), Some("left top"));
        assert_eq!(t.nodes[2].get("B"), Some(""), "a pass stays a pass");
        assert_eq!(t.nodes[4].get("W"), Some("tt"));
        assert_eq!(after(MirrorSides).nodes[1].get("W"), Some("ga"));
        assert_eq!(after(MirrorTop).nodes[1].get("W"), Some("ci"));
    }

    #[test]
    fn opposite_turns_and_undo_bring_the_record_back() {
        for (there, back) in [
            (TurnRight, TurnLeft),
            (MirrorSides, MirrorSides),
            (MirrorTop, MirrorTop),
        ] {
            let mut t = after(there);
            let undo = transform(&t, 9, back);
            t.apply(&undo).unwrap();
            let moves = |t: &SgfTree| -> Vec<_> {
                t.nodes.iter().map(|n| node_move(n, 9).unwrap()).collect()
            };
            assert_eq!(moves(&t), moves(&record()));
        }
        for t in [TurnRight, SwapColors] {
            let mut tree = record();
            let edit = transform(&tree, 9, t);
            let undo = tree.apply(&edit).unwrap();
            tree.apply(&undo).unwrap();
            let values = |t: &SgfTree| -> Vec<_> {
                let ids = ["B", "W", "AB", "AW", "KM", "PL", "RE", "PB", "LB"];
                t.nodes
                    .iter()
                    .flat_map(|n| ids.map(|id| n.values(id).to_vec()))
                    .collect()
            };
            assert_eq!(values(&tree), values(&record()));
        }
    }

    #[test]
    fn swapping_colours_keeps_the_meaning() {
        let t = after(SwapColors);
        let r = t.root();
        assert_eq!((r.get("PB"), r.get("PW")), (Some("Ben"), Some("Anna")));
        assert_eq!((r.get("KM"), r.get("RE")), (Some("-6.5"), Some("W+2.5")));
        assert_eq!((r.get("AB"), r.get("AW")), (Some("ii"), Some("aa:ba")));
        assert_eq!(r.get("PL"), Some("W"), "Black was first by default");
        assert_eq!(t.nodes[1].get("B"), Some("ca"));
        assert_eq!(t.nodes[1].get("W"), None);
        assert_eq!(t.nodes[2].get("W"), Some(""), "a pass has an empty value");
        assert_eq!(t.nodes[3].get("GW"), Some("1"));
    }

    #[test]
    fn white_first_with_a_handicap_becomes_black_first() {
        let mut t = parse(b"(;SZ[9]HA[2]AB[cc][gg];W[ee])").unwrap().remove(0);
        let edit = transform(&t, 9, SwapColors);
        t.apply(&edit).unwrap();
        assert_eq!(setup(t.root(), 9).unwrap().first, Color::Black);
        assert_eq!(t.root().get("HA"), None);
    }
}
