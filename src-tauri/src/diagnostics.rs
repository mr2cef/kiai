//! What Settings → Help shows when something does not work (issue #47): the
//! state of sound and KataGo and the last problems, as rows and as one text
//! for a bug report. Every text goes through [`Private::clean`].

use log::{Level, LevelFilter, Log, Metadata, Record};
use serde::Serialize;
use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;
use std::time::Instant;

/// How many problems are kept.
const KEEP: usize = 30;
/// Problems of other libraries may name addresses or devices; they stay out.
const OWN: [&str; 6] = ["kiai", "kiai_lib", "engine", "coach", "net", "go_core"];
/// Longest word that is not taken for an invitation code or a key.
const MAX_WORD: usize = 40;

static PROBLEMS: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Logs as before and keeps Kiai's last warnings and errors.
struct Logger {
    inner: env_logger::Logger,
    since: Instant,
}

impl Log for Logger {
    fn enabled(&self, m: &Metadata) -> bool {
        m.level() <= Level::Warn || self.inner.enabled(m)
    }

    fn log(&self, r: &Record) {
        if r.level() <= Level::Warn && is_own(r.target()) {
            let secs = self.since.elapsed().as_secs();
            let line = format!("{}:{:02} {}", secs / 60, secs % 60, r.args());
            keep(&mut PROBLEMS.lock().unwrap(), line);
        }
        self.inner.log(r); // filters by itself
    }

    fn flush(&self) {
        self.inner.flush();
    }
}

fn is_own(target: &str) -> bool {
    OWN.contains(&target.split("::").next().unwrap_or_default())
}

fn keep(list: &mut VecDeque<String>, line: String) {
    if list.len() == KEEP {
        list.pop_front();
    }
    list.push_back(line);
}

pub fn start_log() {
    let env = env_logger::Env::default().default_filter_or("info");
    let inner = env_logger::Builder::from_env(env).build();
    let level = inner.filter().max(LevelFilter::Warn);
    let since = Instant::now();
    if log::set_boxed_logger(Box::new(Logger { inner, since })).is_ok() {
        log::set_max_level(level);
    }
}

/// Kiai's last warnings and errors, with minutes and seconds since the start.
pub fn problems() -> Vec<String> {
    PROBLEMS.lock().unwrap().iter().cloned().collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    title: &'static str,
    /// Label (may be empty) and value.
    rows: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    sections: Vec<Section>,
    /// The same as text, for a bug report.
    text: String,
}

impl Report {
    pub fn new(
        private: &Private,
        sections: impl IntoIterator<Item = (&'static str, Vec<(&'static str, String)>)>,
    ) -> Self {
        let sections: Vec<Section> = sections
            .into_iter()
            .map(|(title, rows)| Section {
                title,
                rows: rows
                    .into_iter()
                    .map(|(l, v)| (l.to_string(), private.clean(&v)))
                    .collect(),
            })
            .collect();
        let mut text = String::new();
        for s in &sections {
            text += &format!("{}\n", s.title);
            for (label, value) in &s.rows {
                let value = value.trim_end().replace('\n', "\n    ");
                text += &match label.as_str() {
                    "" => format!("  {value}\n"),
                    l => format!("  {l}: {value}\n"),
                };
            }
        }
        Self { sections, text }
    }
}

/// What must not get into a bug report.
pub struct Private {
    home: Option<String>,
    user: Option<String>,
}

impl Private {
    pub fn of_this_user(home: Option<std::path::PathBuf>) -> Self {
        let user = ["USER", "USERNAME"]
            .iter()
            .find_map(|v| std::env::var(v).ok())
            .or_else(|| Some(home.as_ref()?.file_name()?.to_string_lossy().into_owned()));
        Self::new(home.map(|h| h.to_string_lossy().into_owned()), user)
    }

    fn new(home: Option<String>, user: Option<String>) -> Self {
        Self {
            home: home.filter(|h| h.len() > 1),
            user: user.filter(|u| u.chars().count() > 1),
        }
    }

    /// Without paths in the home folder, the user's name, network addresses,
    /// and anything as long as an invitation code.
    pub fn clean(&self, text: &str) -> String {
        text.split('\n')
            .map(|line| self.clean_line(line))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn clean_line(&self, line: &str) -> String {
        let line = self.without_home(line);
        let mut out = String::new();
        for word in line.split_inclusive(char::is_whitespace) {
            let bare = word.trim_end();
            out += &if is_address(bare) {
                "<address>".to_string()
            } else {
                self.clean_word(bare)
            };
            out += &word[bare.len()..];
        }
        out
    }

    /// Cuts from the home folder to the end of the last path in the line.
    /// File names may contain nearly anything, so rather too much than a rest.
    fn without_home(&self, line: &str) -> String {
        let Some(home) = &self.home else {
            return line.into();
        };
        let escaped = home.replace('\\', "\\\\");
        let slashes = home.replace('\\', "/");
        let Some(start) = [home, &escaped, &slashes]
            .iter()
            .filter_map(|h| find_ignoring_case(line, h))
            .min()
        else {
            return line.into();
        };
        let rest = &line[start..];
        let last = rest.rfind(['/', '\\']).unwrap_or(0);
        let end = [": ", ", ", " (", "\""]
            .iter()
            .filter_map(|e| rest[last..].find(e))
            .min()
            .map_or(rest.len(), |e| last + e);
        format!("{}<home folder>{}", &line[..start], &rest[end..])
    }

    /// Replaces the user's name and long codes inside a word.
    fn clean_word(&self, word: &str) -> String {
        let mut out = String::new();
        let mut rest = word;
        while !rest.is_empty() {
            let part = |c: char| c.is_alphanumeric();
            let end = rest.find(|c| !part(c)).unwrap_or(rest.len());
            let (run, next) = rest.split_at(end);
            let is_user = self
                .user
                .as_ref()
                .is_some_and(|u| u.to_lowercase() == run.to_lowercase());
            out += if is_user {
                "<user>"
            } else if run.len() > MAX_WORD {
                "<code>"
            } else {
                run
            };
            let sep = next.chars().next().map_or(0, char::len_utf8);
            out += &next[..sep];
            rest = &next[sep..];
        }
        // Names with a dot or a hyphen are more than one run.
        match &self.user {
            Some(u) if !u.chars().all(char::is_alphanumeric) => out.replace(u, "<user>"),
            _ => out,
        }
    }
}

/// Windows paths may differ in case. Byte positions only match for ASCII, so
/// other letters are compared as they are.
fn find_ignoring_case(line: &str, part: &str) -> Option<usize> {
    line.to_ascii_lowercase().find(&part.to_ascii_lowercase())
}

fn is_address(word: &str) -> bool {
    let w = word
        .trim_start_matches(['(', '"', '\''])
        .trim_end_matches(['(', ')', '"', '\'', ',', ';', '.', ':']);
    w.parse::<IpAddr>().is_ok() || w.parse::<SocketAddr>().is_ok()
}

/// How this Kiai was installed.
pub fn package() -> &'static str {
    use tauri::utils::config::BundleType as B;
    match tauri::utils::platform::bundle_type() {
        Some(B::AppImage) => "AppImage",
        Some(B::Deb) => ".deb",
        Some(B::Rpm) => ".rpm",
        Some(B::Msi) => ".msi",
        Some(B::Nsis) => "setup.exe",
        Some(B::App | B::Dmg) => "macOS app",
        _ => "own build",
    }
}

/// Name and version of the operating system.
pub fn system() -> String {
    let arch = std::env::consts::ARCH;
    match system_name() {
        Some(n) => format!("{n} ({arch})"),
        None => format!("{} ({arch})", std::env::consts::OS),
    }
}

#[cfg(target_os = "linux")]
fn system_name() -> Option<String> {
    let text = std::fs::read_to_string("/etc/os-release").ok()?;
    let name = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="))?;
    let mut name = name.trim_matches('"').to_string();
    for v in ["XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"] {
        if let Ok(v) = std::env::var(v) {
            name += &format!(", {v}");
        }
    }
    Some(name)
}

#[cfg(target_os = "macos")]
fn system_name() -> Option<String> {
    let out = std::process::Command::new("sw_vers")
        .arg("-productVersion")
        .output()
        .ok()?;
    Some(format!(
        "macOS {}",
        String::from_utf8_lossy(&out.stdout).trim()
    ))
}

#[cfg(windows)]
fn system_name() -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    // "Microsoft Windows [Version 10.0.26100.1]"; the word is translated.
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let version = text.split(['[', ']']).nth(1)?.split(' ').next_back()?;
    Some(format!("Windows {version}"))
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn system_name() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn linux() -> Private {
        Private::new(Some("/home/anna".into()), Some("anna".into()))
    }

    #[test]
    fn paths_in_the_home_folder_go() {
        let p = linux();
        for (from, to) in [
            (
                "Could not play /home/anna/My sounds (new)/a b.ogg: no such file. Using",
                "Could not play <home folder>: no such file. Using",
            ),
            (
                "Could not create /home/anna/x/net.part (disk full).",
                "Could not create <home folder> (disk full).",
            ),
            ("\"/home/anna/x\" failed", "\"<home folder>\" failed"),
            ("a /home/anna/x and /home/anna/y", "a <home folder>"),
            ("/usr/bin/katago: gone", "/usr/bin/katago: gone"),
        ] {
            assert_eq!(p.clean(from), to);
        }
        let w = Private::new(Some(r"C:\Users\Anna".into()), Some("Anna".into()));
        for path in [r"c:\users\anna\a.ogg", r"C:\\Users\\Anna\\a.ogg"] {
            assert_eq!(w.clean(&format!("bad {path}: x")), "bad <home folder>: x");
        }
    }

    #[test]
    fn names_codes_and_addresses_go() {
        let p = linux();
        assert_eq!(
            p.clean("Anna's AirPods, annals"),
            "<user>'s AirPods, annals"
        );
        assert_eq!(
            p.clean(&format!("code kiai{}.", "a1".repeat(40))),
            "code <code>."
        );
        assert_eq!(
            p.clean("to 192.168.1.7:4433, [2001:db8::1]:80 or (10.0.0.1):"),
            "to <address> <address> or <address>"
        );
        let keep =
            "KataGo 1.18.1 kata1-b18c384nbt-s9996604416-d4316597426.bin.gz 1:02 kiai_lib::sound";
        assert_eq!(p.clean(keep), keep);
        let dot = Private::new(None, Some("anna.m".into()));
        assert_eq!(dot.clean("for anna.m!"), "for <user>!");
    }

    #[test]
    fn only_the_last_own_problems_are_kept() {
        let mut list = VecDeque::new();
        for i in 0..KEEP + 5 {
            keep(&mut list, i.to_string());
        }
        assert_eq!((list.len(), list[0].as_str()), (KEEP, "5"));
        assert!(is_own("kiai_lib::sound") && is_own("engine"));
        assert!(!is_own("iroh::net") && !is_own("network"));
    }

    #[test]
    fn the_text_says_the_same_as_the_rows() {
        let rows = vec![("Status", "stopped\nat anna".to_string()), ("", "x".into())];
        let r = Report::new(&linux(), [("KataGo", rows)]);
        assert_eq!(r.sections[0].rows[0].1, "stopped\nat <user>");
        assert_eq!(r.text, "KataGo\n  Status: stopped\n    at <user>\n  x\n");
    }

    #[test]
    fn this_system_has_a_name() {
        assert!(system().contains(std::env::consts::ARCH));
        assert_eq!(
            package(),
            if cfg!(target_os = "macos") {
                "macOS app"
            } else {
                "own build"
            }
        );
    }
}
