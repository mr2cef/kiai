//! The real engine: a `katago analysis` child process.

use crate::{AnalysisStream, Engine, EngineError, EngineMessage, Query, Response};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::{mpsc, oneshot, watch};

/// Line KataGo prints on stderr once the model is loaded (and OpenCL tuned).
const READY_MARKER: &str = "ready to begin handling requests";

/// First line on stderr: "KataGo v1.18.1".
const VERSION_PREFIX: &str = "KataGo v";

/// Paths needed to start KataGo.
#[derive(Debug, Clone)]
pub struct KataGoConfig {
    pub binary: PathBuf,
    pub model: PathBuf,
    /// KataGo's net trained on human games, loaded next to `model`.
    pub human_model: Option<PathBuf>,
    pub config: PathBuf,
    /// Working directory (KataGo writes OpenCL tuning data under its home dir).
    pub working_dir: Option<PathBuf>,
}

/// Lifecycle of the KataGo process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineStatus {
    /// Loading the model (first start also tunes OpenCL, can take minutes).
    Starting,
    Ready,
    /// The process ended. Contains the last stderr lines for diagnostics.
    Dead(String),
}

type Tx = mpsc::UnboundedSender<Result<Response, EngineError>>;

struct Pending {
    tx: Tx,
    remaining: usize,
}

#[derive(Default)]
struct Pendings(Mutex<HashMap<String, Pending>>);

impl Pendings {
    fn insert(&self, id: String, p: Pending) {
        self.0.lock().unwrap().insert(id, p);
    }

    fn remove(&self, id: &str) -> Option<Pending> {
        self.0.lock().unwrap().remove(id)
    }

    /// Routes one message to its query.
    fn dispatch(&self, msg: EngineMessage) {
        let mut map = self.0.lock().unwrap();
        match msg {
            EngineMessage::Analysis(r) => {
                let id = r.id.clone();
                let Some(p) = map.get_mut(&id) else { return };
                let is_final = !r.is_during_search;
                let _ = p.tx.send(Ok(*r));
                if is_final {
                    p.remaining = p.remaining.saturating_sub(1);
                    if p.remaining == 0 {
                        map.remove(&id);
                    }
                }
            }
            EngineMessage::NoResults { id, .. } => {
                if let Some(p) = map.get_mut(&id) {
                    p.remaining = p.remaining.saturating_sub(1);
                    if p.remaining == 0 {
                        map.remove(&id);
                    }
                }
            }
            EngineMessage::Error { id, message } => {
                log::warn!("katago error (id {id:?}): {message}");
                if let Some(p) = id.and_then(|i| map.remove(&i)) {
                    let _ = p.tx.send(Err(EngineError::Rejected(message)));
                }
            }
            EngineMessage::Warning { id, message } => {
                log::warn!("katago warning (id {id:?}): {message}");
            }
            EngineMessage::Ack => {}
        }
    }

    /// Fails every open query (process died).
    fn fail_all(&self) {
        for (_, p) in self.0.lock().unwrap().drain() {
            let _ = p.tx.send(Err(EngineError::Died));
        }
    }
}

/// A running `katago analysis` process. Killed when dropped.
pub struct KataGo {
    stdin: mpsc::UnboundedSender<String>,
    pending: Arc<Pendings>,
    status: watch::Receiver<EngineStatus>,
    version: Arc<OnceLock<String>>,
    next_id: AtomicU64,
    shutdown: Mutex<Option<oneshot::Sender<()>>>,
}

impl KataGo {
    /// Starts KataGo. Must be called inside a tokio runtime. Returns as soon
    /// as the process runs; queries sent before it is ready are queued.
    pub fn spawn(cfg: &KataGoConfig) -> Result<Self, EngineError> {
        let mut cmd = Command::new(&cfg.binary);
        cmd.arg("analysis")
            .arg("-config")
            .arg(&cfg.config)
            .arg("-model")
            .arg(&cfg.model);
        if let Some(human) = &cfg.human_model {
            cmd.arg("-human-model").arg(human);
        }
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        if let Some(dir) = &cfg.working_dir {
            cmd.current_dir(dir);
        }
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: no console window popping up next to the app.
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| EngineError::Spawn(format!("{}: {e}", cfg.binary.display())))?;

        let mut stdin = child.stdin.take().expect("piped");
        let stdout = child.stdout.take().expect("piped");
        let stderr = child.stderr.take().expect("piped");

        let pending = Arc::new(Pendings::default());
        let (status_tx, status_rx) = watch::channel(EngineStatus::Starting);
        let status_tx = Arc::new(status_tx);
        let stderr_tail = Arc::new(Mutex::new(Vec::<String>::new()));

        // Writer: one JSON line per query.
        let (stdin_tx, mut stdin_rx) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(line) = stdin_rx.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err()
                    || stdin.write_all(b"\n").await.is_err()
                    || stdin.flush().await.is_err()
                {
                    break;
                }
            }
        });

        // Reader: route responses by id.
        let p = pending.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                match EngineMessage::parse(&line) {
                    Ok(msg) => p.dispatch(msg),
                    Err(e) => log::warn!("unparseable katago output ({e}): {line}"),
                }
            }
            p.fail_all();
        });

        let version = Arc::new(OnceLock::new());

        // Stderr: detect readiness and the version, keep a tail for error reports.
        let st = status_tx.clone();
        let tail = stderr_tail.clone();
        let v = version.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                log::debug!("katago: {line}");
                if let Some(n) = line.strip_prefix(VERSION_PREFIX) {
                    let _ = v.set(n.trim().to_string());
                }
                if line.contains(READY_MARKER) {
                    st.send_replace(EngineStatus::Ready);
                }
                let mut t = tail.lock().unwrap();
                t.push(line);
                if t.len() > 20 {
                    t.remove(0);
                }
            }
        });

        // Supervisor: wait for exit or shutdown.
        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        let p = pending.clone();
        tokio::spawn(async move {
            tokio::select! {
                _ = child.wait() => {}
                _ = shutdown_rx => { let _ = child.kill().await; }
            }
            p.fail_all();
            let tail = stderr_tail.lock().unwrap().join("\n");
            status_tx.send_replace(EngineStatus::Dead(tail));
        });

        Ok(KataGo {
            stdin: stdin_tx,
            pending,
            status: status_rx,
            version,
            next_id: AtomicU64::new(1),
            shutdown: Mutex::new(Some(shutdown_tx)),
        })
    }

    /// Current status.
    pub fn status(&self) -> EngineStatus {
        self.status.borrow().clone()
    }

    /// Such as "1.18.1", once KataGo has said it.
    pub fn version(&self) -> Option<&str> {
        self.version.get().map(String::as_str)
    }

    /// Watch status changes (e.g. to show "tuning GPU…" in the UI).
    pub fn subscribe_status(&self) -> watch::Receiver<EngineStatus> {
        self.status.clone()
    }

    /// Resolves when KataGo is ready, or returns the error if it died.
    pub async fn wait_ready(&self) -> Result<(), EngineError> {
        let mut rx = self.status.clone();
        loop {
            match &*rx.borrow_and_update() {
                EngineStatus::Ready => return Ok(()),
                EngineStatus::Dead(tail) => return Err(EngineError::Spawn(tail.clone())),
                EngineStatus::Starting => {}
            }
            if rx.changed().await.is_err() {
                return Err(EngineError::Died);
            }
        }
    }

    /// Stops the process.
    pub fn shutdown(&self) {
        if let Some(tx) = self.shutdown.lock().unwrap().take() {
            let _ = tx.send(());
        }
    }
}

impl Drop for KataGo {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Engine for KataGo {
    fn analyze(&self, query: Query) -> Result<AnalysisStream, EngineError> {
        if let EngineStatus::Dead(_) = self.status() {
            return Err(EngineError::Died);
        }
        let line = serde_json::to_string(&query).map_err(|e| EngineError::Encode(e.to_string()))?;
        let (tx, rx) = mpsc::unbounded_channel();
        self.pending.insert(
            query.id.clone(),
            Pending {
                tx,
                remaining: query.expected_responses(),
            },
        );
        if self.stdin.send(line).is_err() {
            self.pending.remove(&query.id);
            return Err(EngineError::Died);
        }
        Ok(rx)
    }

    fn terminate(&self, id: &str) {
        if let Some(p) = self.pending.remove(id) {
            let _ = p.tx.send(Err(EngineError::Cancelled));
        }
        let n = self.next_id.fetch_add(1, Ordering::Relaxed);
        let msg = serde_json::json!({
            "id": format!("terminate-{n}"),
            "action": "terminate",
            "terminateId": id,
        });
        let _ = self.stdin.send(msg.to_string());
    }
}
