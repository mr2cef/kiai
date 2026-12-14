fn main() {
    // Target triple, used to find the dev KataGo sidecar (binaries/katago-<triple>).
    println!(
        "cargo:rustc-env=KIAI_TARGET={}",
        std::env::var("TARGET").expect("cargo sets TARGET")
    );
    tauri_build::build()
}
