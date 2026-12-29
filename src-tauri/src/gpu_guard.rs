//! Notices when the computer froze while KataGo started on the graphics card
//! (ADR 0014).
//!
//! Before each such start a marker file is written to disk; it goes away when
//! KataGo is ready or has ended. A marker that is still there on the next
//! start means that Kiai never got that far. Each marker is locked while its
//! Kiai runs, so a second window does not mistake it for a freeze.

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const DIR: &str = "gpu-start";

/// KataGo is starting on the graphics card. Dropping it removes the file.
#[derive(Debug)]
pub struct Marker {
    path: PathBuf,
    /// Holds the lock.
    _file: File,
}

impl Drop for Marker {
    fn drop(&mut self) {
        remove(&self.path);
    }
}

fn remove(path: &Path) {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => {
            log::warn!("could not remove {}: {e}", path.display());
        }
        _ => {}
    }
}

/// Writes a marker and waits until it is on the disk.
pub fn mark(data_dir: &Path) -> io::Result<Marker> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = data_dir.join(DIR);
    std::fs::create_dir_all(&dir)?;
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("{}-{n}", std::process::id()));
    let file = File::create(&path)?;
    // From here on, an error removes the file again.
    let marker = Marker { path, _file: file };
    marker._file.try_lock()?;
    marker._file.sync_all()?;
    // The entry in the folder has to survive too. Windows cannot open folders.
    #[cfg(unix)]
    for d in [dir.as_path(), data_dir] {
        File::open(d)?.sync_all()?;
    }
    Ok(marker)
}

fn markers(data_dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(data_dir.join(DIR))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

/// Markers whose Kiai no longer runs.
fn left_over(data_dir: &Path) -> Vec<PathBuf> {
    markers(data_dir)
        .into_iter()
        .filter(|p| match File::open(p) {
            Ok(f) => !matches!(f.try_lock(), Err(TryLockError::WouldBlock)),
            Err(_) => false, // removed in the meantime
        })
        .collect()
}

/// An earlier start on the graphics card never came to an end.
pub fn froze(data_dir: &Path) -> bool {
    !left_over(data_dir).is_empty()
}

/// The freeze was dealt with.
pub fn forget(data_dir: &Path) {
    left_over(data_dir).iter().for_each(|p| remove(p));
}

/// Kiai closes: its own markers do not count as a freeze.
pub fn remove_own(data_dir: &Path) {
    let own = format!("{}-", std::process::id());
    markers(data_dir)
        .iter()
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(&own))
        })
        .for_each(|p| remove(p));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kiai-guard-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    /// What a frozen computer leaves behind: the file, but no lock.
    fn freeze(d: &Path) {
        std::fs::create_dir_all(d.join(DIR)).unwrap();
        std::fs::write(d.join(DIR).join("1-0"), "").unwrap();
    }

    #[test]
    fn a_start_that_ends_leaves_nothing() {
        let d = tmp("ends");
        assert!(!froze(&d), "no folder yet");
        let m = mark(&d).unwrap();
        assert_eq!(markers(&d).len(), 1);
        drop(m);
        assert!(markers(&d).is_empty());
    }

    #[test]
    fn a_running_start_is_not_a_freeze() {
        let d = tmp("running");
        let first = mark(&d).unwrap();
        let _second = mark(&d).unwrap();
        assert!(!froze(&d));
        forget(&d);
        assert_eq!(markers(&d).len(), 2, "forget leaves running starts alone");
        drop(first);
        assert_eq!(markers(&d).len(), 1);
    }

    #[test]
    fn a_marker_left_behind_is_a_freeze_until_forgotten() {
        let d = tmp("freeze");
        freeze(&d);
        let _running = mark(&d).unwrap();
        assert!(froze(&d));
        assert!(froze(&d), "asking does not change it");
        forget(&d);
        assert!(!froze(&d));
        assert_eq!(markers(&d).len(), 1);
    }

    #[test]
    fn closing_removes_only_own_markers() {
        let d = tmp("closing");
        freeze(&d);
        let _own = mark(&d).unwrap();
        remove_own(&d);
        assert_eq!(markers(&d), [d.join(DIR).join("1-0")]);
    }
}
