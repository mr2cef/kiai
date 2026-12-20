//! Finds KataGo, the neural net and the analysis config.
//!
//! Search order (first hit wins):
//! - GPU binary: `KIAI_KATAGO_BIN`, `<exe>/../share/kiai/` (AppImage), next to
//!   the app executable (bundled sidecar),
//!   dev sidecar `src-tauri/binaries/katago-<triple>` (debug builds), `katago` on PATH,
//!   Homebrew locations on macOS
//! - CPU binary: `KIAI_KATAGO_CPU_BIN`, `<exe>/../share/kiai/katago-cpu/`
//!   (AppImage), `<resources>/katago-cpu/`, dev
//!   `katago/cpu/` (debug builds). Not available on macOS.
//! - model: `KIAI_KATAGO_MODEL`, `<resources>/models`, `<app data>/models`,
//!   dev `katago/models` (debug builds)
//! - config: the embedded `resources/analysis.cfg`, written to the app data dir

use crate::setup::Backend;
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

fn find_binary(d: &Dirs, backend: Backend) -> Option<PathBuf> {
    match backend {
        Backend::Gpu => find_gpu_binary(d),
        Backend::Cpu => find_cpu_binary(d),
    }
}

fn find_cpu_binary(d: &Dirs) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIAI_KATAGO_CPU_BIN") {
        return Some(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    if let Some(dir) = &d.exe_dir {
        // AppImage: the copy under usr/lib (resources) has its ELF header
        // rewritten by linuxdeploy and crashes; usr/share stays untouched.
        candidates.push(
            dir.join("../share/kiai/katago-cpu")
                .join(exe_name(SIDECAR_NAME)),
        );
    }
    if let Some(r) = &d.resource_dir {
        candidates.push(r.join("katago-cpu").join(exe_name(SIDECAR_NAME)));
    }
    if cfg!(debug_assertions) {
        candidates.push(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../katago/cpu")
                .join(exe_name(SIDECAR_NAME)),
        );
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Backends whose binary is installed.
pub fn available_backends(d: &Dirs) -> Vec<Backend> {
    [Backend::Gpu, Backend::Cpu]
        .into_iter()
        .filter(|&b| find_binary(d, b).is_some())
        .collect()
}

/// Installers do not always keep the executable bit on bundled resources.
/// If it is missing, run a copy from the app data dir instead.
#[cfg(unix)]
fn ensure_executable(bin: PathBuf, data_dir: &Path) -> Result<PathBuf, String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&bin)
        .map_err(|e| e.to_string())?
        .permissions()
        .mode();
    if mode & 0o111 != 0 {
        return Ok(bin);
    }
    let dir = data_dir.join("bin");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let copy = dir.join(bin.file_name().unwrap_or_default());
    std::fs::copy(&bin, &copy).map_err(|e| e.to_string())?;
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())?;
    Ok(copy)
}

#[cfg(not(unix))]
fn ensure_executable(bin: PathBuf, _data_dir: &Path) -> Result<PathBuf, String> {
    Ok(bin)
}

fn find_gpu_binary(d: &Dirs) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIAI_KATAGO_BIN") {
        return Some(PathBuf::from(p));
    }
    let mut candidates = Vec::new();
    if let Some(dir) = &d.exe_dir {
        // AppImage: linuxdeploy sets an rpath on every ELF under usr/bin and
        // usr/lib, which breaks the static KataGo build there. The release
        // config ships an untouched copy in usr/share/kiai instead.
        candidates.push(dir.join("../share/kiai").join(exe_name(SIDECAR_NAME)));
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

/// Where downloaded models go.
pub fn download_dir(d: &Dirs) -> PathBuf {
    d.data_dir.join("models")
}

pub fn find_model(d: &Dirs) -> Option<PathBuf> {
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

/// Why KataGo cannot start.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ConfigError {
    #[error("{0}")]
    NoBinary(String),
    /// The first-start wizard offers the download.
    #[error("No KataGo neural net (*.bin.gz) is installed yet.")]
    NoModel,
    #[error("{0}")]
    Io(String),
}

/// Resolves everything needed to start KataGo, or explains what is missing.
pub fn katago_config(d: &Dirs, backend: Backend) -> Result<KataGoConfig, ConfigError> {
    let binary = find_binary(d, backend).ok_or_else(|| {
        ConfigError::NoBinary(match backend {
            Backend::Gpu => "KataGo was not found. macOS: run `brew install katago`. \
                 Developers: run scripts/fetch-katago.sh or set KIAI_KATAGO_BIN."
                .into(),
            Backend::Cpu => "The CPU version of KataGo is not installed. \
                 Developers: run scripts/fetch-katago.sh --cpu or set KIAI_KATAGO_CPU_BIN."
                .into(),
        })
    })?;
    let model = find_model(d).ok_or(ConfigError::NoModel)?;
    let io = |e: std::io::Error| ConfigError::Io(e.to_string());
    std::fs::create_dir_all(&d.data_dir).map_err(io)?;
    let binary = ensure_executable(binary, &d.data_dir).map_err(ConfigError::Io)?;
    let config = d.data_dir.join("analysis.cfg");
    std::fs::write(&config, ANALYSIS_CFG).map_err(io)?;
    Ok(KataGoConfig {
        binary,
        model,
        config,
        working_dir: Some(d.data_dir.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> Dirs {
        let root = std::env::temp_dir().join(format!("kiai-paths-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Dirs {
            exe_dir: None,
            resource_dir: Some(root.join("res")),
            data_dir: root.join("data"),
        }
    }

    #[test]
    fn finds_bundled_cpu_binary_in_resources() {
        let d = dirs("cpu");
        let cpu = d.resource_dir.as_ref().unwrap().join("katago-cpu");
        std::fs::create_dir_all(&cpu).unwrap();
        std::fs::write(cpu.join(exe_name(SIDECAR_NAME)), b"").unwrap();
        assert!(available_backends(&d).contains(&Backend::Cpu));
    }

    #[test]
    fn appimage_cpu_copy_wins_over_the_patched_resource() {
        let mut d = dirs("appimage-cpu");
        let res = d.resource_dir.clone().unwrap().join("katago-cpu");
        let bin = d.data_dir.join("usr/bin");
        let share = d.data_dir.join("usr/share/kiai/katago-cpu");
        for dir in [&res, &bin, &share] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(res.join(exe_name(SIDECAR_NAME)), b"").unwrap();
        d.exe_dir = Some(bin);
        if std::env::var_os("KIAI_KATAGO_CPU_BIN").is_some() {
            return;
        }
        assert_eq!(find_cpu_binary(&d), Some(res.join(exe_name(SIDECAR_NAME))));
        std::fs::write(share.join(exe_name(SIDECAR_NAME)), b"").unwrap();
        assert_eq!(
            find_cpu_binary(&d).unwrap().canonicalize().unwrap(),
            share.join(exe_name(SIDECAR_NAME)).canonicalize().unwrap()
        );
    }

    #[test]
    fn appimage_copy_wins_over_the_patched_sidecar() {
        let mut d = dirs("appimage");
        let bin = d.data_dir.join("usr/bin");
        let share = d.data_dir.join("usr/share/kiai");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&share).unwrap();
        std::fs::write(bin.join(exe_name(SIDECAR_NAME)), b"").unwrap();
        d.exe_dir = Some(bin.clone());
        assert_eq!(find_gpu_binary(&d), Some(bin.join(exe_name(SIDECAR_NAME))));
        std::fs::write(share.join(exe_name(SIDECAR_NAME)), b"").unwrap();
        let found = find_gpu_binary(&d).unwrap();
        assert_eq!(
            found.canonicalize().unwrap(),
            share.join(exe_name(SIDECAR_NAME)).canonicalize().unwrap()
        );
    }

    #[test]
    fn downloaded_model_is_found() {
        let d = dirs("model");
        let models = download_dir(&d);
        std::fs::create_dir_all(&models).unwrap();
        std::fs::write(models.join("net.bin.gz"), b"").unwrap();
        std::fs::write(models.join("net.part"), b"").unwrap();
        assert_eq!(find_model(&d), Some(models.join("net.bin.gz")));
    }

    #[cfg(unix)]
    #[test]
    fn non_executable_binary_is_copied_and_made_executable() {
        use std::os::unix::fs::PermissionsExt;
        let d = dirs("exec");
        std::fs::create_dir_all(&d.data_dir).unwrap();
        let bin = d.data_dir.join("katago-src");
        std::fs::write(&bin, b"#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o644)).unwrap();
        let run = ensure_executable(bin.clone(), &d.data_dir).unwrap();
        assert_ne!(run, bin);
        let mode = std::fs::metadata(&run).unwrap().permissions().mode();
        assert_ne!(mode & 0o111, 0);
        // Already executable: used in place.
        assert_eq!(ensure_executable(run.clone(), &d.data_dir).unwrap(), run);
    }
}
