//! Friends in one review, over real connections on this computer.

use super::shared::What;
use super::tests::{done, fake, opened, reviewer};
use super::*;
use go_core::{Color, Move, Point};
use net::Network::Local;
use std::time::Duration;

/// Waits until the screen of `r` looks as expected.
async fn until(r: &Reviewer, what: &str, f: impl Fn(&ReviewState) -> bool) -> ReviewState {
    for _ in 0..500 {
        let s = r.state().await.unwrap();
        if f(&s) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("never happened: {what}");
}

/// Both have the same record and look at the same position.
async fn same(a: &Reviewer, b: &Reviewer) {
    for _ in 0..500 {
        let of = async |r: &Reviewer| {
            let i = r.inner.lock().await;
            let source = i.shared.as_ref().map_or(i.active, |s| s.source);
            let review = match source {
                Source::Game => &i.game,
                Source::File => &i.file,
            };
            let review = review.as_ref().unwrap();
            (review.tree.clone(), review.cursor)
        };
        if of(a).await == of(b).await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the copies differ");
}

fn p(x: u8, y: u8) -> Point {
    Point::new(x, y)
}

fn at(x: u8, y: u8) -> Move {
    Move::Play { point: p(x, y) }
}

async fn host(sgf: &str) -> (Reviewer, String) {
    let (h, _) = reviewer(fake()).await;
    opened(&h, sgf).await;
    let code = h.share("Ann", Local).await.unwrap();
    (h, code)
}

async fn guest(code: &str, name: &str) -> Reviewer {
    let (g, _) = reviewer(fake()).await;
    g.join(code, name, Local).await.unwrap();
    g
}

const GAME: &str = "(;SZ[9];B[ee];W[cc];B[gg])";

#[tokio::test(flavor = "multi_thread")]
async fn everybody_sees_and_controls_the_same() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    let b = guest(&code, " ").await;
    let s = until(&a, "three people", |s| {
        s.shared.as_ref().unwrap().people.len() == 3
    })
    .await;
    let names: Vec<_> = s.shared.as_ref().unwrap().people.iter().collect();
    assert_eq!(
        (names[0].name.as_str(), names[1].name.as_str()),
        ("Ann", "Bob")
    );
    assert_eq!(names[2].name, format!("Friend {}", names[2].id));
    assert!(!s.shared.as_ref().unwrap().host && s.source == Source::File);
    assert!(s.nodes.iter().all(|n| n.winrate.is_some()), "with analyses");

    // The guest leads, the others follow.
    a.goto(2).await.unwrap();
    until(&b, "b follows", |s| s.cursor == 2).await;
    until(&h, "the host follows", |s| s.cursor == 2).await;
    until(&a, "and so does a", |s| s.cursor == 2).await;
    a.play(at(4, 5)).await.unwrap();
    let s = until(&b, "a's move, analysed by the host", |s| {
        s.nodes.len() == 5 && s.nodes[4].winrate.is_some()
    })
    .await;
    assert_eq!(s.cursor, 4);
    let did = s.shared.unwrap().did.unwrap();
    assert_eq!((did.name.as_str(), did.what), ("Bob", What::Played));
    same(&h, &a).await;
    same(&h, &b).await;

    // All at once: the order may be any, but it is the same for all.
    for i in 0..9 {
        for (r, y) in [(&h, 0), (&a, 7), (&b, 8)] {
            r.change(Change::Mark {
                node: 1,
                point: p(i, y),
                mark: go_core::markup::Mark::Circle,
            })
            .await
            .unwrap();
        }
    }
    a.goto(1).await.unwrap();
    for r in [&h, &a, &b] {
        until(r, "all marks", |s| {
            s.cursor == 1 && s.markup.marks.len() == 27
        })
        .await;
    }
    same(&h, &a).await;
    same(&h, &b).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn undo_takes_back_only_ones_own_changes() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    let name = |node, text: &str| Change::Name {
        node,
        text: text.into(),
    };
    a.change(name(1, "from Bob")).await.unwrap();
    until(&h, "Bob's name", |s| s.nodes[1].name.is_some()).await;
    h.change(name(2, "from Ann")).await.unwrap();
    until(&a, "Ann's name", |s| {
        s.nodes[2].name.is_some() && s.can_undo
    })
    .await;
    a.undo().await.unwrap();
    let s = until(&h, "Bob's is gone", |s| s.nodes[1].name.is_none()).await;
    assert_eq!(s.nodes[2].name.as_deref(), Some("from Ann"));
    until(&a, "nothing left to undo", |s| !s.can_undo && s.can_redo).await;
    a.redo().await.unwrap();
    until(&h, "Bob's is back", |s| s.nodes[1].name.is_some()).await;
    same(&h, &a).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_can_try_something_alone() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    a.alone(true, false).await.unwrap();
    until(&h, "Bob is away", |s| {
        s.shared.as_ref().unwrap().people[1].away
    })
    .await;
    a.goto(1).await.unwrap();
    a.play(at(0, 5)).await.unwrap();
    let s = done(&a).await;
    assert_eq!((s.cursor, s.nodes.len()), (4, 5));
    assert!(s.nodes[4].winrate.is_some(), "by the guest's own KataGo");
    // Nobody else notices, and the others go on.
    h.goto(3).await.unwrap();
    h.play(at(7, 7)).await.unwrap();
    assert_eq!(h.state().await.unwrap().nodes[4].parent, Some(3));
    assert_eq!(a.state().await.unwrap().cursor, 4);
    // Back, with what was tried.
    a.alone(false, true).await.unwrap();
    let s = until(&h, "Bob's line", |s| s.nodes.len() == 6).await;
    assert_eq!((s.nodes[5].parent, s.cursor), (Some(1), 5));
    until(&a, "Bob is back", |s| s.cursor == 5).await;
    same(&h, &a).await;
    // The host can do the same; without sharing, nothing stays.
    h.alone(true, false).await.unwrap();
    h.play(at(8, 8)).await.unwrap();
    a.goto(2).await.unwrap();
    until(&a, "goes on without the host", |s| s.cursor == 2).await;
    assert_eq!(h.state().await.unwrap().nodes.len(), 7);
    h.alone(false, false).await.unwrap();
    let s = h.state().await.unwrap();
    assert_eq!((s.nodes.len(), s.cursor), (6, 2));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_comment_belongs_to_whoever_is_writing_it() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    a.act(Action::Writing { node: Some(1) }).await.unwrap();
    until(&h, "Bob writes", |s| {
        s.shared.as_ref().unwrap().people[1].writing == Some(1)
    })
    .await;
    let comment = |node| Change::Comment {
        node,
        text: "Hi".into(),
    };
    let e = h.change(comment(1)).await.unwrap_err();
    assert!(e.to_string().contains("Bob"), "{e}");
    h.change(comment(2)).await.unwrap();
    a.change(comment(1)).await.unwrap();
    a.act(Action::Writing { node: None }).await.unwrap();
    until(&h, "done", |s| {
        s.nodes[1].comment.is_some() && s.shared.as_ref().unwrap().people[1].writing.is_none()
    })
    .await;
    h.change(comment(1)).await.unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_can_hide_the_analysis() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    assert!(a.show_analysis(false).await.is_err());
    h.show_analysis(false).await.unwrap();
    let hidden = |s: &ReviewState| {
        s.ownership.is_none()
            && s.suggestion.is_none()
            && s.nodes
                .iter()
                .all(|n| n.winrate.is_none() && n.score_lead.is_none() && n.rating.is_none())
    };
    until(&a, "hidden for the guest", hidden).await;
    assert!(hidden(&h.state().await.unwrap()));
    h.show_analysis(true).await.unwrap();
    until(&a, "shown again", |s| s.nodes[1].winrate.is_some()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn guests_come_back_and_keep_their_copy() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    a.leave().await.unwrap();
    let s = a.state().await.unwrap();
    assert!(s.shared.is_none());
    until(&h, "Bob left", |s| {
        s.shared.as_ref().unwrap().people.len() == 1
    })
    .await;
    h.change(Change::Delete { node: 3 }).await.unwrap();
    h.play(at(0, 5)).await.unwrap();
    // A removed variation keeps the ids of the others in place.
    a.join(&code, "Bob", Local).await.unwrap();
    same(&h, &a).await;

    // The host opens another record: the guests go along.
    opened(&h, "(;SZ[13];B[aa])").await;
    until(&a, "the other record", |s| s.info.size == 13).await;
    same(&h, &a).await;

    h.leave().await.unwrap();
    let s = until(&a, "it is over", |s| !s.shared.as_ref().unwrap().connected).await;
    assert_eq!(s.nodes.len(), 2);
    // Alone now, and everything still works.
    a.play(at(3, 3)).await.unwrap();
    a.undo().await.unwrap();
    assert!(guest_fails(&code).await);
}

async fn guest_fails(code: &str) -> bool {
    let (g, _) = reviewer(fake()).await;
    let joined = tokio::time::timeout(Duration::from_secs(3), g.join(code, "x", Local));
    !matches!(joined.await, Ok(Ok(_)))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_game_can_be_shared() {
    let (h, _) = reviewer(fake()).await;
    let session = h.session.clone();
    session
        .new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    h.open_game().await.unwrap();
    let code = h.share("", Local).await.unwrap();
    let a = guest(&code, "Bob").await;
    session.play(p(4, 4)).await.unwrap();
    for _ in 0..200 {
        if session.current_game().await.unwrap().game.moves().count() == 2 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    h.open_game().await.unwrap();
    let s = until(&a, "both moves", |s| s.nodes.len() == 3 && s.cursor == 2).await;
    assert_eq!(s.stones[4][4], Some(Color::Black));
    same(&h, &a).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_action_changes_nothing() {
    let (h, code) = host(GAME).await;
    let a = guest(&code, "Bob").await;
    a.goto(1).await.unwrap();
    until(&a, "move 1", |s| s.cursor == 1).await;
    a.play(at(4, 4)).await.unwrap(); // occupied
    a.goto(99).await.unwrap();
    a.goto(2).await.unwrap();
    until(&a, "still connected", |s| s.cursor == 2).await;
    same(&h, &a).await;
    assert_eq!(h.state().await.unwrap().nodes.len(), 4);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friends_review_takes_the_place_of_the_file() {
    let (h, code) = host(GAME).await;
    let engine = fake();
    let (g, _) = reviewer(engine.clone()).await;
    opened(&g, "(;SZ[13];B[aa])").await;
    let asked = engine.queries().len();
    g.join(&code, "Bob", Local).await.unwrap();
    let s = g.state().await.unwrap();
    assert_eq!((s.source, s.info.size, s.file), (Source::File, 9, None));
    assert!(s.unsaved.file, "the copy is in no file");
    g.play(at(0, 5)).await.unwrap();
    until(&g, "the host's analysis", |s| {
        s.nodes.len() == 5 && s.nodes[4].winrate.is_some()
    })
    .await;
    g.show(Source::File).await.unwrap();
    done(&g).await;
    assert_eq!(engine.queries().len(), asked, "KataGo runs at the host");
    // Opening something else leaves the friends.
    opened(&g, "(;SZ[13];B[aa])").await;
    assert!(g.state().await.unwrap().shared.is_none());
    until(&h, "Bob left", |s| {
        s.shared.as_ref().unwrap().people.len() == 1
    })
    .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shared_board_is_not_turned() {
    use go_core::transform::Transform;
    let (h, code) = host("(;SZ[9];B[aa])").await;
    let g = guest(&code, "Anna").await;
    let how = Transform::TurnLeft;
    for r in [&h, &g] {
        assert!(r.change(Change::Transform { how }).await.is_err());
    }
    same(&h, &g).await;
}
