//! KataGo integration via the JSON analysis engine (`katago analysis`).
//!
//! - [`types`]: typed queries and responses
//! - [`Engine`]: the interface the rest of Kiai uses
//! - [`KataGo`]: the real engine (child process)
//! - [`FakeEngine`]: scripted engine for tests

mod compact;
mod fake;
mod katago;
pub mod types;

pub use compact::Compact;
pub use fake::FakeEngine;
pub use katago::{EngineStatus, KataGo, KataGoConfig};
pub use types::{EngineMessage, MoveInfo, Query, Response, RootInfo, RulesSpec};

use thiserror::Error;
use tokio::sync::mpsc;

/// Name of the KataGo sidecar binary (without target triple / extension).
pub const SIDECAR_NAME: &str = "katago";

#[derive(Debug, Clone, PartialEq, Error)]
pub enum EngineError {
    #[error("could not start KataGo: {0}")]
    Spawn(String),
    #[error("KataGo stopped unexpectedly")]
    Died,
    #[error("KataGo rejected the query: {0}")]
    Rejected(String),
    #[error("analysis was cancelled")]
    Cancelled,
    #[error("could not encode query: {0}")]
    Encode(String),
}

/// Stream of results for one query: partial results (`is_during_search`),
/// then one final result per analysed turn. The stream ends after the last
/// final result or after an error.
pub type AnalysisStream = mpsc::UnboundedReceiver<Result<Response, EngineError>>;

/// An analysis engine. Implemented by [`KataGo`] and [`FakeEngine`].
pub trait Engine: Send + Sync {
    /// Starts a query. Results arrive on the returned stream.
    fn analyze(&self, query: Query) -> Result<AnalysisStream, EngineError>;

    /// Stops a running query early. Its stream ends with
    /// [`EngineError::Cancelled`] if no final result was sent yet.
    fn terminate(&self, id: &str);
}

/// Waits for all final results of a stream, sorted by turn number.
pub async fn collect_final(mut stream: AnalysisStream) -> Result<Vec<Response>, EngineError> {
    let mut out = Vec::new();
    while let Some(item) = stream.recv().await {
        let r = item?;
        if !r.is_during_search {
            out.push(r);
        }
    }
    out.sort_by_key(|r| r.turn_number);
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sidecar_name() {
        assert_eq!(super::SIDECAR_NAME, "katago");
    }
}
