//! Finds KataGo, the neural net and the analysis config.
//!
//! Search order (first hit wins):
//! - binary: `KIAI_KATAGO_BIN`, next to the app executable (bundled sidecar),
//!   dev sidecar `src-tauri/binaries/katago-<triple>` (debug builds), `katago` on PATH,
//!   Homebrew locations on macOS
//! - model: `KIAI_KATAGO_MODEL`, `<resources>/models`, `<app data>/models`,
//!   dev `katago/models` (debug builds)
//! - config: the embedded `resources/analysis.cfg`, written to the app data dir

use engine::{KataGoConfig, SIDECAR_NAME};
use std::path::{Path, PathBuf};

const ANALYSIS_CFG: &str = include_str!("../resources/analysis.cfg");

pub struct Dirs {
    pub exe_dir: Option<PathBuf>,
    pub resource_dir: Option<PathBuf>,
    pub data_dir: PathBuf,
}

fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

fn find_binary(d: &Dirs) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIAI_KATAGO_BIN") {
        return Some(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    if let Some(dir) = &d.exe_dir {
        candidates.push(dir.join(exe_name(SIDECAR_NAME)));
    }
    if cfg!(debug_assertions) {
        candidates.push(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("binaries")
                .join(exe_name(&format!("{SIDECAR_NAME}-{}", env!("KIAI_TARGET")))),
        );
    }
    if let Some(path) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join(exe_name(SIDECAR_NAME)));
        }
    }
    // macOS apps started from Finder don't inherit the shell PATH; there is no
    // official macOS build, so we rely on `brew install katago`.
    if cfg!(target_os = "macos") {
        for dir in ["/opt/homebrew/bin", "/usr/local/bin"] {
            candidates.push(Path::new(dir).join(SIDECAR_NAME));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn first_model_in(dir: &Path) -> Option<PathBuf> {
    let mut models: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.to_string_lossy().ends_with(".bin.gz"))
        .collect();
    models.sort();
    models.pop()
}

fn find_model(d: &Dirs) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIAI_KATAGO_MODEL") {
        return Some(PathBuf::from(p));
    }
    let mut dirs = Vec::new();
    if let Some(r) = &d.resource_dir {
        dirs.push(r.join("models"));
    }
    dirs.push(d.data_dir.join("models"));
    if cfg!(debug_assertions) {
        dirs.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../katago/models"));
    }
    dirs.iter().find_map(|d| first_model_in(d))
}

/// Resolves everything needed to start KataGo, or explains what is missing.
pub fn katago_config(d: &Dirs) -> Result<KataGoConfig, String> {
    let binary = find_binary(d).ok_or(
        "KataGo was not found. macOS: run `brew install katago`. \
         Developers: run scripts/fetch-katago.sh or set KIAI_KATAGO_BIN.",
    )?;
    let model = find_model(d).ok_or(
        "No KataGo neural net (*.bin.gz) found. Run scripts/fetch-katago.sh \
         or put one into the models folder of the app data directory.",
    )?;
    std::fs::create_dir_all(&d.data_dir).map_err(|e| e.to_string())?;
    let config = d.data_dir.join("analysis.cfg");
    std::fs::write(&config, ANALYSIS_CFG).map_err(|e| e.to_string())?;
    Ok(KataGoConfig {
        binary,
        model,
        config,
        working_dir: Some(d.data_dir.clone()),
    })
}
