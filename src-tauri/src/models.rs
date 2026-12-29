//! KataGo neural nets (ADR 0008): the pinned catalog, the nets on this
//! computer, and which one runs.
//!
//! The catalog lists a few nets of different size, pinned with SHA-256 in
//! `scripts/katago.lock` (`model-<id>`). Any other KataGo net file can be
//! added; it is copied into the app data dir and used as it is.
//!
//! Search order for the net to run (first hit wins):
//! 1. `KIAI_KATAGO_MODEL`
//! 2. the choice in `engine.toml` (`model`): a file name among the installed
//!    nets, or an absolute path
//! 3. the catalog's default (`b18`) if installed, else the first net found
//!
//! The **human net** (`model-human`, ADR 0009) is an extra: KataGo loads it
//! next to the main net once a human-like opponent is chosen. It is stored with the
//! others (debug builds also look in `katago/extras`) but never listed or
//! picked as the main net. `KIAI_HUMAN_MODEL` overrides it.
//!
//! Nets are found in `<resources>/models` (bundled with the installer, not
//! removable), `<app data>/models` (downloaded or added) and, in debug builds,
//! `katago/models` (from `scripts/fetch-katago.sh`).

use crate::paths::Dirs;
use crate::setup::{Backend, ModelSource, parse_lock};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A net in the catalog. Its URL and SHA-256 are in `katago.lock`.
struct Entry {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    /// Download size in MB, shown before downloading.
    size_mb: u32,
    /// The backend this net is suggested for.
    recommended_for: Option<Backend>,
}

const CATALOG: &[Entry] = &[
    Entry {
        id: "b10",
        label: "Light",
        hint: "For older computers and the processor. Fast and small, still far stronger than most players.",
        size_mb: 11,
        recommended_for: Some(Backend::Cpu),
    },
    Entry {
        id: "b15",
        label: "Balanced",
        hint: "Between Light and Standard in speed and strength.",
        size_mb: 37,
        recommended_for: None,
    },
    Entry {
        id: "b18",
        label: "Standard",
        hint: "The net Kiai ships with. Strong and quick on a graphics card.",
        size_mb: 98,
        recommended_for: Some(Backend::Gpu),
    },
    Entry {
        id: "b28",
        label: "Strongest",
        hint: "KataGo's strongest net. Slow; needs a fast graphics card.",
        size_mb: 271,
        recommended_for: None,
    },
];

/// Lock id and download size of the human net.
pub const HUMAN_ID: &str = "human";
const HUMAN_SIZE_MB: u32 = 99;

/// The net used when nothing else is chosen.
pub const DEFAULT_ID: &str = "b18";
/// The net for the processor; the Linux and Windows installers bring it too.
const LIGHT_ID: &str = "b10";

const LOCK: &str = include_str!("../../scripts/katago.lock");

/// The pinned download of catalog net `id`.
pub fn source(id: &str) -> Option<ModelSource> {
    parse_lock(LOCK, &format!("model-{id}"))
}

/// Where a net file was found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    /// Shipped with the installer.
    Bundled,
    /// Downloaded or added by the user: can be removed.
    User,
    /// Debug builds: `katago/models` from the fetch script.
    Dev,
    /// `KIAI_KATAGO_MODEL` or an absolute path in `engine.toml`.
    External,
}

/// A net file on this computer.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledNet {
    /// File name; the key the UI and `engine.toml` use.
    pub file: String,
    pub path: PathBuf,
    /// The catalog net this file is, if any.
    pub catalog: Option<&'static str>,
    /// Catalog label, or the file name without `.bin.gz`.
    pub label: String,
    pub origin: Origin,
    pub bytes: u64,
}

impl InstalledNet {
    pub fn removable(&self) -> bool {
        self.origin == Origin::User
    }
}

/// A catalog net as the UI shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogNet {
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub size_mb: u32,
    pub file: String,
    pub recommended_for: Option<Backend>,
    pub installed: bool,
}

/// Everything the net section of the engine settings shows.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelsInfo {
    pub catalog: Vec<CatalogNet>,
    /// Installed nets that are not in the catalog (added by the user).
    pub others: Vec<InstalledNet>,
    /// File names of installed nets the user may remove.
    pub removable: Vec<String>,
    /// File name of the net that runs (or would run) with the saved choice.
    pub active: Option<String>,
    /// `KIAI_KATAGO_MODEL` is set and overrides the choice.
    pub env_override: bool,
    pub human: HumanNet,
}

/// The extra net for the human-like opponents.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanNet {
    pub id: &'static str,
    pub file: String,
    pub size_mb: u32,
    pub installed: bool,
    pub removable: bool,
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// KataGo reads `.bin.gz` and `.txt.gz` nets.
fn is_net_file(p: &Path) -> bool {
    let n = file_name(p);
    p.is_file() && (n.ends_with(".bin.gz") || n.ends_with(".txt.gz"))
}

fn catalog_id_for(file: &str) -> Option<&'static str> {
    CATALOG
        .iter()
        .find(|e| source(e.id).is_some_and(|s| s.file_name() == file))
        .map(|e| e.id)
}

fn describe(path: PathBuf, origin: Origin) -> InstalledNet {
    let file = file_name(&path);
    let catalog = catalog_id_for(&file);
    let label = match catalog.and_then(|id| CATALOG.iter().find(|e| e.id == id)) {
        Some(e) => e.label.to_string(),
        None => file
            .trim_end_matches(".gz")
            .trim_end_matches(".bin")
            .trim_end_matches(".txt")
            .to_string(),
    };
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    InstalledNet {
        file,
        path,
        catalog,
        label,
        origin,
        bytes,
    }
}

/// Where downloaded and added nets go.
pub fn user_dir(d: &Dirs) -> PathBuf {
    d.data_dir.join("models")
}

fn search_dirs(d: &Dirs) -> Vec<(PathBuf, Origin)> {
    let mut dirs = Vec::new();
    if let Some(r) = &d.resource_dir {
        dirs.push((r.join("models"), Origin::Bundled));
    }
    dirs.push((user_dir(d), Origin::User));
    if cfg!(debug_assertions) {
        dirs.push((
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../katago/models"),
            Origin::Dev,
        ));
    }
    dirs
}

fn is_human_net(file: &str) -> bool {
    source(HUMAN_ID).is_some_and(|s| s.file_name() == file)
}

/// The human net and where it was found.
fn find_human(d: &Dirs) -> Option<(PathBuf, Origin)> {
    if let Some(p) = std::env::var_os("KIAI_HUMAN_MODEL") {
        return Some((PathBuf::from(p), Origin::External));
    }
    let src = source(HUMAN_ID)?;
    let mut dirs = search_dirs(d);
    if cfg!(debug_assertions) {
        dirs.push((
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../katago/extras"),
            Origin::Dev,
        ));
    }
    dirs.into_iter()
        .map(|(dir, origin)| (dir.join(src.file_name()), origin))
        .find(|(p, _)| p.is_file())
}

/// The human net to load next to the main net, if it is installed.
pub fn human_net(d: &Dirs) -> Option<PathBuf> {
    find_human(d).map(|(p, _)| p)
}

/// Every main net found, first location wins for a file name. Sorted by
/// file name within a location, as before ADR 0008.
pub fn installed(d: &Dirs) -> Vec<InstalledNet> {
    let mut nets: Vec<InstalledNet> = Vec::new();
    for (dir, origin) in search_dirs(d) {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| is_net_file(p) && !is_human_net(&file_name(p)))
            .collect();
        files.sort();
        for p in files {
            let net = describe(p, origin);
            if !nets.iter().any(|n| n.file == net.file) {
                nets.push(net);
            }
        }
    }
    nets
}

/// File name of the light net, if it is installed.
pub fn light(d: &Dirs) -> Option<String> {
    installed(d)
        .into_iter()
        .find(|n| n.catalog == Some(LIGHT_ID))
        .map(|n| n.file)
}

/// The net to run, following the search order in the module docs.
pub fn resolve(d: &Dirs, choice: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("KIAI_KATAGO_MODEL") {
        return Some(PathBuf::from(p));
    }
    let nets = installed(d);
    if let Some(c) = choice.filter(|c| !c.is_empty()) {
        let p = Path::new(c);
        if p.is_absolute() && p.is_file() {
            return Some(p.to_path_buf());
        }
        if let Some(n) = nets.iter().find(|n| n.file == c) {
            return Some(n.path.clone());
        }
        log::warn!("chosen net {c} is not installed; using the default");
    }
    nets.iter()
        .find(|n| n.catalog == Some(DEFAULT_ID))
        .or_else(|| nets.last())
        .map(|n| n.path.clone())
}

/// What the UI shows for the saved choice.
pub fn info(d: &Dirs, choice: Option<&str>) -> ModelsInfo {
    let nets = installed(d);
    let catalog = CATALOG
        .iter()
        .filter_map(|e| {
            let src = source(e.id)?;
            let file = src.file_name().to_string();
            Some(CatalogNet {
                id: e.id,
                label: e.label,
                hint: e.hint,
                size_mb: e.size_mb,
                installed: nets.iter().any(|n| n.file == file),
                file,
                recommended_for: e.recommended_for,
            })
        })
        .collect();
    let mut others: Vec<InstalledNet> = nets
        .iter()
        .filter(|n| n.catalog.is_none())
        .cloned()
        .collect();
    let active = resolve(d, choice);
    // A net outside the search dirs (absolute path or env) still shows up.
    if let Some(p) = &active
        && !nets.iter().any(|n| &n.path == p)
    {
        others.push(describe(p.clone(), Origin::External));
    }
    ModelsInfo {
        catalog,
        removable: nets
            .iter()
            .filter(|n| n.removable())
            .map(|n| n.file.clone())
            .collect(),
        others,
        active: active.as_deref().map(file_name),
        env_override: std::env::var_os("KIAI_KATAGO_MODEL").is_some(),
        human: {
            let found = find_human(d);
            HumanNet {
                id: HUMAN_ID,
                file: source(HUMAN_ID).map_or_else(String::new, |s| s.file_name().to_string()),
                size_mb: HUMAN_SIZE_MB,
                installed: found.is_some(),
                removable: found.is_some_and(|(_, o)| o == Origin::User),
            }
        },
    }
}

/// Copies a net file chosen by the user into the app data dir and returns
/// its file name. Checks that it is a gzip file with a KataGo name. The
/// human net is recognised by its name and becomes the human net.
pub fn add(d: &Dirs, from: &Path) -> Result<String, String> {
    let name = file_name(from);
    if !(name.ends_with(".bin.gz") || name.ends_with(".txt.gz")) {
        return Err("A KataGo net is a .bin.gz (or .txt.gz) file.".into());
    }
    let mut magic = [0u8; 2];
    let ok = std::fs::File::open(from)
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic))
        .is_ok();
    if !ok || magic != [0x1f, 0x8b] {
        return Err(format!(
            "{name} is not a gzip file, so it is not a KataGo net."
        ));
    }
    let dir = user_dir(d);
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Could not create the folder for nets ({e})."))?;
    let dest = dir.join(&name);
    let known = installed(d).iter().any(|n| n.file == name)
        || (is_human_net(&name) && human_net(d).is_some());
    if known {
        return Err(format!("A net named {name} is already installed."));
    }
    std::fs::copy(from, &dest)
        .map_err(|e| format!("Could not copy the net to {} ({e}).", dest.display()))?;
    Ok(name)
}

/// Deletes a downloaded or added net. Bundled nets stay.
pub fn remove(d: &Dirs, file: &str) -> Result<(), String> {
    if is_human_net(file) {
        return match find_human(d) {
            Some((path, Origin::User)) => std::fs::remove_file(path)
                .map_err(|e| format!("Could not delete the human net ({e}).")),
            Some(_) => Err("This human net was not downloaded by Kiai and stays.".into()),
            None => Err("The human net is not installed.".into()),
        };
    }
    let net = installed(d)
        .into_iter()
        .find(|n| n.file == file)
        .ok_or_else(|| format!("{file} is not installed."))?;
    if !net.removable() {
        return Err(format!("{} came with Kiai and stays.", net.label));
    }
    std::fs::remove_file(&net.path).map_err(|e| format!("Could not delete {} ({e}).", net.label))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(name: &str) -> Dirs {
        let root = std::env::temp_dir().join(format!("kiai-models-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Dirs {
            exe_dir: None,
            resource_dir: Some(root.join("res")),
            data_dir: root.join("data"),
        }
    }

    fn put(dir: &Path, name: &str) -> PathBuf {
        std::fs::create_dir_all(dir).unwrap();
        let p = dir.join(name);
        std::fs::write(&p, [0x1f, 0x8b, 0, 0]).unwrap();
        p
    }

    fn catalog_file(id: &str) -> String {
        source(id).unwrap().file_name().to_string()
    }

    /// Only nets in the search dirs of this test (not the dev dir).
    fn local(d: &Dirs) -> Vec<InstalledNet> {
        installed(d)
            .into_iter()
            .filter(|n| n.origin != Origin::Dev)
            .collect()
    }

    #[test]
    fn every_catalog_net_is_pinned() {
        for e in CATALOG {
            let s = source(e.id).unwrap_or_else(|| panic!("model-{} in katago.lock", e.id));
            assert!(s.url.starts_with("https://"), "{}", e.id);
            assert!(s.file_name().ends_with(".bin.gz"));
            assert_eq!(s.sha256.len(), 64);
        }
        assert!(CATALOG.iter().any(|e| e.id == DEFAULT_ID));
        for b in [Backend::Gpu, Backend::Cpu] {
            let n = CATALOG.iter().filter(|e| e.recommended_for == Some(b));
            assert_eq!(n.count(), 1, "one net is suggested for {b:?}");
        }
    }

    #[test]
    fn finds_nets_and_knows_catalog_files() {
        let d = dirs("find");
        put(&user_dir(&d), &catalog_file("b10"));
        put(&user_dir(&d), "my-net.bin.gz");
        put(&user_dir(&d), "half.bin.part");
        put(
            &d.resource_dir.as_ref().unwrap().join("models"),
            &catalog_file("b18"),
        );
        let nets = local(&d);
        assert_eq!(nets.len(), 3, "{nets:?}");
        assert_eq!(nets[0].catalog, Some("b18"));
        assert_eq!(nets[0].origin, Origin::Bundled);
        assert!(!nets[0].removable());
        let mine = nets.iter().find(|n| n.file == "my-net.bin.gz").unwrap();
        assert_eq!((mine.catalog, mine.label.as_str()), (None, "my-net"));
        assert!(mine.removable());
    }

    #[test]
    fn choice_wins_and_falls_back_to_the_default() {
        let d = dirs("resolve");
        let b18 = put(&user_dir(&d), &catalog_file("b18"));
        let b10 = put(&user_dir(&d), &catalog_file("b10"));
        if std::env::var_os("KIAI_KATAGO_MODEL").is_some() {
            return; // the env override wins everywhere
        }
        assert_eq!(resolve(&d, None), Some(b18.clone()), "default net");
        assert_eq!(resolve(&d, Some(&catalog_file("b10"))), Some(b10.clone()));
        assert_eq!(resolve(&d, Some("gone.bin.gz")), Some(b18.clone()));
        let outside = put(&d.data_dir.join("elsewhere"), "x.bin.gz");
        assert_eq!(
            resolve(&d, Some(outside.to_str().unwrap())),
            Some(outside.clone())
        );
        let i = info(&d, Some(outside.to_str().unwrap()));
        assert_eq!(i.active.as_deref(), Some("x.bin.gz"));
        assert!(i.others.iter().any(|n| n.origin == Origin::External));
        let i = info(&d, Some(&catalog_file("b10")));
        assert_eq!(i.active, Some(catalog_file("b10")));
        let b10_entry = i.catalog.iter().find(|c| c.id == "b10").unwrap();
        assert!(b10_entry.installed);
        assert!(!i.catalog.iter().find(|c| c.id == "b28").unwrap().installed);
    }

    #[test]
    fn add_checks_the_file_and_remove_keeps_bundled_nets() {
        let d = dirs("add");
        let src = put(&d.data_dir.join("downloads"), "strong.bin.gz");
        assert_eq!(add(&d, &src).unwrap(), "strong.bin.gz");
        assert!(user_dir(&d).join("strong.bin.gz").is_file());
        assert!(add(&d, &src).is_err(), "same name twice");

        let txt = d.data_dir.join("notes.txt");
        std::fs::write(&txt, b"hello").unwrap();
        assert!(add(&d, &txt).is_err());
        let fake = d.data_dir.join("fake.bin.gz");
        std::fs::write(&fake, b"not gzip").unwrap();
        assert!(add(&d, &fake).is_err());

        remove(&d, "strong.bin.gz").unwrap();
        assert!(!user_dir(&d).join("strong.bin.gz").exists());
        put(
            &d.resource_dir.as_ref().unwrap().join("models"),
            "shipped.bin.gz",
        );
        assert!(remove(&d, "shipped.bin.gz").is_err());
        assert!(remove(&d, "nothing.bin.gz").is_err());
    }

    #[test]
    fn human_net_is_an_extra_not_a_main_net() {
        let d = dirs("human");
        let human = source(HUMAN_ID).expect("pinned").file_name().to_string();
        let file = put(&user_dir(&d), &human);
        assert_eq!(human_net(&d), Some(file.clone()));
        assert!(installed(&d).iter().all(|n| n.file != human));
        let i = info(&d, None);
        assert!(i.human.installed && i.human.removable);
        assert!(i.others.iter().all(|n| n.file != human));
        assert_ne!(i.active.as_deref(), Some(human.as_str()));
        // Not even when engine.toml names it.
        assert_ne!(resolve(&d, Some(&human)), Some(file.clone()));

        remove(&d, &human).unwrap();
        assert!(!file.exists());
        assert!(remove(&d, &human).is_err(), "only Kiai's download");
    }
}
