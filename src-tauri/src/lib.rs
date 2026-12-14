//! Kiai desktop app: Tauri commands and events.

/// Basic app info, used by the UI to verify the IPC bridge.
#[derive(serde::Serialize)]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    board_sizes: [u8; 3],
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "Kiai",
        version: env!("CARGO_PKG_VERSION"),
        board_sizes: go_core::SUPPORTED_SIZES,
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .run(tauri::generate_context!())
        .expect("error while running Kiai");
}
