//! KataGo integration via the JSON analysis engine (`katago analysis`).
//!
//! Process management, query/response types and cancellation live here.
//! Implemented in WP 1.5–1.7, see `docs/DEVELOPMENT_PLAN.md`.

/// Name of the KataGo sidecar binary (without target triple / extension).
pub const SIDECAR_NAME: &str = "katago";

#[cfg(test)]
mod tests {
    #[test]
    fn sidecar_name() {
        assert_eq!(super::SIDECAR_NAME, "katago");
    }
}
