//! Tests against a real KataGo. Ignored by default (needs binary, model, GPU/CPU time).
//!
//! Run: `cargo test -p engine -- --ignored`
//! Paths default to the repo layout produced by `scripts/fetch-katago.sh`;
//! override with KIAI_KATAGO_BIN, KIAI_KATAGO_MODEL, KIAI_KATAGO_CONFIG.

use engine::{Engine, EngineError, KataGo, KataGoConfig, Query, collect_final};
use go_core::{Game, Point};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn config() -> KataGoConfig {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let binary = env("KIAI_KATAGO_BIN").unwrap_or_else(|| {
        std::fs::read_dir(root().join("src-tauri/binaries"))
            .expect("run scripts/fetch-katago.sh")
            .flatten()
            .map(|e| e.path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("katago-")
            })
            .expect("no katago binary")
    });
    let model = env("KIAI_KATAGO_MODEL").unwrap_or_else(|| {
        std::fs::read_dir(root().join("katago/models"))
            .expect("no katago/models")
            .flatten()
            .map(|e| e.path())
            .find(|p| p.to_string_lossy().ends_with(".bin.gz"))
            .expect("no model")
    });
    let config = env("KIAI_KATAGO_CONFIG")
        .unwrap_or_else(|| root().join("src-tauri/resources/analysis.cfg"));
    KataGoConfig {
        binary,
        model,
        human_model: None,
        config,
        working_dir: None,
    }
}

async fn ready_engine() -> KataGo {
    let kg = KataGo::spawn(&config()).unwrap();
    tokio::time::timeout(Duration::from_secs(600), kg.wait_ready())
        .await
        .expect("katago not ready in time")
        .unwrap();
    kg
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn analyzes_before_and_after_a_move() {
    let kg = ready_engine().await;
    let mut g = Game::new(9, 7.0).unwrap();
    g.play(Point::new(4, 4)).unwrap();
    let q = Query::for_game("live1", &g).turns(vec![0, 1]).visits(30);
    let out = collect_final(kg.analyze(q).unwrap()).await.unwrap();
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].turn_number, 0);
    assert_eq!(out[0].root_info.to_move(), go_core::Color::Black);
    assert_eq!(out[1].root_info.to_move(), go_core::Color::White);
    assert!(out[1].best().is_some());
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn concurrent_queries_are_routed_by_id() {
    let kg = ready_engine().await;
    let g = Game::new(9, 7.0).unwrap();
    let a = kg.analyze(Query::for_game("a", &g).visits(10)).unwrap();
    let b = kg.analyze(Query::for_game("b", &g).visits(10)).unwrap();
    let (ra, rb) = tokio::join!(collect_final(a), collect_final(b));
    assert_eq!(ra.unwrap()[0].id, "a");
    assert_eq!(rb.unwrap()[0].id, "b");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn terminate_cancels_and_invalid_query_is_rejected() {
    let kg = ready_engine().await;
    let g = Game::new(19, 7.5).unwrap();
    let s = kg
        .analyze(Query::for_game("long", &g).visits(1_000_000))
        .unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    kg.terminate("long");
    assert_eq!(collect_final(s).await, Err(EngineError::Cancelled));

    let mut bad = Query::for_game("bad", &g);
    bad.board_x_size = 0;
    let r = collect_final(kg.analyze(bad).unwrap()).await;
    assert!(matches!(r, Err(EngineError::Rejected(_))), "{r:?}");

    // Engine still works afterwards.
    let ok = collect_final(kg.analyze(Query::for_game("ok", &g).visits(5)).unwrap()).await;
    assert!(ok.is_ok());
}
