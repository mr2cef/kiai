use super::save::*;
use super::*;
use crate::session::{EventSink, Timing};
use coach::FeedbackConfig;
use engine::{FakeEngine, MoveInfo, RootInfo};
use engine::{Query, Response};
use go_core::{Color, Game, Move, Point, markup};
use std::sync::Mutex as StdMutex;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Recorder(StdMutex<Vec<Event>>);
impl EventSink for Recorder {
    fn emit(&self, e: Event) {
        self.0.lock().unwrap().push(e);
    }
}

/// Black's score lead after turn `t`: every move at the 1-1 point
/// ("A9"/"aa" on 9x9) loses 5 points for its player; anything else is even.
pub(super) fn fake() -> FakeEngine {
    FakeEngine::new(|q: &Query| {
        let played: Vec<&str> = q.moves.iter().map(|m| m[1].as_str()).collect();
        Ok(q.analyze_turns
            .clone()
            .unwrap()
            .iter()
            .map(|&t| {
                let lead: f64 = played[..t]
                    .iter()
                    .enumerate()
                    .filter(|(_, m)| **m == "A9")
                    .map(|(i, _)| if q.moves[i][0] == "B" { -5.0 } else { 5.0 })
                    .sum();
                let to_move = q.moves.get(t).map_or_else(
                    || if t % 2 == 0 { "B" } else { "W" }.to_string(),
                    |m| m[0].clone(),
                );
                Response {
                    id: String::new(),
                    turn_number: t,
                    is_during_search: false,
                    move_infos: vec![MoveInfo {
                        mv: "E5".into(),
                        visits: 50,
                        winrate: 0.5,
                        score_lead: lead,
                        prior: 0.3,
                        order: 0,
                        pv: vec!["E5".into(), "C3".into()],
                    }],
                    root_info: RootInfo {
                        winrate: 0.5,
                        score_lead: lead,
                        visits: 50,
                        current_player: to_move,
                    },
                    policy: None,
                    human_policy: None,
                    ownership: q.include_ownership.then(|| vec![0.5; 81]),
                }
            })
            .collect())
    })
}

/// What the user does, and the screen after it.
impl Reviewer {
    async fn acted(&self, a: Action) -> Result<ReviewState, ReviewError> {
        self.act(a).await?;
        self.state().await
    }
    pub(super) async fn goto(&self, node: usize) -> Result<ReviewState, ReviewError> {
        self.acted(Action::Goto { node }).await
    }
    pub(super) async fn play(&self, mv: Move) -> Result<ReviewState, ReviewError> {
        let node = self.state().await?.cursor;
        self.acted(Action::Play { node, mv }).await
    }
    pub(super) async fn change(&self, change: Change) -> Result<ReviewState, ReviewError> {
        self.acted(Action::Change { change }).await
    }
    pub(super) async fn undo(&self) -> Result<ReviewState, ReviewError> {
        self.acted(Action::Undo).await
    }
    pub(super) async fn redo(&self) -> Result<ReviewState, ReviewError> {
        self.acted(Action::Redo).await
    }
    pub(super) async fn open_game(&self) -> Result<ReviewState, ReviewError> {
        self.show(Source::Game).await?;
        self.state().await
    }
}

pub(super) async fn reviewer(engine: FakeEngine) -> (Reviewer, Arc<Recorder>) {
    let rec = Arc::new(Recorder::default());
    let s = Session::new(
        rec.clone(),
        FeedbackConfig::default(),
        Timing {
            ai_delay: Duration::ZERO,
            ..Timing::default()
        },
    );
    s.set_engine(Arc::new(engine)).await;
    (Reviewer::new(s), rec)
}

fn rec_last_review(rec: &Recorder) -> ReviewState {
    rec.0
        .lock()
        .unwrap()
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Review(s) => Some((**s).clone()),
            _ => None,
        })
        .expect("a review event")
}

pub(super) async fn done(r: &Reviewer) -> ReviewState {
    for _ in 0..500 {
        let s = r.state().await.unwrap();
        if !s.progress.running {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("analysis did not finish");
}

const GAME: &[u8] = b"(;GM[1]FF[4]SZ[9]KM[7]PB[Alice]PW[Bob]C[Game comment]\
    ;B[ee];W[aa]C[Ouch];B[cc](;W[gg];B[gc])(;W[cg]))";

#[tokio::test]
async fn analyses_main_line_and_rates_both_players() {
    let engine = fake();
    let probe = engine.clone();
    let (r, rec) = reviewer(engine.clone()).await;
    let tree = sgf::parse(GAME).unwrap().remove(0);
    r.open(tree, None, None).await.unwrap();
    let s = done(&r).await;
    assert_eq!(probe.queries().len(), 1, "one query for the main line");
    assert_eq!(
        probe.queries()[0].analyze_turns,
        Some(vec![0, 1, 2, 3, 4, 5])
    );
    assert_eq!(s.main_line.len(), 6);
    assert_eq!((s.progress.done, s.progress.total), (6, 6));
    let aa = &s.nodes[s.main_line[2]];
    assert_eq!(aa.gtp.as_deref(), Some("A9"));
    let r2 = aa.rating.as_ref().unwrap();
    assert_eq!(r2.player, Color::White);
    assert_eq!(r2.grade, coach::Grade::Blunder, "5 points on 9x9");
    assert_eq!(aa.comment.as_deref(), Some("Ouch"));
    let [b, w] = &s.summary;
    assert_eq!((b.moves, w.moves), (3, 2));
    assert_eq!(w.biggest_mistakes[0].move_number, 2);
    assert!(b.accuracy.unwrap() > w.accuracy.unwrap());
    assert!(s.ownership.is_some(), "root position has ownership");
    tokio::time::sleep(Duration::from_millis(10)).await;
    let last = rec_last_review(&rec);
    assert!(
        !last.progress.running,
        "the UI learns that the analysis ended"
    );
    assert_eq!(s.suggestion.as_ref().unwrap().gtp, "E5");
}

#[tokio::test]
async fn variations_are_added_followed_and_analysed_alone() {
    let engine = fake();
    let probe = engine.clone();
    let (r, _) = reviewer(engine.clone()).await;
    r.open(sgf::parse(GAME).unwrap().remove(0), None, None)
        .await
        .unwrap();
    let s = done(&r).await;
    let after_b3 = s.main_line[3];
    r.goto(after_b3).await.unwrap();
    // W[gg] exists as the main line: followed, no new node.
    let s = r
        .play(Move::Play {
            point: Point::new(6, 6),
        })
        .await
        .unwrap();
    assert_eq!(s.cursor, s.main_line[4]);
    assert_eq!(s.nodes.len(), 7);
    // A new variation from the same position.
    r.goto(after_b3).await.unwrap();
    let s = r
        .play(Move::Play {
            point: Point::new(4, 2),
        })
        .await
        .unwrap();
    let new = s.cursor;
    assert_eq!(s.nodes.len(), 8);
    assert_eq!(s.nodes[after_b3].children.len(), 3);
    let s = done(&r).await;
    assert_eq!(
        probe.queries().last().unwrap().analyze_turns,
        Some(vec![4]),
        "only the new position"
    );
    assert!(s.nodes[new].rating.is_some());
    assert_eq!(s.line.last(), Some(&new));
    // Illegal: occupied point.
    assert!(
        r.play(Move::Play {
            point: Point::new(4, 4)
        })
        .await
        .is_err()
    );
    // Promote and delete.
    let s = r.change(Change::MakeMain { node: new }).await.unwrap();
    assert_eq!(s.nodes[after_b3].children[0], new);
    assert_eq!(s.main_line.last(), Some(&new));
    let s = r.change(Change::Delete { node: new }).await.unwrap();
    assert_eq!(s.cursor, after_b3, "cursor leaves the deleted branch");
    assert_eq!(s.nodes[after_b3].children.len(), 2);
}

#[tokio::test]
async fn save_keeps_comments_and_adds_ratings_once() {
    let (r, _) = reviewer(fake()).await;
    r.open(sgf::parse(GAME).unwrap().remove(0), None, None)
        .await
        .unwrap();
    done(&r).await;
    let dir = std::env::temp_dir().join(format!("kiai-review-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("g.sgf");
    let path = path.to_str().unwrap();
    r.save(path).await.unwrap();
    r.save(path).await.unwrap(); // twice: no duplicated text
    let t = sgf::parse(&std::fs::read(path).unwrap()).unwrap().remove(0);
    let aa = &t.nodes[t.main_line()[2]];
    let c = aa.get("C").unwrap();
    assert!(c.starts_with("Ouch\n\n[Kiai] W A9: Blunder"), "{c}");
    assert_eq!(c.matches("[Kiai]").count(), 1);
    assert_eq!(aa.get("KG"), Some("blunder"));
    assert_eq!(aa.get("V"), Some("5.0"));
    assert_eq!(t.root().get("PB"), Some("Alice"));
    assert_eq!(t.root().get("C"), Some("Game comment"));
    assert_eq!(
        t.nodes[t.main_line()[3]].children.len(),
        2,
        "variations kept"
    );
    // Reopened: the generated text is not shown as the user's comment.
    r.open_file(path).await.unwrap();
    let s = r.state().await.unwrap();
    assert_eq!(s.games.len(), 1);
    assert_eq!(s.nodes[s.main_line[2]].comment.as_deref(), Some("Ouch"));
    assert_eq!(s.nodes[s.main_line[1]].comment, None);
}

/// A new empty directory for a test.
fn test_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("kiai-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[tokio::test]
async fn saving_keeps_the_other_games_of_the_file() {
    let (r, _) = reviewer(fake()).await;
    let path = test_dir("games").join("g.sgf");
    std::fs::write(
        &path,
        "(;SZ[9]PB[One];B[ee])(;SZ[13]PB[Two];B[aa](;W[bb])(;W[cc]))(;SZ[8:5]PB[Three])",
    )
    .unwrap();
    r.open_file(path.to_str().unwrap()).await.unwrap();
    assert_eq!(r.state().await.unwrap().games.len(), 3);
    done(&r).await;
    r.save(path.to_str().unwrap()).await.unwrap();
    let games = sgf::parse(&std::fs::read(&path).unwrap()).unwrap();
    let names: Vec<_> = games.iter().map(|g| g.root().get("PB").unwrap()).collect();
    assert_eq!(names, ["One", "Two", "Three"]);
    assert_eq!(games[1].nodes.len(), 4, "variations kept");
    assert_eq!(games[2].root().get("SZ"), Some("8:5"));
}

#[tokio::test]
async fn saving_without_an_analysis_changes_no_values() {
    let (r, _) = reviewer(fake()).await;
    // An illegal move: KataGo never sees the nodes from there on.
    let text = b"(;SZ[9];B[ee];W[ee]V[3.2]KG[good]KL[1.00]C[Hm\n\n[Kiai\\] W E5: Good])";
    r.open(sgf::parse(text).unwrap().remove(0), None, None)
        .await
        .unwrap();
    done(&r).await;
    let path = test_dir("values").join("g.sgf");
    r.save(path.to_str().unwrap()).await.unwrap();
    let t = sgf::parse(&std::fs::read(&path).unwrap())
        .unwrap()
        .remove(0);
    assert!(t.nodes[1].get("V").is_some(), "analysed");
    assert_eq!(t.nodes[2].get("V"), Some("3.2"));
    assert_eq!(t.nodes[2].get("KG"), Some("good"));
    assert_eq!(t.nodes[2].get("KL"), Some("1.00"));
    assert_eq!(t.nodes[2].get("C"), Some("Hm\n\n[Kiai] W E5: Good"));
}

#[test]
fn a_failed_save_leaves_the_old_file() {
    let dir = test_dir("atomic");
    let path = dir.join("g.sgf");
    write_file(&path, "one").unwrap();
    write_file(&path, "two").unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    let mut ro = std::fs::metadata(&path).unwrap().permissions();
    ro.set_readonly(true);
    std::fs::set_permissions(&path, ro).unwrap();
    assert!(write_file(&path, "three").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"two");
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no leftovers");
    assert!(write_file(&dir.join("no/such.sgf"), "x").is_err());
}

#[cfg(unix)]
#[test]
fn saving_follows_a_link() {
    let dir = test_dir("link");
    std::fs::write(dir.join("real.sgf"), "old").unwrap();
    std::os::unix::fs::symlink(dir.join("real.sgf"), dir.join("g.sgf")).unwrap();
    write_file(&dir.join("g.sgf"), "new").unwrap();
    assert_eq!(std::fs::read(dir.join("real.sgf")).unwrap(), b"new");
    assert!(dir.join("g.sgf").is_symlink());
}

#[tokio::test]
async fn reviews_the_session_game_with_handicap() {
    let (r, _) = reviewer(fake()).await;
    let mut g = Game::with_handicap(9, 0.5, 2).unwrap();
    g.play(Point::new(4, 4)).unwrap();
    g.play(Point::new(0, 0)).unwrap();
    let tree = tree_from_game(&g, Color::Black, "KataGo (5k)");
    assert_eq!(tree.root().get("PW"), Some("KataGo (5k)"));
    assert_eq!(tree.root().get("HA"), Some("2"));
    r.open(tree, Some(Color::Black), None).await.unwrap();
    let s = done(&r).await;
    assert_eq!(s.human, Some(Color::Black));
    assert_eq!(s.nodes[s.main_line[1]].color, Some(Color::White));
    let blunder = s.nodes[s.main_line[2]].rating.as_ref().unwrap();
    assert_eq!(
        (blunder.player, blunder.grade),
        (Color::Black, coach::Grade::Blunder)
    );
    assert_eq!(
        s.stones.iter().flatten().filter(|c| c.is_some()).count(),
        2,
        "cursor at root: handicap only"
    );
}

#[tokio::test]
async fn opening_a_new_review_drops_the_old_analysis() {
    let slow = fake().final_delay(Duration::from_millis(40));
    let probe = slow.clone();
    let (r, rec) = reviewer(slow).await;
    r.open(sgf::parse(GAME).unwrap().remove(0), None, None)
        .await
        .unwrap();
    tokio::time::sleep(Duration::from_millis(5)).await;
    let other = b"(;SZ[9];B[cc])";
    r.open(sgf::parse(other).unwrap().remove(0), None, None)
        .await
        .unwrap();
    let s = done(&r).await;
    assert_eq!(s.main_line.len(), 2);
    assert_eq!(probe.terminated().len(), 1, "old query stopped");
    let events = rec.0.lock().unwrap();
    assert!(!events.iter().any(|e| matches!(e, Event::Error { .. })));
    assert!(s.nodes.iter().all(|n| n.score_lead == Some(0.0)));
}

async fn wait_for_ai(s: &Session, moves: usize) {
    for _ in 0..500 {
        let st = s.state().await.unwrap();
        if st.move_number == moves && !st.thinking {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("the AI did not move");
}

fn point(x: u8, y: u8) -> Move {
    Move::Play {
        point: Point::new(x, y),
    }
}

/// The fake AI always plays E5, so it can reply once per game.
#[tokio::test]
async fn the_game_review_follows_the_game_and_keeps_variations() {
    let (r, _) = reviewer(fake()).await;
    let s = r.session.clone();
    s.new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    r.open_game().await.unwrap();
    let st = done(&r).await;
    assert_eq!((st.source, st.main_line.len()), (Source::Game, 1));
    assert!(!st.unsaved.game);

    // A variation at the start, then the real game goes on.
    let own = r.play(point(2, 2)).await.unwrap();
    assert!(own.unsaved.game);
    r.goto(0).await.unwrap();
    s.play(Point::new(6, 6)).await.unwrap();
    wait_for_ai(&s, 2).await;
    r.open_game().await.unwrap();
    let st = done(&r).await;
    assert_eq!(st.nodes[0].children.len(), 2, "variation kept");
    assert_eq!(st.main_line.len(), 3, "the game is the main line");
    assert_eq!(st.nodes[st.main_line[1]].gtp.as_deref(), Some("G3"));
    assert!(st.main_line.iter().all(|&n| st.nodes[n].winrate.is_some()));
    assert_eq!(st.cursor, st.main_line[2], "stays at the latest move");

    // Moves taken back leave the review.
    s.undo().await.unwrap();
    let st = r.open_game().await.unwrap();
    assert_eq!(st.nodes[0].children, vec![own.cursor]);
    assert_eq!(st.cursor, 0);

    // A new game gets a review of its own.
    s.new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    assert!(!r.state().await.unwrap().unsaved.game, "an earlier game");
    let st = r.open_game().await.unwrap();
    assert_eq!(st.nodes.len(), 1);
}

#[tokio::test]
async fn game_and_file_are_kept_side_by_side() {
    let (r, _) = reviewer(fake()).await;
    assert!(r.show(Source::File).await.is_err(), "no file yet");
    r.session
        .new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    r.open_game().await.unwrap();
    r.play(point(2, 2)).await.unwrap();
    let tree = sgf::parse(GAME).unwrap().remove(0);
    r.open(tree, None, Some("a.sgf".into())).await.unwrap();
    let st = r.state().await.unwrap();
    assert_eq!(st.source, Source::File);
    assert_eq!(
        st.unsaved,
        Unsaved {
            game: true,
            file: false
        }
    );
    r.play(point(8, 8)).await.unwrap();

    let st = r.open_game().await.unwrap();
    assert_eq!((st.source, st.nodes.len()), (Source::Game, 2));
    assert_eq!(st.open_file.as_deref(), Some("a.sgf"));
    assert!(st.unsaved.file);
    r.show(Source::File).await.unwrap();
    let st = r.state().await.unwrap();
    assert_eq!(st.nodes.len(), 8, "the file's variation is still there");
    let st = done(&r).await;
    assert!(st.nodes[st.cursor].winrate.is_some());
}

#[tokio::test]
async fn a_review_opened_before_katago_is_ready_catches_up() {
    let s = Session::new(
        Arc::new(Recorder::default()),
        FeedbackConfig::default(),
        Timing::default(),
    );
    let r = Reviewer::new(s.clone());
    let tree = sgf::parse(GAME).unwrap().remove(0);
    r.open(tree, None, None).await.unwrap();
    assert!(done(&r).await.nodes[0].winrate.is_none());
    s.set_engine(Arc::new(fake())).await;
    r.show(Source::File).await.unwrap();
    assert!(done(&r).await.nodes[0].winrate.is_some());
}

#[test]
fn dates_and_generated_comments() {
    let d = today();
    assert_eq!(d.len(), 10);
    assert!(d.starts_with("20"));
    assert_eq!(strip_generated("[Kiai] B D4: Good"), "");
    assert_eq!(strip_generated("Nice\n\n[Kiai] B D4: Good"), "Nice");
    assert_eq!(strip_generated("Plain"), "Plain");
}

/// Full review of a real game with real KataGo. Run with
/// `KIAI_REVIEW_SGF=game.sgf cargo test -p kiai -- --ignored live_review --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_review_of_a_real_game() {
    let path = std::env::var("KIAI_REVIEW_SGF").expect("set KIAI_REVIEW_SGF");
    let dirs = crate::paths::Dirs {
        exe_dir: None,
        resource_dir: None,
        data_dir: std::env::temp_dir().join("kiai-live-test"),
    };
    let cfg = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None, false).unwrap();
    let kg = engine::KataGo::spawn(&cfg).unwrap();
    kg.wait_ready().await.unwrap();
    let rec = Arc::new(Recorder::default());
    let s = Session::new(rec.clone(), FeedbackConfig::default(), Timing::default());
    s.set_engine(Arc::new(kg)).await;
    let r = Reviewer::new(s);
    let started = std::time::Instant::now();
    r.open_file(&path).await.unwrap();
    let mut st = r.state().await.unwrap();
    for _ in 0..6000 {
        st = r.state().await.unwrap();
        if !st.progress.running {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(!st.progress.running, "finished");
    eprintln!(
        "score at the start: B{:+.1}",
        st.nodes[0].score_lead.unwrap()
    );
    eprintln!(
        "{} positions in {:.1}s ({} review events)",
        st.progress.total,
        started.elapsed().as_secs_f64(),
        rec.0.lock().unwrap().len()
    );
    for p in &st.summary {
        eprintln!(
            "{:?}: accuracy {:.1}, avg loss {:.2}, grades {:?}",
            p.player,
            p.accuracy.unwrap(),
            p.average_point_loss.unwrap(),
            p.grades
        );
        for m in &p.biggest_mistakes {
            eprintln!(
                "   move {} {}: -{:.1} (best {:?})",
                m.move_number, m.mv, m.point_loss, m.best
            );
        }
    }
    assert!(st.nodes.iter().filter(|n| n.score_lead.is_some()).count() >= st.main_line.len());
    assert_eq!(st.ownership.as_ref().map(Vec::len), Some(361));
}

pub(super) async fn opened(r: &Reviewer, sgf: &str) {
    r.open(sgf::parse(sgf.as_bytes()).unwrap().remove(0), None, None)
        .await
        .unwrap();
    done(r).await;
}

#[tokio::test]
async fn free_stones_in_the_middle_start_a_new_part() {
    let engine = fake();
    let (r, _) = reviewer(engine.clone()).await;
    opened(&r, "(;SZ[9];B[ee];W[aa];AB[cc]AE[aa]PL[W];W[dd];B[ff])").await;
    let queries = engine.queries();
    assert_eq!(queries.len(), 2);
    assert_eq!(queries[0].moves.len(), 2);
    assert_eq!(queries[1].moves.len(), 2);
    assert_eq!(
        queries[1].initial_stones,
        [["B", "C7"], ["B", "E5"]],
        "row by row from the top"
    );
    assert_eq!(queries[1].initial_player.as_deref(), Some("W"));
    let s = r.goto(5).await.unwrap();
    assert!(s.nodes.iter().all(|n| n.score_lead.is_some()));
    assert_eq!(s.nodes[5].move_number, 4, "counting goes on");
    assert!(
        s.nodes[4].rating.is_some(),
        "rated against the new position"
    );
    assert_eq!(s.stones[0][0], None);
    assert_eq!(s.stones[2][2], Some(Color::Black));
    assert_eq!(r.goto(3).await.unwrap().last_move, None);
}

#[tokio::test]
async fn placed_stones_without_liberties_are_not_sent_to_katago() {
    let engine = fake();
    let (r, _) = reviewer(engine.clone()).await;
    opened(&r, "(;SZ[9]AB[aa]AW[ba][ab])").await;
    assert!(engine.queries().is_empty());
}

#[tokio::test]
async fn changes_can_be_undone_and_are_saved() {
    let (r, _) = reviewer(fake()).await;
    opened(&r, "(;SZ[9]PB[A];B[ee]C[Old\n\n[Kiai\\] B E5: Good];W[cc])").await;
    let p = Point::new(0, 0);
    let mark = markup::Mark::Triangle;
    for c in [
        Change::Mark {
            node: 1,
            point: p,
            mark,
        },
        Change::Comment {
            node: 1,
            text: "New".into(),
        },
        Change::Info {
            values: [
                ("PB".to_string(), "B".to_string()),
                ("EV".into(), "Cup".into()),
            ]
            .into(),
        },
    ] {
        r.change(c).await.unwrap();
    }
    let s = r.goto(1).await.unwrap();
    assert_eq!(s.markup.marks.len(), 1);
    assert_eq!(s.nodes[1].comment.as_deref(), Some("New"));
    assert_eq!(s.info.black.as_deref(), Some("B"));
    assert!(s.unsaved.file && s.can_undo && !s.can_redo);
    let path = test_dir("changes").join("g.sgf");
    r.save(path.to_str().unwrap()).await.unwrap();
    let t = sgf::parse(&std::fs::read(&path).unwrap())
        .unwrap()
        .remove(0);
    assert_eq!(t.nodes[1].values("TR"), ["aa"]);
    assert!(
        t.nodes[1]
            .get("C")
            .unwrap()
            .starts_with("New\n\n[Kiai] B E5")
    );
    assert_eq!(t.root().get("EV"), Some("Cup"));
    for _ in 0..3 {
        r.undo().await.unwrap();
    }
    let s = r.state().await.unwrap();
    assert_eq!(s.info.black.as_deref(), Some("A"));
    assert_eq!(s.nodes[1].comment.as_deref(), Some("Old"));
    assert!(s.markup.marks.is_empty() && !s.can_undo);
    let s = r.redo().await.unwrap();
    assert_eq!(s.cursor, 1);
    assert_eq!(s.markup.marks.len(), 1);
    // The same again changes nothing, so there is nothing to undo.
    r.change(Change::Name {
        node: 1,
        text: "  ".into(),
    })
    .await
    .unwrap();
    assert!(r.state().await.unwrap().can_redo);
    let bad = Change::Mark {
        node: 1,
        point: Point::new(9, 0),
        mark,
    };
    assert!(r.change(bad).await.is_err());
}

#[tokio::test]
async fn new_positions_are_analysed_after_a_change() {
    let engine = fake();
    let (r, _) = reviewer(engine.clone()).await;
    opened(&r, "(;SZ[9]KM[7];B[ee];W[cc])").await;
    r.goto(2).await.unwrap();
    // A stone after a move goes into a new node, and the board follows.
    let s = r
        .change(Change::Stone {
            node: 2,
            point: Point::new(4, 4),
            color: None,
        })
        .await
        .unwrap();
    assert_eq!(s.cursor, 3);
    assert_eq!(s.stones[4][4], None);
    assert!(done(&r).await.nodes[3].score_lead.is_some());
    let before = engine.queries().len();
    r.change(Change::Info {
        values: [("KM".to_string(), "0.5".to_string())].into(),
    })
    .await
    .unwrap();
    let s = done(&r).await;
    assert!(s.nodes.iter().all(|n| n.score_lead.is_some()));
    assert!(engine.queries()[before..].iter().all(|q| q.komi == 0.5));
    let bad = Change::Info {
        values: [("KM".to_string(), "many".to_string())].into(),
    };
    assert!(r.change(bad).await.is_err());
}

#[tokio::test]
async fn variations_are_copied_pasted_and_put_in_order() {
    let (r, _) = reviewer(fake()).await;
    opened(&r, "(;SZ[9];B[ee](;W[cc];B[dd])(;W[gg](;B[aa])(;B[bb])))").await;
    let text = r.copy(4).await.unwrap();
    let s = r.change(Change::Paste { node: 3, text }).await.unwrap();
    assert_eq!(s.nodes.len(), 10);
    assert_eq!(s.cursor, 7);
    assert_eq!(s.nodes[3].children, [7]);
    let s = r.undo().await.unwrap();
    assert_eq!(s.cursor, 3, "back to where it was pasted");
    // Deep in a variation: the whole way becomes the main line.
    let s = r.change(Change::MakeMain { node: 6 }).await.unwrap();
    assert_eq!(s.main_line, [0, 1, 4, 6]);
    let s = r.change(Change::DeleteOthers { node: 6 }).await.unwrap();
    assert!(s.nodes[1].children == [4] && s.nodes[4].children == [6]);
    let s = r.undo().await.unwrap();
    assert_eq!(s.nodes[1].children.len(), 2);
    for (text, node) in [("(;SZ[19];B[aa])", 1), ("hello", 1), ("(;GM[1])", 1)] {
        let c = Change::Paste {
            node,
            text: text.into(),
        };
        assert!(r.change(c).await.is_err(), "{text}");
    }
}

#[tokio::test]
async fn an_edited_game_still_follows_the_play_screen() {
    let (r, _) = reviewer(fake()).await;
    let s = r.session.clone();
    s.new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    s.play(Point::new(4, 4)).await.unwrap();
    wait_for_ai(&s, 2).await;
    r.open_game().await.unwrap();
    // The user deletes a move of the running game in the review.
    r.change(Change::Delete { node: 1 }).await.unwrap();
    let st = r.open_game().await.unwrap();
    assert_eq!(st.main_line.len(), 3);
    let c = Change::Stone {
        node: 0,
        point: Point::new(8, 8),
        color: Some(Color::Black),
    };
    let st = r.change(c).await.unwrap();
    assert_eq!(st.stones[8][8], Some(Color::Black));
    assert_eq!(r.open_game().await.unwrap().main_line.len(), 3);
}

#[tokio::test]
async fn all_games_of_a_file_can_be_edited() {
    let (r, _) = reviewer(fake()).await;
    let path = test_dir("collection").join("g.sgf");
    std::fs::write(&path, "(;SZ[9]GN[One];B[ee])(;SZ[9]PB[A];B[aa])(;SZ[9])").unwrap();
    let path = path.to_str().unwrap();
    r.open_file(path).await.unwrap();
    let s = r.state().await.unwrap();
    assert_eq!(s.games, ["One", "A vs White", "Untitled"]);
    r.change(Change::Name {
        node: 1,
        text: "first".into(),
    })
    .await
    .unwrap();
    r.show_game(1).await.unwrap();
    let s = r.state().await.unwrap();
    assert_eq!(s.game_index, 1);
    assert!(s.unsaved.file, "the change in the other game");
    r.change(Change::Name {
        node: 1,
        text: "second".into(),
    })
    .await
    .unwrap();
    r.save(path).await.unwrap();
    let games = sgf::parse(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(games.len(), 3);
    assert_eq!(games[0].nodes[1].get("N"), Some("first"));
    assert_eq!(games[1].nodes[1].get("N"), Some("second"));
    assert!(r.show_game(3).await.is_err());
    r.new_record(13, 6.5).await.unwrap();
    let s = r.state().await.unwrap();
    assert_eq!((s.info.size, s.info.komi, s.file), (13, 6.5, None));
    assert_eq!(s.games.len(), 1);
}

#[tokio::test]
async fn all_moves_katago_looked_at_are_shown() {
    let engine = FakeEngine::new(|q: &Query| {
        let mi = |mv: &str, order, visits, lead: f64| MoveInfo {
            mv: mv.into(),
            visits,
            winrate: 0.5 + lead / 100.0,
            score_lead: lead,
            prior: 0.1,
            order,
            pv: vec![mv.into()],
        };
        Ok(q.analyze_turns
            .clone()
            .unwrap()
            .iter()
            .map(|&turn_number| Response {
                id: String::new(),
                turn_number,
                is_during_search: false,
                // White to move: a lower lead is better.
                move_infos: vec![
                    mi("C3", 1, 30, 4.0),
                    mi("E5", 0, 20, 1.0),
                    mi("G7", 2, 3, 9.0),
                    mi("pass", 3, 1, 30.0),
                ],
                root_info: RootInfo {
                    winrate: 0.5,
                    score_lead: 1.0,
                    visits: 54,
                    current_player: "W".into(),
                },
                policy: None,
                human_policy: None,
                ownership: None,
            })
            .collect())
    });
    let (r, _) = reviewer(engine).await;
    opened(&r, "(;SZ[9];B[aa])").await;
    let c = r.goto(1).await.unwrap().candidates;
    assert_eq!(c.len(), 3, "a pass has no place on the board");
    assert!(c[0].best && !c[0].uncertain && c[0].point_loss == 0.0);
    assert_eq!(c[1].point_loss, 3.0);
    assert!((c[1].winrate_loss - 0.03).abs() < 1e-9);
    assert!(!c[1].uncertain && c[2].uncertain);
    assert!(c[0].grade < c[1].grade);
}

#[tokio::test]
async fn text_opens_like_a_file_but_is_not_saved_yet() {
    let (r, _) = reviewer(fake()).await;
    r.open_text("(;SZ[9];B[aa])(;SZ[9])").await.unwrap();
    let s = r.state().await.unwrap();
    assert_eq!((s.games.len(), s.file), (2, None));
    assert!(s.unsaved.file && s.has_file);
    assert!(r.open_text("hello").await.is_err());
}

/// The game and its review share KataGo's analyses, and so the grades.
#[tokio::test]
async fn the_game_review_asks_katago_nothing_new() {
    let engine = fake();
    let (r, _) = reviewer(engine.clone()).await;
    let s = r.session.clone();
    s.new_game(crate::session::NewGame::default())
        .await
        .unwrap();
    s.play(Point::new(0, 0)).await.unwrap(); // loses 5 points
    wait_for_ai(&s, 2).await;
    while engine.queries().len() < 3 {
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    // Opened while the last position may still be under way.
    r.open_game().await.unwrap();
    done(&r).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    r.open_game().await.unwrap();
    let st = done(&r).await;
    assert!(st.main_line.iter().all(|&n| st.nodes[n].winrate.is_some()));
    assert_eq!(engine.queries().len(), 3, "one query for each position");
    let shown = s.state().await.unwrap().ratings;
    let reviewed = st.nodes[st.main_line[1]].rating.clone().unwrap();
    assert_eq!(reviewed, shown[0].rating);
    // A closer look is asked for once.
    s.set_visits(1000).await;
    r.open_game().await.unwrap();
    done(&r).await;
    assert_eq!(engine.queries().len(), 4);
    assert_eq!(engine.queries()[3].analyze_turns, Some(vec![0, 1, 2]));
    r.open_game().await.unwrap();
    done(&r).await;
    assert_eq!(engine.queries().len(), 4);
}

/// One event for one click: building the state is expensive.
#[tokio::test]
async fn a_click_sends_the_review_once() {
    let (r, rec) = reviewer(fake()).await;
    opened(&r, "(;SZ[9];B[ee];W[cc])").await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    rec.0.lock().unwrap().clear();
    r.act(Action::Goto { node: 1 }).await.unwrap();
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert_eq!(rec.0.lock().unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_record_can_be_turned_and_undone_in_place() {
    use go_core::transform::Transform;
    let (r, _) = reviewer(fake()).await;
    opened(&r, "(;SZ[9]KM[7];B[aa];W[cc])").await;
    r.goto(2).await.unwrap();
    let how = Transform::MirrorSides;
    let s = r.change(Change::Transform { how }).await.unwrap();
    assert_eq!(s.cursor, 2);
    assert_eq!(s.stones[0][8], Some(Color::Black));
    let s = done(&r).await;
    assert_eq!(
        s.nodes[1].score_lead,
        Some(0.0),
        "analysed again: I9, not A9"
    );
    let s = r.undo().await.unwrap();
    assert_eq!((s.cursor, s.stones[0][0]), (2, Some(Color::Black)));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_record_can_start_with_the_position_on_the_screen() {
    let (r, _) = reviewer(fake()).await;
    opened(
        &r,
        "(;SZ[9]KM[7]PB[Anna]C[start];B[ab];W[aa];B[ba]C[takes](;W[cc])(;W[gg];B[cc]))",
    )
    .await;
    r.goto(3).await.unwrap();
    r.start_here().await.unwrap();
    let s = done(&r).await;
    assert!(s.unsaved.file && s.file.is_none());
    assert_eq!((s.cursor, s.nodes.len()), (0, 4));
    assert_eq!(s.stones[0][0], None, "the captured stone is gone");
    assert_eq!(s.stones[1][0], Some(Color::Black));
    assert_eq!(s.to_move, Color::White);
    assert_eq!(s.nodes[0].children.len(), 2);
    assert_eq!(s.nodes[0].comment.as_deref(), Some("takes"));
    assert_eq!((s.info.komi, s.info.black.as_deref()), (7.0, Some("Anna")));
}

#[tokio::test(flavor = "multi_thread")]
async fn other_variations_go_and_the_side_to_move_changes() {
    let (r, _) = reviewer(fake()).await;
    opened(&r, "(;SZ[9];B[ee](;W[cc])(;W[gg];B[cc]))").await;
    r.goto(3).await.unwrap();
    let s = r.change(Change::DeleteOthers { node: 3 }).await.unwrap();
    assert_eq!((s.cursor, s.nodes[1].children.as_slice()), (3, &[3][..]));
    assert_eq!(s.to_move, Color::Black);
    let color = Color::White;
    let s = r.change(Change::ToMove { node: 3, color }).await.unwrap();
    assert_eq!(s.to_move, Color::White);
}
