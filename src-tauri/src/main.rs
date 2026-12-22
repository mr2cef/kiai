// Prevents an extra console window on Windows in release. DO NOT REMOVE.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    english_only();
    kiai_lib::run()
}

/// Kiai is English only (issue #25). GTK and WebKitGTK translate their own
/// texts (file dialogs, the right-click menu in text fields) through gettext
/// in the system language. `LANGUAGE` only picks the language of those
/// messages; numbers, dates and character handling keep the system locale.
///
/// Changing the environment of a running process needs `unsafe`, which the
/// workspace forbids, so Kiai starts itself again with `LANGUAGE=en`. `exec`
/// replaces the process, so there is still only one.
#[cfg(target_os = "linux")]
fn english_only() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os("LANGUAGE").is_some_and(|l| l == "en") {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let err = std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env("LANGUAGE", "en")
        .exec();
    // Only reached if the restart failed: run in the system language.
    eprintln!("Could not switch to English ({err}).");
}

/// Windows and macOS: the web view gets English in `tauri.conf.json`; the
/// system's file dialogs follow the system language (docs/ARCHITECTURE.md).
#[cfg(not(target_os = "linux"))]
fn english_only() {}
