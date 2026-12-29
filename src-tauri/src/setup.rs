//! Engine setup: which KataGo backend and net to run (`engine.toml`), and
//! downloading a net.
//!
//! Net URLs and SHA-256 come from `scripts/katago.lock` (embedded at
//! compile time, see `models.rs`), the same pins the fetch scripts use. A download is written
//! to `<name>.part` and only renamed to its final name once the checksum
//! matches, so a broken or tampered file is never loaded.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// Which KataGo build to run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    /// OpenCL (or Metal on macOS via Homebrew): fast, needs a GPU driver.
    Gpu,
    /// Eigen: runs everywhere, several times slower.
    Cpu,
}

/// Contents of `engine.toml` in the app config dir. Its absence marks the
/// first start.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineSettings {
    pub backend: Backend,
    /// The chosen net: a file name among the installed nets, or an absolute
    /// path. `None`: the default net (ADR 0008).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The computer may have frozen while KataGo started on the graphics
    /// card (ADR 0014). The engine settings warn about it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gpu_froze: bool,
}

impl EngineSettings {
    /// What the wizard offers: the processor, which works everywhere. macOS
    /// has no KataGo for it.
    pub fn first_start(available: &[Backend]) -> Self {
        EngineSettings {
            backend: if available.contains(&Backend::Cpu) {
                Backend::Cpu
            } else {
                Backend::Gpu
            },
            model: None,
            gpu_froze: false,
        }
    }

    /// The settings after a freeze on the graphics card: the processor, with
    /// the `light` net if it is installed, as others are too slow there.
    /// `None` if there is no KataGo for the processor.
    pub fn after_freeze(self, available: &[Backend], light: Option<String>) -> Option<Self> {
        available.contains(&Backend::Cpu).then_some(EngineSettings {
            backend: Backend::Cpu,
            model: light.or(self.model),
            gpu_froze: true,
        })
    }
}

const SETTINGS_FILE: &str = "engine.toml";

/// `None` on first start (no file yet) or if the file is unreadable.
pub fn load_settings(config_dir: &Path) -> Option<EngineSettings> {
    let text = std::fs::read_to_string(config_dir.join(SETTINGS_FILE)).ok()?;
    match toml::from_str(&text) {
        Ok(s) => Some(s),
        Err(e) => {
            log::warn!("{SETTINGS_FILE}: {e}");
            None
        }
    }
}

pub fn save_settings(config_dir: &Path, s: &EngineSettings) -> Result<(), String> {
    let fail = |e: &dyn std::fmt::Display| format!("Could not save the engine settings ({e}).");
    std::fs::create_dir_all(config_dir).map_err(|e| fail(&e))?;
    let text = toml::to_string(s).map_err(|e| fail(&e))?;
    std::fs::write(config_dir.join(SETTINGS_FILE), text).map_err(|e| fail(&e))
}

/// A pinned download.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSource {
    pub url: String,
    pub sha256: String,
}

impl ModelSource {
    pub fn file_name(&self) -> &str {
        self.url.rsplit('/').next().unwrap_or("model.bin.gz")
    }
}

pub(crate) fn parse_lock(text: &str, key: &str) -> Option<ModelSource> {
    text.lines()
        .map(str::split_whitespace)
        .find_map(|mut f| match (f.next(), f.next(), f.next()) {
            (Some(k), Some(sha), Some(url)) if k == key => Some(ModelSource {
                url: url.into(),
                sha256: sha.into(),
            }),
            _ => None,
        })
}

/// A file being downloaded: written to `<dest>.part` and hashed on the way.
pub struct VerifiedFile {
    part: PathBuf,
    dest: PathBuf,
    file: std::fs::File,
    hasher: Sha256,
    pub written: u64,
}

impl VerifiedFile {
    pub fn create(dest: PathBuf) -> Result<Self, String> {
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("Could not create {} ({e}).", dir.display()))?;
        }
        let part = dest.with_extension("part");
        let file = std::fs::File::create(&part)
            .map_err(|e| format!("Could not create {} ({e}).", part.display()))?;
        Ok(VerifiedFile {
            part,
            dest,
            file,
            hasher: Sha256::new(),
            written: 0,
        })
    }

    pub fn write(&mut self, chunk: &[u8]) -> Result<(), String> {
        self.hasher.update(chunk);
        self.written += chunk.len() as u64;
        self.file
            .write_all(chunk)
            .map_err(|e| format!("Could not write the download ({e})."))
    }

    /// Moves the file into place if its SHA-256 is `expected` (hex);
    /// otherwise deletes it.
    pub fn finish(self, expected: &str) -> Result<PathBuf, String> {
        let VerifiedFile {
            part,
            dest,
            mut file,
            hasher,
            ..
        } = self;
        let flushed = file.flush().and_then(|()| file.sync_all());
        drop(file);
        let got: String = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        if let Err(e) = flushed {
            let _ = std::fs::remove_file(&part);
            return Err(format!("Could not write the download ({e})."));
        }
        if !got.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&part);
            return Err(format!(
                "the download is damaged (checksum {got}, expected {expected}). Please try again."
            ));
        }
        std::fs::rename(&part, &dest)
            .map_err(|e| format!("Could not move the download into place ({e})."))?;
        Ok(dest)
    }

    /// Stops the download and deletes the partial file.
    pub fn abort(self) {
        drop(self.file);
        let _ = std::fs::remove_file(&self.part);
    }
}

/// Error text of a download stopped with [`download`]'s `cancel` flag.
pub const CANCELLED: &str = "download cancelled";

/// Downloads `src` into `dir`, reporting `(bytes so far, total if known)`.
/// Setting `cancel` stops it and leaves nothing behind.
pub async fn download(
    src: &ModelSource,
    dir: &Path,
    cancel: &AtomicBool,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf, String> {
    let net = |e: reqwest::Error| format!("download failed: {e}");
    let mut resp = reqwest::get(&src.url)
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(net)?;
    let total = resp.content_length();
    let mut file = VerifiedFile::create(dir.join(src.file_name()))?;
    loop {
        if cancel.load(Ordering::SeqCst) {
            file.abort();
            return Err(CANCELLED.into());
        }
        let chunk = match resp.chunk().await {
            Ok(Some(c)) => c,
            Ok(None) => break,
            Err(e) => {
                file.abort();
                return Err(net(e));
            }
        };
        if let Err(e) = file.write(&chunk) {
            file.abort();
            return Err(e);
        }
        progress(file.written, total);
    }
    file.finish(&src.sha256)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kiai-setup-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn sha_hex(data: &[u8]) -> String {
        Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    #[test]
    fn lock_lines_parse() {
        let m = parse_lock("# x\nfoo abc http://a/b.bin.gz\n", "foo").unwrap();
        assert_eq!(m.file_name(), "b.bin.gz");
        assert_eq!(parse_lock("# x\nfoo abc http://a/b.bin.gz\n", "bar"), None);
    }

    #[test]
    fn settings_round_trip_and_first_start() {
        let d = tmp("settings");
        assert_eq!(load_settings(&d), None, "first start");
        let s = EngineSettings {
            backend: Backend::Cpu,
            model: None,
            gpu_froze: true,
        };
        save_settings(&d, &s).unwrap();
        assert_eq!(load_settings(&d), Some(s));
        let s = EngineSettings {
            backend: Backend::Gpu,
            model: Some("light.bin.gz".into()),
            gpu_froze: false,
        };
        save_settings(&d, &s).unwrap();
        assert_eq!(load_settings(&d), Some(s));
        std::fs::write(d.join(SETTINGS_FILE), "backend = \"cpu\"").unwrap();
        assert_eq!(
            load_settings(&d).map(|s| s.model),
            Some(None),
            "files from before ADR 0008 load"
        );
        std::fs::write(d.join(SETTINGS_FILE), "backend = \"quantum\"").unwrap();
        assert_eq!(load_settings(&d), None, "invalid file = ask again");
    }

    #[test]
    fn the_processor_is_the_default_where_it_exists() {
        let both = [Backend::Gpu, Backend::Cpu];
        assert_eq!(EngineSettings::first_start(&both).backend, Backend::Cpu);
        let mac = [Backend::Gpu];
        assert_eq!(EngineSettings::first_start(&mac).backend, Backend::Gpu);
    }

    #[test]
    fn a_choice_of_the_graphics_card_survives_the_update() {
        let d = tmp("update");
        std::fs::write(d.join(SETTINGS_FILE), "backend = \"gpu\"").unwrap();
        let s = load_settings(&d).unwrap();
        assert_eq!((s.backend, s.gpu_froze), (Backend::Gpu, false));
    }

    #[test]
    fn a_freeze_switches_to_the_processor() {
        let s = EngineSettings {
            backend: Backend::Gpu,
            model: Some("big.bin.gz".into()),
            gpu_froze: false,
        };
        let both = [Backend::Gpu, Backend::Cpu];
        let light = s.clone().after_freeze(&both, Some("light.bin.gz".into()));
        let light = light.unwrap();
        assert_eq!(light.backend, Backend::Cpu);
        assert_eq!(light.model.as_deref(), Some("light.bin.gz"));
        assert!(light.gpu_froze);
        let kept = s.clone().after_freeze(&both, None).unwrap();
        assert_eq!(kept.model.as_deref(), Some("big.bin.gz"));
        assert_eq!(s.after_freeze(&[Backend::Gpu], None), None, "macOS");
    }

    #[test]
    fn verified_file_checks_the_hash() {
        let d = tmp("verify");
        let mut f = VerifiedFile::create(d.join("ok.bin.gz")).unwrap();
        f.write(b"hello ").unwrap();
        f.write(b"world").unwrap();
        let p = f.finish(&sha_hex(b"hello world")).unwrap();
        assert_eq!(std::fs::read(p).unwrap(), b"hello world");

        let mut f = VerifiedFile::create(d.join("bad.bin.gz")).unwrap();
        f.write(b"tampered").unwrap();
        assert!(f.finish(&sha_hex(b"original")).is_err());
        assert!(!d.join("bad.bin.gz").exists());
        assert!(!d.join("bad.part").exists(), "partial file removed");
    }

    /// Serves `body` once over plain HTTP on localhost.
    async fn serve_once(body: &'static [u8]) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf).await;
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            sock.write_all(head.as_bytes()).await.unwrap();
            sock.write_all(body).await.unwrap();
        });
        format!("http://{addr}/nets/test.bin.gz")
    }

    #[tokio::test]
    async fn downloads_with_progress_and_verification() {
        const BODY: &[u8] = &[7u8; 50_000];
        let d = tmp("download");
        let src = ModelSource {
            url: serve_once(BODY).await,
            sha256: sha_hex(BODY),
        };
        let mut seen = Vec::new();
        let no = AtomicBool::new(false);
        let p = download(&src, &d, &no, |n, total| seen.push((n, total)))
            .await
            .unwrap();
        assert_eq!(p, d.join("test.bin.gz"));
        assert_eq!(std::fs::read(&p).unwrap().len(), BODY.len());
        assert_eq!(seen.last(), Some(&(50_000, Some(50_000))));

        let bad = ModelSource {
            url: serve_once(BODY).await,
            sha256: sha_hex(b"something else"),
        };
        let d2 = tmp("download-bad");
        assert!(download(&bad, &d2, &no, |_, _| {}).await.is_err());
        assert!(
            std::fs::read_dir(&d2).unwrap().next().is_none(),
            "nothing left behind"
        );

        let stop = AtomicBool::new(true);
        let src = ModelSource {
            url: serve_once(BODY).await,
            sha256: sha_hex(BODY),
        };
        let d3 = tmp("download-cancel");
        let e = download(&src, &d3, &stop, |_, _| {}).await.unwrap_err();
        assert_eq!(e, CANCELLED);
        assert!(std::fs::read_dir(&d3).unwrap().next().is_none());
    }

    /// WP 2.8 acceptance, minus the UI: a fresh data dir without a model,
    /// download the pinned net, then KataGo (CPU build) runs with it. Run with:
    /// `cargo test -p kiai -- --ignored fresh_install --nocapture`
    /// (needs network and `scripts/fetch-katago.sh --cpu`).
    #[tokio::test(flavor = "multi_thread")]
    #[ignore]
    async fn fresh_install_downloads_model_and_runs_on_cpu() {
        use engine::{Engine, Query, collect_final};
        let data = tmp("fresh");
        let d = crate::paths::Dirs {
            exe_dir: None,
            resource_dir: None,
            data_dir: data.clone(),
        };
        let src = crate::models::source("b10").unwrap();
        let mut last = 0;
        let no = AtomicBool::new(false);
        let path = download(&src, &crate::models::user_dir(&d), &no, |n, _| last = n)
            .await
            .unwrap();
        eprintln!("downloaded {last} bytes to {}", path.display());
        let cfg =
            crate::paths::katago_config(&d, Backend::Cpu, Some(src.file_name()), false).unwrap();
        assert_eq!(cfg.model, path, "the downloaded net is used");
        let kg = engine::KataGo::spawn(&cfg).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(300), kg.wait_ready())
            .await
            .unwrap()
            .unwrap();
        let game = go_core::Game::new(9, 7.0).unwrap();
        let r = collect_final(kg.analyze(Query::for_game("t", &game).visits(20)).unwrap())
            .await
            .unwrap();
        eprintln!("CPU KataGo suggests {}", r[0].best().unwrap().mv);
        kg.shutdown();
        let _ = std::fs::remove_dir_all(&data);
    }
}
