use std::fmt::Write;
use std::path::Path;

fn main() {
    // Target triple, used to find the dev KataGo sidecar (binaries/katago-<triple>).
    println!(
        "cargo:rustc-env=KIAI_TARGET={}",
        std::env::var("TARGET").expect("cargo sets TARGET")
    );
    embed_sounds();
    tauri_build::build()
}

/// Writes the table of all `sounds/*.ogg` that `src/sound.rs` includes.
fn embed_sounds() {
    println!("cargo:rerun-if-changed=sounds");
    let dir = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("set by cargo")).join("sounds");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("sounds/ exists")
        .map(|f| f.expect("readable").path())
        .filter(|p| p.extension().is_some_and(|e| e == "ogg"))
        .collect();
    files.sort();
    let mut code = String::from("const BUILTIN: &[(&str, &[u8])] = &[\n");
    for f in files {
        let name = f.file_stem().expect("a file").to_string_lossy();
        writeln!(code, "    ({name:?}, include_bytes!({f:?})),").expect("a string");
    }
    code.push_str("];\n");
    let out = std::env::var("OUT_DIR").expect("set by cargo");
    std::fs::write(Path::new(&out).join("sounds.rs"), code).expect("OUT_DIR is writable");
}
