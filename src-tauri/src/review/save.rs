//! Writing a review to a file.

use super::record::Review;
use coach::{FeedbackConfig, MoveRating};
use go_core::sgf::{self, GameInfo, SgfTree};
use go_core::{Color, Game};
use std::io::Write;
use std::path::Path;

/// Marks the text Kiai adds to a node's `C` comment, so a later save
/// replaces it instead of adding a second copy.
const COMMENT_MARK: &str = "[Kiai] ";

/// Application name written to `AP`.
pub(super) const APP: &str = concat!("Kiai:", env!("CARGO_PKG_VERSION"));

impl Review {
    /// The text of the whole file, with the ratings (`C`, `V`, private
    /// `KG`/`KL`). What KataGo has not analysed keeps
    /// what the file says, e.g. the values of another program.
    pub(super) fn write_sgf(&self, cfg: &FeedbackConfig) -> String {
        let mut tree = self.tree.clone();
        for id in 0..tree.nodes.len() {
            let Some(analysis) = &self.data[id].analysis else {
                continue;
            };
            let lead = analysis.root_info.score_lead;
            let rating = self.rating(cfg, id);
            let user = self.user_comment(id);
            let node = &mut tree.nodes[id];
            node.set("V", vec![format!("{lead:.1}")]);
            if let Some(r) = rating {
                let generated = generated_comment(&r, Some(lead));
                let comment = match user {
                    Some(u) => format!("{u}\n\n{generated}"),
                    None => generated,
                };
                node.set("C", vec![comment]);
                node.set("KG", vec![r.grade.name().to_string()]);
                node.set("KL", vec![format!("{:.2}", r.point_loss)]);
            }
        }
        let [before, after] = &self.others;
        let mut text = sgf::write(before);
        text.push_str(&sgf::write(std::slice::from_ref(&tree)));
        text.push_str(&sgf::write(after));
        text
    }
}

/// The file's own comment without Kiai's generated block.
pub(super) fn strip_generated(c: &str) -> &str {
    if c.starts_with(COMMENT_MARK) {
        return "";
    }
    match c.find(&format!("\n\n{COMMENT_MARK}")) {
        Some(i) => &c[..i],
        None => c,
    }
}

/// The value of `C` for a new comment: Kiai's generated text stays.
pub(super) fn with_comment(old: Option<&str>, text: &str) -> String {
    let old = old.unwrap_or_default();
    let generated = old[strip_generated(old).len()..].trim_start_matches('\n');
    let text = text.trim_end();
    match (text.is_empty(), generated.is_empty()) {
        (true, _) => generated.to_string(),
        (_, true) => text.to_string(),
        _ => format!("{text}\n\n{generated}"),
    }
}

/// KaTrain-style comment text for a rated move.
pub(super) fn generated_comment(r: &MoveRating, black_lead: Option<f64>) -> String {
    let mut s = format!(
        "{COMMENT_MARK}{} {}: {}",
        r.player.letter(),
        r.mv,
        capitalize(r.grade.name())
    );
    if r.point_loss >= 0.05 {
        s.push_str(&format!(", {:.1} points lost", r.point_loss));
    }
    if let Some(best) = r.best.as_ref().filter(|b| **b != r.mv) {
        s.push_str(&format!(". KataGo preferred {best}"));
    }
    if let Some(l) = black_lead {
        let (who, by) = if l >= 0.0 { ("B", l) } else { ("W", -l) };
        s.push_str(&format!(". Score: {who}+{by:.1}"));
    }
    s
}

/// Replaces `path` in one step, so a crash or a full disk while writing
/// leaves the old file as it was.
pub(super) fn write_file(path: &Path, text: &str) -> std::io::Result<()> {
    // A link stays a link: its target is replaced.
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.part", std::process::id()));
    let part = path.with_file_name(name);
    let written = (|| {
        let mut f = std::fs::File::create(&part)?;
        f.write_all(text.as_bytes())?;
        f.sync_all()?;
        if let Ok(old) = std::fs::metadata(&path) {
            if old.permissions().readonly() {
                return Err(std::io::ErrorKind::PermissionDenied.into());
            }
            f.set_permissions(old.permissions())?;
        }
        drop(f);
        std::fs::rename(&part, &path)
    })();
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

pub(super) fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// Today's date as `YYYY-MM-DD` (UTC), for `DT`.
pub(super) fn today() -> String {
    let days = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() / 86_400) as i64;
    // Civil-from-days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

/// An SGF tree for a game played in Kiai.
pub fn tree_from_game(game: &Game, human: Color, opponent: &str) -> SgfTree {
    let mut tree = SgfTree::default();
    let (black, white) = match human {
        Color::Black => ("You".to_string(), opponent.to_string()),
        Color::White => (opponent.to_string(), "You".to_string()),
    };
    GameInfo {
        size: game.size(),
        komi: game.komi(),
        black: Some(black),
        white: Some(white),
        result: game.result().map(|r| sgf::result_string(&r)),
        date: Some(today()),
        ..GameInfo::default()
    }
    .write_to(tree.root_mut(), APP);
    tree.root_mut().set("RU", vec!["Chinese".into()]);
    sgf::write_setup(tree.root_mut(), game.setup());
    let mut at = 0;
    for (c, mv) in game.moves() {
        at = tree.add_child(at, sgf::move_props(c, mv));
    }
    tree
}
