//! SGF (FF[4]) reading and writing.
//!
//! Two layers:
//! - **Generic:** [`parse`] turns a file into a collection of [`SgfTree`]s
//!   (one per game), each an arena of [`SgfNode`]s with their properties.
//!   Variations are kept: a node's first child is the main line. All
//!   properties are kept, including unknown and private ones, so a file
//!   survives a load/save round trip. [`write`] turns trees back into text.
//! - **Go:** coordinates ([`point_from_sgf`], [`point_to_sgf`]), passes
//!   (`B[]`, and `B[tt]` on boards up to 19×19), compressed point lists
//!   (`AB[dd:ff]`), game info and setup stones / handicap.
//!
//! Text encoding: a file is read in the encoding its `CA` names. Without
//! one, it is UTF-8 when it is valid UTF-8, otherwise ISO-8859-1, the FF[4]
//! default. Files are always written as UTF-8, and `CA` says so.

use crate::{Color, Move, Point, Setup};
use encoding_rs::{Encoding, UTF_8, WINDOWS_1252};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SgfError {
    #[error("not an SGF file: {0}")]
    Syntax(String),
    #[error("the file contains no game")]
    Empty,
    #[error("unsupported board size {0}")]
    Size(String),
    #[error("invalid point {0:?}")]
    Point(String),
}

/// One property, e.g. `AB[dd][pp]`. Values are stored unescaped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Property {
    pub id: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SgfNode {
    pub props: Vec<Property>,
    pub parent: Option<usize>,
    /// The first child is the main line, the rest are variations.
    pub children: Vec<usize>,
}

impl SgfNode {
    /// First value of property `id`.
    pub fn get(&self, id: &str) -> Option<&str> {
        self.values(id).first().map(String::as_str)
    }

    /// All values of property `id` (empty if absent).
    pub fn values(&self, id: &str) -> &[String] {
        self.props
            .iter()
            .find(|p| p.id == id)
            .map_or(&[], |p| p.values.as_slice())
    }

    /// Sets (replaces) property `id`; an empty list removes it.
    pub fn set(&mut self, id: &str, values: Vec<String>) {
        let at = self.props.iter().position(|p| p.id == id);
        match at {
            Some(i) if values.is_empty() => drop(self.props.remove(i)),
            Some(i) => self.props[i].values = values,
            None if values.is_empty() => {}
            None => self.props.push(Property {
                id: id.to_string(),
                values,
            }),
        }
    }
}

/// One game: nodes in an arena, node 0 is the root.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SgfTree {
    pub nodes: Vec<SgfNode>,
}

impl Default for SgfTree {
    fn default() -> Self {
        SgfTree {
            nodes: vec![SgfNode::default()],
        }
    }
}

impl SgfTree {
    pub fn root(&self) -> &SgfNode {
        &self.nodes[0]
    }

    pub fn root_mut(&mut self) -> &mut SgfNode {
        &mut self.nodes[0]
    }

    /// Adds a child of `parent` (as the last variation) and returns its id.
    pub fn add_child(&mut self, parent: usize, props: Vec<Property>) -> usize {
        let id = self.nodes.len();
        self.nodes.push(SgfNode {
            props,
            parent: Some(parent),
            children: Vec::new(),
        });
        self.nodes[parent].children.push(id);
        id
    }

    /// Node ids of the main line, root first.
    pub fn main_line(&self) -> Vec<usize> {
        let mut line = vec![0];
        while let Some(&c) = self.nodes[*line.last().expect("non-empty")]
            .children
            .first()
        {
            line.push(c);
        }
        line
    }

    /// Node ids from the root down to `id`.
    pub fn path_to(&self, id: usize) -> Vec<usize> {
        let mut path = vec![id];
        while let Some(p) = self.nodes[*path.last().expect("non-empty")].parent {
            path.push(p);
        }
        path.reverse();
        path
    }
}

// ---------------------------------------------------------------- parsing

/// Decodes the bytes of an SGF file (see the module docs for the rules).
pub fn decode(bytes: &[u8]) -> String {
    let declared = charset(bytes).and_then(|c| Encoding::for_label(c.as_bytes()));
    let text = match (declared, std::str::from_utf8(bytes)) {
        // Programs that write another encoding than they declare mostly
        // write UTF-8; the declared one must at least fit the bytes.
        (Some(e), utf8) if e != UTF_8 => match e.decode_without_bom_handling(bytes) {
            (_, true) if utf8.is_ok() => utf8.unwrap_or_default().into(),
            (text, _) => text,
        },
        (_, Ok(utf8)) => utf8.into(),
        _ => WINDOWS_1252.decode_without_bom_handling(bytes).0,
    };
    text.trim_start_matches('\u{feff}').to_string()
}

/// The value of the first `CA[...]` in the file, read as ASCII.
fn charset(bytes: &[u8]) -> Option<String> {
    let at = bytes.windows(3).position(|w| w == b"CA[")?;
    let rest = &bytes[at + 3..];
    let end = rest.iter().position(|&b| b == b']')?;
    Some(String::from_utf8_lossy(&rest[..end]).trim().to_string())
}

/// Parses all games in an SGF file.
pub fn parse(bytes: &[u8]) -> Result<Vec<SgfTree>, SgfError> {
    let text = decode(bytes);
    let mut p = Parser {
        chars: text.chars().collect(),
        pos: 0,
    };
    let mut games = Vec::new();
    loop {
        p.skip_ws();
        match p.peek() {
            None => break,
            Some('(') => games.push(p.game_tree()?),
            // Text outside game trees (e.g. a mail header) is allowed noise.
            Some(_) => p.pos += 1,
        }
    }
    if games.is_empty() {
        return Err(SgfError::Empty);
    }
    Ok(games)
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += 1;
        }
    }

    fn err(&self, what: &str) -> SgfError {
        SgfError::Syntax(format!("{what} at character {}", self.pos))
    }

    /// Parses one `( ... )` game tree into a new [`SgfTree`]. Iterative, so
    /// long games and deep variation trees cannot overflow the stack.
    fn game_tree(&mut self) -> Result<SgfTree, SgfError> {
        let mut tree = SgfTree { nodes: Vec::new() };
        // For each open "(": the node new nodes attach to when it was opened.
        let mut stack: Vec<Option<usize>> = Vec::new();
        let mut current: Option<usize> = None;
        loop {
            self.skip_ws();
            match self.peek() {
                Some('(') => {
                    self.pos += 1;
                    stack.push(current);
                }
                Some(')') => {
                    self.pos += 1;
                    current = stack.pop().ok_or_else(|| self.err("unbalanced ')'"))?;
                    if stack.is_empty() {
                        break;
                    }
                }
                Some(';') => {
                    self.pos += 1;
                    let props = self.properties()?;
                    let id = tree.nodes.len();
                    if id > 0 && current.is_none() {
                        return Err(self.err("a second root node"));
                    }
                    tree.nodes.push(SgfNode {
                        props,
                        parent: current,
                        children: Vec::new(),
                    });
                    if let Some(parent) = current {
                        tree.nodes[parent].children.push(id);
                    }
                    current = Some(id);
                }
                Some(_) => return Err(self.err("unexpected character")),
                None => return Err(self.err("missing ')'")),
            }
        }
        if tree.nodes.is_empty() {
            return Err(SgfError::Empty);
        }
        Ok(tree)
    }

    fn properties(&mut self) -> Result<Vec<Property>, SgfError> {
        let mut props: Vec<Property> = Vec::new();
        loop {
            self.skip_ws();
            let start = self.pos;
            let mut id = String::new();
            // FF[3] allowed lowercase letters inside identifiers
            // ("AddBlack" for AB); only the uppercase ones count.
            while let Some(c) = self.peek().filter(char::is_ascii_alphabetic) {
                if c.is_ascii_uppercase() {
                    id.push(c);
                }
                self.pos += 1;
            }
            if self.pos == start {
                return Ok(props);
            }
            let mut values = Vec::new();
            loop {
                self.skip_ws();
                if self.peek() != Some('[') {
                    break;
                }
                self.pos += 1;
                values.push(self.value()?);
            }
            if values.is_empty() {
                return Err(self.err("property without value"));
            }
            if id.is_empty() {
                continue;
            }
            // Duplicate identifiers are an error in FF[4]; be lenient and merge.
            match props.iter_mut().find(|p| p.id == id) {
                Some(p) => p.values.extend(values),
                None => props.push(Property { id, values }),
            }
        }
    }

    /// Reads a value up to the closing `]`, resolving escapes and soft line
    /// breaks, and normalizing line endings to `\n`.
    fn value(&mut self) -> Result<String, SgfError> {
        let mut v = String::new();
        loop {
            let c = self.peek().ok_or_else(|| self.err("unterminated value"))?;
            self.pos += 1;
            match c {
                ']' => return Ok(v),
                '\\' => {
                    let next = self.peek().ok_or_else(|| self.err("unterminated value"))?;
                    self.pos += 1;
                    match next {
                        // Soft line break: removed (with \r\n or \n\r pairs).
                        '\n' | '\r' => {
                            if let Some(n2 @ ('\n' | '\r')) = self.peek()
                                && n2 != next
                            {
                                self.pos += 1;
                            }
                        }
                        other => v.push(other),
                    }
                }
                '\r' => {
                    if self.peek() == Some('\n') {
                        self.pos += 1;
                    }
                    v.push('\n');
                }
                '\n' => {
                    if self.peek() == Some('\r') {
                        self.pos += 1;
                    }
                    v.push('\n');
                }
                other => v.push(other),
            }
        }
    }
}

// ---------------------------------------------------------------- writing

fn escape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    for c in v.chars() {
        if c == ']' || c == '\\' {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn write_node(out: &mut String, node: &SgfNode) {
    out.push(';');
    for p in &node.props {
        out.push_str(&p.id);
        for v in &p.values {
            out.push('[');
            out.push_str(&escape(v));
            out.push(']');
        }
    }
}

/// Writes the subtree starting at `id`: the node, then its single-child
/// chain on the same level, then one `(...)` per variation.
fn write_tree(out: &mut String, tree: &SgfTree, id: usize) {
    out.push('(');
    let mut cur = id;
    loop {
        write_node(out, &tree.nodes[cur]);
        out.push('\n');
        match tree.nodes[cur].children.as_slice() {
            [] => break,
            [only] => cur = *only,
            many => {
                for &c in many {
                    write_tree(out, tree, c);
                }
                break;
            }
        }
    }
    out.push_str(")\n");
}

/// Writes a collection of games as SGF text, to be stored as UTF-8.
pub fn write(games: &[SgfTree]) -> String {
    let mut out = String::new();
    for g in games {
        let mut g = g.clone();
        // The text is UTF-8 now, whatever the file was read as.
        let root = g.root_mut();
        match root.props.iter_mut().find(|p| p.id == "CA") {
            Some(ca) => ca.values = vec!["UTF-8".into()],
            None => root.set("CA", vec!["UTF-8".into()]),
        }
        write_tree(&mut out, &g, 0);
    }
    out
}

// ---------------------------------------------------------------- Go layer

/// Board size from `SZ` (default 19). Rectangular boards are not supported.
pub fn board_size(root: &SgfNode) -> Result<u8, SgfError> {
    let sz = root.get("SZ").unwrap_or("19").trim();
    let n: u8 = match sz.split_once(':') {
        Some((a, b)) if a.trim() == b.trim() => a.trim().parse(),
        Some(_) => return Err(SgfError::Size(sz.to_string())),
        None => sz.parse(),
    }
    .map_err(|_| SgfError::Size(sz.to_string()))?;
    if crate::is_supported_size(n) {
        Ok(n)
    } else {
        Err(SgfError::Size(sz.to_string()))
    }
}

fn coord(c: char) -> Option<u8> {
    match c {
        'a'..='z' => Some(c as u8 - b'a'),
        'A'..='Z' => Some(c as u8 - b'A' + 26),
        _ => None,
    }
}

/// `"dd"` → point; `""` or (on boards up to 19×19) `"tt"` → `None` (pass).
pub fn point_from_sgf(v: &str, size: u8) -> Result<Option<Point>, SgfError> {
    let v = v.trim();
    if v.is_empty() || (v == "tt" && size <= 19) {
        return Ok(None);
    }
    let bad = || SgfError::Point(v.to_string());
    let mut cs = v.chars();
    let (x, y) = match (cs.next(), cs.next(), cs.next()) {
        (Some(a), Some(b), None) => (coord(a).ok_or_else(bad)?, coord(b).ok_or_else(bad)?),
        _ => return Err(bad()),
    };
    if x >= size || y >= size {
        return Err(bad());
    }
    Ok(Some(Point::new(x, y)))
}

pub fn point_to_sgf(p: Point) -> String {
    let c = |n: u8| char::from(if n < 26 { b'a' + n } else { b'A' + n - 26 });
    format!("{}{}", c(p.x), c(p.y))
}

/// Points of a list value, expanding compressed rectangles (`"dd:ff"`).
pub fn points(values: &[String], size: u8) -> Result<Vec<Point>, SgfError> {
    let mut out = Vec::new();
    for v in values {
        match v.split_once(':') {
            None => out.extend(point_from_sgf(v, size)?),
            Some((a, b)) => {
                let bad = || SgfError::Point(v.clone());
                let a = point_from_sgf(a, size)?.ok_or_else(bad)?;
                let b = point_from_sgf(b, size)?.ok_or_else(bad)?;
                for y in a.y.min(b.y)..=a.y.max(b.y) {
                    for x in a.x.min(b.x)..=a.x.max(b.x) {
                        out.push(Point::new(x, y));
                    }
                }
            }
        }
    }
    out.sort_by_key(|p| (p.y, p.x));
    out.dedup();
    Ok(out)
}

/// The move in a node (`B[..]` or `W[..]`), if any.
pub fn node_move(node: &SgfNode, size: u8) -> Result<Option<(Color, Move)>, SgfError> {
    for (id, color) in [("B", Color::Black), ("W", Color::White)] {
        if let Some(v) = node.get(id) {
            let mv = match point_from_sgf(v, size)? {
                Some(point) => Move::Play { point },
                None => Move::Pass,
            };
            return Ok(Some((color, mv)));
        }
    }
    Ok(None)
}

/// Properties for a move node.
pub fn move_props(color: Color, mv: Move) -> Vec<Property> {
    vec![Property {
        id: color.letter().to_string(),
        values: vec![match mv {
            Move::Play { point } => point_to_sgf(point),
            Move::Pass => String::new(),
        }],
    }]
}

/// Whether a node changes the position without a move (`AB`/`AW`/`AE`).
pub fn has_setup(node: &SgfNode) -> bool {
    ["AB", "AW", "AE"]
        .iter()
        .any(|id| !node.values(id).is_empty())
}

/// Setup stones and first player from the root node (`AB`, `AW`, `PL`).
/// Without `PL`, White moves first when Black has handicap stones and no
/// white stones are set (the usual handicap layout).
pub fn setup(root: &SgfNode, size: u8) -> Result<Setup, SgfError> {
    let black = points(root.values("AB"), size)?;
    let white = points(root.values("AW"), size)?;
    let first = match root.get("PL").map(str::trim) {
        Some("W" | "w") => Color::White,
        Some("B" | "b") => Color::Black,
        _ if !black.is_empty() && white.is_empty() => Color::White,
        _ => Color::Black,
    };
    Ok(Setup {
        black,
        white,
        first,
    })
}

/// Game information from the root node.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameInfo {
    pub size: u8,
    pub komi: f32,
    pub black: Option<String>,
    pub white: Option<String>,
    pub black_rank: Option<String>,
    pub white_rank: Option<String>,
    /// Raw `RE`, e.g. `"B+R"`, `"W+3.5"`.
    pub result: Option<String>,
    pub date: Option<String>,
}

impl GameInfo {
    pub fn read(root: &SgfNode) -> Result<GameInfo, SgfError> {
        let text = |id| {
            root.get(id)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from)
        };
        Ok(GameInfo {
            size: board_size(root)?,
            // Missing or broken KM: 0 is the FF[4] default.
            komi: root
                .get("KM")
                .and_then(|k| k.trim().parse().ok())
                .unwrap_or(0.0),
            black: text("PB"),
            white: text("PW"),
            black_rank: text("BR"),
            white_rank: text("WR"),
            result: text("RE"),
            date: text("DT"),
        })
    }

    /// Writes this info (and `FF`, `GM`, `CA`, `AP`) into a root node.
    pub fn write_to(&self, root: &mut SgfNode, app: &str) {
        let one = |v: &str| vec![v.to_string()];
        root.set("FF", one("4"));
        root.set("GM", one("1"));
        root.set("CA", one("UTF-8"));
        root.set("AP", one(app));
        root.set("SZ", one(&self.size.to_string()));
        root.set("KM", one(&self.komi.to_string()));
        for (id, v) in [
            ("PB", &self.black),
            ("PW", &self.white),
            ("BR", &self.black_rank),
            ("WR", &self.white_rank),
            ("RE", &self.result),
            ("DT", &self.date),
        ] {
            root.set(id, v.iter().cloned().collect());
        }
    }
}

/// Writes setup stones into a root node (`AB`, `AW`, `HA`, `PL`).
pub fn write_setup(root: &mut SgfNode, setup: &Setup) {
    let list = |ps: &[Point]| ps.iter().map(|&p| point_to_sgf(p)).collect();
    root.set("AB", list(&setup.black));
    root.set("AW", list(&setup.white));
    let handicap = if setup.white.is_empty() && setup.black.len() >= 2 {
        vec![setup.black.len().to_string()]
    } else {
        vec![]
    };
    root.set("HA", handicap);
    let pl = if setup.is_empty() && setup.first == Color::Black {
        vec![]
    } else {
        vec![setup.first.letter().to_string()]
    };
    root.set("PL", pl);
}

/// The SGF `RE` value for a game result.
pub fn result_string(r: &crate::GameResult) -> String {
    match r {
        crate::GameResult::Resign { winner } => format!("{}+R", winner.letter()),
        crate::GameResult::Score { winner: None, .. } => "0".into(),
        crate::GameResult::Score {
            winner: Some(w),
            margin,
        } => format!("{}+{margin}", w.letter()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: u8, y: u8) -> Point {
        Point::new(x, y)
    }

    #[test]
    fn parses_main_line_and_variations() {
        let t = &parse(b"(;GM[1]SZ[9];B[ee](;W[cc];B[gg])(;W[gc]))").unwrap()[0];
        assert_eq!(t.nodes.len(), 5);
        let main = t.main_line();
        assert_eq!(main.len(), 4);
        assert_eq!(t.nodes[main[2]].get("W"), Some("cc"));
        let ee = main[1];
        assert_eq!(t.nodes[ee].children.len(), 2, "two variations after B[ee]");
        let alt = t.nodes[ee].children[1];
        assert_eq!(t.nodes[alt].get("W"), Some("gc"));
        assert_eq!(t.path_to(alt), vec![0, ee, alt]);
    }

    #[test]
    fn multiple_games_and_noise_outside_trees() {
        let games = parse(b"header text\n(;SZ[9]KM[7])\n(;SZ[13])").unwrap();
        assert_eq!(games.len(), 2);
        assert_eq!(board_size(games[1].root()).unwrap(), 13);
        assert_eq!(parse(b"no game here"), Err(SgfError::Empty));
        assert!(parse(b"(;B[aa]").is_err());
    }

    #[test]
    fn escapes_soft_breaks_and_line_endings() {
        let t = &parse(b"(;CA[UTF-8]C[a \\] b \\\\ c\\\nd\r\ne]N[x\\:y])").unwrap()[0];
        assert_eq!(t.root().get("C"), Some("a ] b \\ cd\ne"));
        assert_eq!(t.root().get("N"), Some("x:y"));
        let out = write(std::slice::from_ref(t));
        assert!(out.contains(r"C[a \] b \\ cd"), "{out}");
        assert_eq!(&parse(out.as_bytes()).unwrap()[0], t, "round trip");
    }

    #[test]
    fn unknown_props_and_lowercase_ff3_identifiers() {
        let t = &parse(b"(;KTV[2]XYZ[a][b]AddBlack[aa];B[bb]KT[blob])").unwrap()[0];
        assert_eq!(t.root().values("XYZ"), ["a", "b"]);
        assert_eq!(t.root().get("AB"), Some("aa"), "AddBlack = AB");
        let again = &parse(write(std::slice::from_ref(t)).as_bytes()).unwrap()[0];
        assert_eq!(again.nodes[1].get("KT"), Some("blob"), "kept on save");
    }

    #[test]
    fn decodes_utf8_and_latin1() {
        let utf8 = "(;CA[UTF-8]PB[Jürgen 李])".as_bytes();
        assert_eq!(parse(utf8).unwrap()[0].root().get("PB"), Some("Jürgen 李"));
        // "Jürgen" in ISO-8859-1 (ü = 0xFC), not valid UTF-8.
        let latin1 = b"(;PB[J\xfcrgen])";
        assert_eq!(parse(latin1).unwrap()[0].root().get("PB"), Some("Jürgen"));
        // Declared Latin-1 wins even if the bytes happen to be valid UTF-8.
        let declared = "(;CA[ISO-8859-1]PB[Ã¼])".as_bytes();
        assert_eq!(
            parse(declared).unwrap()[0]
                .root()
                .get("PB")
                .unwrap()
                .chars()
                .count(),
            4
        );
    }

    #[test]
    fn reads_the_declared_encoding_and_saves_as_utf8() {
        // 表 ends in a backslash (0x5C) in Shift_JIS.
        let sjis = b"(;GM[1]CA[Shift_JIS]PB[\x95\x5c]PW[a])";
        let games = parse(sjis).unwrap();
        assert_eq!(games[0].root().get("PB"), Some("表"));
        assert_eq!(games[0].root().get("PW"), Some("a"));
        let gbk = b"(;CA[GB2312]PB[\xc0\xee])";
        assert_eq!(parse(gbk).unwrap()[0].root().get("PB"), Some("李"));
        // Declared, but the bytes are UTF-8.
        let wrong = "(;CA[GB2312]PB[李昌鎬 9d])".as_bytes();
        assert_eq!(parse(wrong).unwrap()[0].root().get("PB"), Some("李昌鎬 9d"));

        for bytes in [
            &sjis[..],
            b"(;CA[ISO-8859-1]PB[J\xfcrgen])",
            b"(;PB[J\xfcrgen])",
        ] {
            let before = parse(bytes).unwrap();
            let text = write(&before);
            let after = parse(text.as_bytes()).unwrap();
            assert_eq!(after[0].root().get("CA"), Some("UTF-8"));
            assert_eq!(after[0].root().get("PB"), before[0].root().get("PB"));
        }
    }

    #[test]
    fn points_passes_and_compressed_lists() {
        assert_eq!(point_from_sgf("dd", 19), Ok(Some(p(3, 3))));
        assert_eq!(point_from_sgf("", 19), Ok(None));
        assert_eq!(point_from_sgf("tt", 19), Ok(None));
        assert_eq!(point_from_sgf("tt", 9), Ok(None), "tt = pass up to 19x19");
        assert!(point_from_sgf("jj", 9).is_err(), "off a 9x9 board");
        assert!(point_from_sgf("d", 19).is_err());
        assert_eq!(point_to_sgf(p(15, 3)), "pd");
        let v = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let pts = points(&v(&["aa:bb", "dd", "aa"]), 19).unwrap();
        assert_eq!(pts, [p(0, 0), p(1, 0), p(0, 1), p(1, 1), p(3, 3)]);
    }

    #[test]
    fn board_size_rules() {
        let root = |s: &str| parse(s.as_bytes()).unwrap().remove(0).nodes.remove(0);
        assert_eq!(board_size(&root("(;GM[1])")), Ok(19));
        assert_eq!(board_size(&root("(;SZ[13:13])")), Ok(13));
        assert!(board_size(&root("(;SZ[19:13])")).is_err());
        assert!(board_size(&root("(;SZ[7])")).is_err());
    }

    #[test]
    fn handicap_setup_and_moves() {
        let t = &parse(b"(;SZ[19]HA[2]KM[0.5]AB[dp][pd];W[qp];B[])").unwrap()[0];
        let s = setup(t.root(), 19).unwrap();
        assert_eq!(s.black, [p(15, 3), p(3, 15)]);
        assert_eq!(s.first, Color::White, "handicap: White first");
        let main = t.main_line();
        assert_eq!(
            node_move(&t.nodes[main[1]], 19),
            Ok(Some((Color::White, Move::Play { point: p(16, 15) })))
        );
        assert_eq!(
            node_move(&t.nodes[main[2]], 19),
            Ok(Some((Color::Black, Move::Pass)))
        );
        assert_eq!(node_move(t.root(), 19), Ok(None));
        assert!(has_setup(t.root()) && !has_setup(&t.nodes[1]));
        let game = crate::Game::with_setup(19, 0.5, s).unwrap();
        assert_eq!(game.to_move(), Color::White);
    }

    #[test]
    fn writes_a_game_that_reads_back() {
        let mut t = SgfTree::default();
        let info = GameInfo {
            size: 9,
            komi: 7.5,
            black: Some("You".into()),
            white: Some("KataGo [5k]".into()),
            result: Some("W+R".into()),
            ..GameInfo::default()
        };
        info.write_to(t.root_mut(), "Kiai:0.1.0");
        write_setup(
            t.root_mut(),
            &Setup {
                black: vec![p(2, 2), p(6, 6)],
                white: vec![],
                first: Color::White,
            },
        );
        let a = t.add_child(0, move_props(Color::White, Move::Play { point: p(4, 4) }));
        t.nodes[a].set("C", vec!["Mistake [−4.2]".into()]);
        t.add_child(a, move_props(Color::Black, Move::Pass));
        t.add_child(a, move_props(Color::Black, Move::Play { point: p(0, 0) }));
        let text = write(std::slice::from_ref(&t));
        let back = &parse(text.as_bytes()).unwrap()[0];
        assert_eq!(back, &t);
        let read = GameInfo::read(back.root()).unwrap();
        assert_eq!(read, info);
        assert_eq!(back.root().get("HA"), Some("2"));
        assert_eq!(back.root().get("PL"), Some("W"));
        assert_eq!(back.nodes[a].get("C"), Some("Mistake [−4.2]"));
    }

    #[test]
    fn long_games_do_not_overflow_the_stack() {
        let mut s = String::from("(;CA[UTF-8]SZ[19]");
        for i in 0..20_000 {
            s.push_str(if i % 2 == 0 { ";B[]" } else { ";W[]" });
        }
        s.push(')');
        let t = &parse(s.as_bytes()).unwrap()[0];
        assert_eq!(t.main_line().len(), 20_001);
        assert_eq!(
            &parse(write(std::slice::from_ref(t)).as_bytes()).unwrap()[0],
            t
        );
    }

    #[test]
    fn result_strings() {
        use crate::GameResult;
        assert_eq!(
            result_string(&GameResult::Resign {
                winner: Color::White
            }),
            "W+R"
        );
        assert_eq!(
            result_string(&GameResult::Score {
                winner: Some(Color::Black),
                margin: 3.5
            }),
            "B+3.5"
        );
        assert_eq!(
            result_string(&GameResult::Score {
                winner: None,
                margin: 0.0
            }),
            "0"
        );
    }

    /// Real-world files: parse, replay the main line with the rules, and
    /// round-trip. Run with
    /// `KIAI_SGF_FILES="$(find ~ -name '*.sgf')" cargo test -p go_core -- --ignored real_files --nocapture`
    #[test]
    #[ignore]
    fn real_files_parse_replay_and_round_trip() {
        let list = std::env::var("KIAI_SGF_FILES").expect("set KIAI_SGF_FILES");
        let mut failures = Vec::new();
        let files: Vec<&str> = list.lines().filter(|l| !l.trim().is_empty()).collect();
        for path in &files {
            let bytes = std::fs::read(path).unwrap();
            let check = || -> Result<usize, String> {
                let games = parse(&bytes).map_err(|e| e.to_string())?;
                let t = &games[0];
                let info = GameInfo::read(t.root()).map_err(|e| e.to_string())?;
                let s = setup(t.root(), info.size).map_err(|e| e.to_string())?;
                let mut g =
                    crate::Game::with_setup(info.size, info.komi, s).map_err(|e| e.to_string())?;
                let line = t.main_line();
                for &id in &line[1..] {
                    if let Some((c, mv)) =
                        node_move(&t.nodes[id], info.size).map_err(|e| e.to_string())?
                    {
                        g.apply(c, mv)
                            .map_err(|e| format!("move {}: {e}", g.move_count() + 1))?;
                    }
                }
                let again = parse(write(&games).as_bytes()).map_err(|e| e.to_string())?;
                // `write` declares its encoding; the rest stays the same.
                let mut games = games;
                for g in &mut games {
                    let ca = g.root().get("CA").is_some();
                    let root = g.root_mut();
                    if ca {
                        root.props
                            .iter_mut()
                            .filter(|p| p.id == "CA")
                            .for_each(|p| p.values = vec!["UTF-8".into()]);
                    } else {
                        root.set("CA", vec!["UTF-8".into()]);
                    }
                }
                if again != games {
                    return Err("round trip changed the tree".into());
                }
                Ok(g.move_count())
            };
            match check() {
                Ok(n) => eprintln!("ok  {n:>3} moves  {path}"),
                Err(e) => failures.push(format!("{path}: {e}")),
            }
        }
        assert!(failures.is_empty(), "{failures:#?}");
        assert!(!files.is_empty());
    }
}
