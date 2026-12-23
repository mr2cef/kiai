use super::analysis::dead_stones;
use super::snapshot::ko_points;
use super::snapshot::snapshot;
use super::*;
use coach::{Confidence, Grade};
use engine::{EngineError, FakeEngine, MoveInfo, RootInfo};
use std::sync::Mutex as StdMutex;

#[derive(Default)]
struct Recorder(StdMutex<Vec<Event>>);

impl EventSink for Recorder {
    fn emit(&self, event: Event) {
        self.0.lock().unwrap().push(event);
    }
}

impl Recorder {
    fn rated(&self) -> Vec<RatedMove> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                Event::MoveRated(r) => Some((**r).clone()),
                _ => None,
            })
            .collect()
    }
    fn errors(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|e| match e {
                Event::Error { message } => Some(message.clone()),
                _ => None,
            })
            .collect()
    }
    fn kinds(&self) -> Vec<&'static str> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(|e| match e {
                Event::State(_) => "state",
                Event::MoveRated(_) => "rated",
                Event::Error { .. } => "error",
                Event::Urgent { .. } => "urgent",
                Event::Review(_) => "review",
            })
            .collect()
    }
}

fn resp(turn: usize, to_move: &str, black_lead: f64, best: &str) -> Response {
    Response {
        id: String::new(),
        turn_number: turn,
        is_during_search: false,
        move_infos: vec![MoveInfo {
            mv: best.into(),
            visits: 100,
            winrate: 0.5,
            score_lead: black_lead,
            prior: 0.5,
            order: 0,
            pv: vec![],
        }],
        root_info: RootInfo {
            winrate: 0.5,
            score_lead: black_lead,
            visits: 100,
            current_player: to_move.into(),
        },
        policy: None,
        human_policy: None,
        ownership: None,
    }
}

/// Fake KataGo: the best move is always "E5" (or "D4" if E5 is taken),
/// and any human move other than E5/D4 loses `loss` points.
fn fake(loss: f64) -> FakeEngine {
    FakeEngine::new(move |q: &Query| Ok(answers(q, loss, false)))
}

/// Like [`fake`], but partial results (5 visits) claim `partial_loss`
/// first and the final results (claiming `final_loss`) come after `delay`.
fn slow_fake(partial_loss: f64, final_loss: f64, delay: Duration) -> FakeEngine {
    FakeEngine::new(move |q: &Query| {
        let mut out = answers(q, final_loss, false);
        if q.report_during_search_every.is_some() {
            out.extend(answers(q, partial_loss, true));
        }
        Ok(out)
    })
    .final_delay(delay)
}

fn answers(q: &Query, loss: f64, partial: bool) -> Vec<Response> {
    let turns = q.analyze_turns.clone().unwrap_or_default();
    let played: Vec<&str> = q.moves.iter().map(|m| m[1].as_str()).collect();
    let best_for = |t: usize| {
        if played[..t].contains(&"E5") {
            "D4"
        } else {
            "E5"
        }
    };
    turns
        .iter()
        .map(|&t| {
            let to_move = if t % 2 == 0 { "B" } else { "W" };
            let lead = if t == 0 {
                0.0
            } else {
                let last = played[t - 1];
                if last == "E5" || last == "D4" {
                    0.0
                } else if t % 2 == 1 {
                    -loss
                } else {
                    loss
                }
            };
            let mut r = resp(t, to_move, lead, best_for(t));
            if partial {
                r.is_during_search = true;
                r.root_info.visits = 5;
            }
            r
        })
        .collect()
}

async fn session(engine: FakeEngine, mode: Mode) -> (Session, Arc<Recorder>) {
    session_with(
        engine,
        FeedbackConfig {
            mode,
            ..FeedbackConfig::default()
        },
    )
    .await
}

/// Session with `fb`, but every grade audible (`min_grade = brilliant`).
async fn session_with(engine: FakeEngine, fb: FeedbackConfig) -> (Session, Arc<Recorder>) {
    session_timed(engine, fb, Timing::default().first_guess).await
}

async fn session_timed(
    engine: FakeEngine,
    fb: FeedbackConfig,
    first_guess: Duration,
) -> (Session, Arc<Recorder>) {
    let rec = Arc::new(Recorder::default());
    let fb = FeedbackConfig {
        min_grade: Grade::Brilliant,
        ..fb
    };
    let s = Session::new(
        rec.clone(),
        fb,
        Timing {
            ai_delay: Duration::ZERO,
            first_guess,
        },
    );
    s.set_engine(Arc::new(engine)).await;
    (s, rec)
}

async fn settle(s: &Session) {
    for _ in 0..200 {
        let st = s.state().await.unwrap();
        if !st.thinking && !st.counting {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("session still thinking");
}

fn p(x: u8, y: u8) -> Point {
    Point::new(x, y)
}

#[tokio::test]
async fn good_move_is_rated_and_ai_replies() {
    let (s, rec) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap(); // E5 on 9x9
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 2);
    assert_eq!(st.stones[5][3], Some(Color::White), "AI played D4");
    let rated = rec.rated();
    assert_eq!(rated.len(), 1);
    assert_eq!(rated[0].rating.grade, Grade::Excellent);
    assert_eq!(rated[0].move_number, 1);
    assert_eq!(st.ratings.len(), 1);
    assert!(rec.errors().is_empty());
}

#[tokio::test]
async fn a_rating_belongs_to_the_stone_not_to_the_point() {
    let (s, _) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let mut inner = s.inner.lock().await;
    // A ko: Black takes at C8, White takes back at B8, and after a threat
    // Black takes at C8 again.
    let mut game = Game::new(9, 7.0).unwrap();
    for (x, y) in [
        (1, 0),
        (2, 0),
        (0, 1),
        (3, 1),
        (1, 2),
        (2, 2),
        (8, 8),
        (1, 1),
        (2, 1),
        (8, 0),
        (8, 7),
        (1, 1),
        (7, 7),
        (7, 0),
    ] {
        game.play(p(x, y)).unwrap();
    }
    // Which moves KataGo has rated.
    let mut shown = |game: &Game, rated: &[usize]| -> Vec<usize> {
        inner.game = Some(game.clone());
        inner.analyses.clear();
        for turn in rated.iter().flat_map(|n| [n - 1, *n]) {
            let to_move = if turn % 2 == 0 { "B" } else { "W" };
            let result = resp(turn, to_move, 0.0, "E5");
            inner.analyses.insert(
                turn,
                Analysis {
                    result,
                    visits: 100,
                },
            );
        }
        let ratings = snapshot(&inner).unwrap().ratings;
        ratings.iter().map(|r| r.move_number).collect()
    };
    assert_eq!(shown(&game, &[1, 9]), [1], "the stone at C8 was captured");
    game.play(p(2, 1)).unwrap();
    assert_eq!(shown(&game, &[1, 9]), [1], "the new stone is not rated yet");
    assert_eq!(shown(&game, &[1, 9, 15]), [1, 15]);
    // Only the last three rated moves are shown.
    assert_eq!(shown(&game, &[1, 3, 5, 15]), [3, 5, 15]);
}

/// Fake KataGo with a human net that always plays A9 (or A8), and that
/// would rather pass. `kata_passes`: KataGo's own best move is a pass.
fn human_fake(kata_passes: bool, loaded: bool) -> (FakeEngine, Arc<StdMutex<Vec<Query>>>) {
    let log = Arc::new(StdMutex::new(Vec::new()));
    let seen = log.clone();
    let engine = FakeEngine::new(move |q: &Query| {
        seen.lock().unwrap().push(q.clone());
        let mut out = answers(q, 0.0, false);
        if kata_passes {
            for r in &mut out {
                r.move_infos[0].mv = "pass".into();
            }
        }
        if loaded && q.override_settings.is_some() {
            let mut policy = vec![0.0; 82];
            policy[q.moves.len() / 2 * 9] = 0.1;
            policy[81] = 0.9;
            out[0].human_policy = Some(policy);
        }
        Ok(out)
    });
    (engine, log)
}

fn human_5k() -> NewGame {
    NewGame {
        strength: AiStrength::Human {
            rank: "5k".parse().unwrap(),
            classic: false,
        },
        ..NewGame::default()
    }
}

#[tokio::test]
async fn human_like_opponent_plays_from_the_human_net() {
    let (engine, log) = human_fake(false, true);
    let (s, rec) = session(engine, Mode::Instant).await;
    let st = s.new_game(human_5k()).await.unwrap();
    assert_eq!(st.opponent, "Human-like 5k");
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 2);
    assert_eq!(st.stones[0][0], Some(Color::White), "not KataGo's D4");
    assert!(rec.errors().is_empty());

    // The rating query stays as it is; the reply has its own.
    let log = log.lock().unwrap();
    let (human, normal): (Vec<_>, Vec<_>) = log.iter().partition(|q| q.override_settings.is_some());
    assert_eq!(human.len(), 1);
    let over = human[0].override_settings.as_ref().unwrap();
    assert_eq!(over["humanSLProfile"], "rank_5k");
    assert_eq!(over["ignorePreRootHistory"], false);
    assert!(human[0].include_policy);
    assert!(normal.iter().all(|q| !q.include_policy));
}

#[tokio::test]
async fn human_like_opponent_passes_when_katago_does() {
    let (engine, _) = human_fake(true, true);
    let (s, _) = session(engine, Mode::Instant).await;
    s.new_game(human_5k()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 2);
    assert!(st.last_was_pass);
}

#[tokio::test]
async fn missing_human_net_is_an_error_not_a_hang() {
    let (engine, _) = human_fake(false, false);
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(human_5k()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    assert!(rec.errors()[0].contains("human net"), "{:?}", rec.errors());
    // The move can be taken back and the game goes on.
    assert_eq!(s.undo().await.unwrap().move_number, 0);
}

/// Session whose AI finds every reply difficult (`prior` 0.0), so a long
/// thinking time is really used.
async fn slow_thinker(secs: u32) -> (Session, Arc<Recorder>) {
    let engine = FakeEngine::new(|q: &Query| {
        let mut out = answers(q, 0.0, false);
        for r in &mut out {
            r.move_infos[0].prior = 0.0;
        }
        Ok(out)
    });
    let mut fb = FeedbackConfig::default();
    fb.thinking.opening_moves = 0;
    fb.thinking.variation = 0.0;
    let (s, rec) = session_with(engine, fb).await;
    s.new_game(NewGame {
        thinking_secs: secs,
        ..NewGame::default()
    })
    .await
    .unwrap();
    (s, rec)
}

#[tokio::test]
async fn difficult_reply_waits_but_the_rating_does_not() {
    let (s, rec) = slow_thinker(60).await;
    s.play(p(4, 4)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let st = s.state().await.unwrap();
    assert!(st.thinking && st.can_hurry);
    assert_eq!(st.move_number, 1, "the AI still thinks");
    assert_eq!(rec.rated().len(), 1, "the human's move is rated at once");

    s.hurry().await;
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 2, "play now ends the wait");
    assert!(!st.can_hurry);
}

#[tokio::test]
async fn undo_resign_and_new_game_end_the_wait() {
    let (s, _) = slow_thinker(60).await;
    s.play(p(4, 4)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let st = s.undo().await.unwrap();
    assert!(!st.thinking && !st.can_hurry);
    assert_eq!(st.move_number, 0);

    s.play(p(4, 4)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    let st = s.resign().await.unwrap();
    assert!(!st.thinking && !st.can_hurry);

    let st = s.new_game(NewGame::default()).await.unwrap();
    assert!(!st.can_hurry);
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(s.state().await.unwrap().move_number, 0, "no late reply");
}

#[tokio::test]
async fn instant_thinking_time_replies_at_once() {
    let (s, _) = slow_thinker(0).await;
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    assert_eq!(s.state().await.unwrap().move_number, 2);
}

#[tokio::test]
async fn blunder_gets_blunder_cue() {
    let (s, rec) = session(fake(10.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    settle(&s).await;
    let r = &rec.rated()[0];
    assert_eq!(r.rating.grade, Grade::Blunder);
    let cue = r.cue.as_ref().unwrap();
    assert_eq!(cue.repeat, 1);
    assert_eq!(cue.sound.as_deref(), Some("goban_blunder"));
}

#[tokio::test]
async fn the_rating_comes_before_the_reply() {
    let (s, rec) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let events = rec.0.lock().unwrap();
    let rated_at = events
        .iter()
        .position(|e| matches!(e, Event::MoveRated(_)))
        .unwrap();
    let ai_moved_at = events
        .iter()
        .position(|e| matches!(e, Event::State(st) if st.move_number == 2))
        .unwrap();
    assert!(rated_at < ai_moved_at);
}

#[tokio::test]
async fn teaching_mode_takes_back_blunders() {
    let (s, rec) = session(fake(10.0), Mode::Teaching).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 0, "move was taken back, AI did not reply");
    assert_eq!(st.stones[0][0], None);
    assert!(rec.rated()[0].undone);
    // A good move is kept.
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    assert_eq!(s.state().await.unwrap().move_number, 2);
}

#[tokio::test]
async fn off_mode_has_no_cue() {
    let (s, rec) = session(fake(10.0), Mode::Off).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    settle(&s).await;
    assert!(rec.rated()[0].cue.is_none());
}

#[tokio::test]
async fn a_first_guess_comes_once_and_the_result_corrects_it_silently() {
    let engine = slow_fake(10.0, 0.0, Duration::from_millis(150));
    let wait = Duration::from_millis(20);
    let (s, rec) = session_timed(engine, FeedbackConfig::default(), wait).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(80)).await;
    let rated = rec.rated();
    assert_eq!(rated.len(), 1, "before the final result");
    assert_eq!(rated[0].rating.grade, Grade::Blunder);
    assert_eq!(rated[0].rating.confidence, Confidence::Provisional);
    settle(&s).await;
    assert_eq!(rec.rated().len(), 1, "the signal comes exactly once");
    let st = s.state().await.unwrap();
    assert_eq!(st.ratings[0].rating.grade, Grade::Excellent, "corrected");
    assert_eq!(st.ratings[0].rating.confidence, Confidence::Final);
    assert_eq!(st.move_number, 2, "the AI replied after the final result");
}

#[tokio::test]
async fn a_quick_result_needs_no_first_guess() {
    let engine = slow_fake(0.0, 10.0, Duration::from_millis(5));
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    settle(&s).await;
    let rated = rec.rated();
    assert_eq!(rated.len(), 1);
    assert_eq!(rated[0].rating.grade, Grade::Blunder);
    assert_eq!(rated[0].rating.confidence, Confidence::Final);
}

#[tokio::test]
async fn teaching_never_takes_back_on_a_guess() {
    let engine = slow_fake(10.0, 0.0, Duration::from_millis(60));
    let fb = FeedbackConfig {
        mode: Mode::Teaching,
        ..FeedbackConfig::default()
    };
    let (s, rec) = session_timed(engine, fb, Duration::ZERO).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(0, 0)).await.unwrap();
    settle(&s).await;
    assert_eq!(s.state().await.unwrap().move_number, 2);
    assert_eq!(rec.rated().len(), 1);
    assert_eq!(rec.rated()[0].rating.grade, Grade::Excellent);
}

/// Like [`fake`], but every position has one clearly best move: the
/// runner-up ("A1") is 10 points worse for the player to move.
fn urgent_fake() -> FakeEngine {
    FakeEngine::new(|q: &Query| {
        let mut out = answers(q, 0.0, false);
        for r in &mut out {
            let worse = if r.root_info.current_player == "B" {
                -10.0
            } else {
                10.0
            };
            r.move_infos.push(MoveInfo {
                mv: "A1".into(),
                visits: 50,
                winrate: 0.3,
                score_lead: worse,
                prior: 0.1,
                order: 1,
                pv: vec![],
            });
        }
        Ok(out)
    })
}

fn urgents(rec: &Recorder) -> Vec<usize> {
    rec.0
        .lock()
        .unwrap()
        .iter()
        .filter_map(|e| match e {
            Event::Urgent { move_number, .. } => Some(*move_number),
            _ => None,
        })
        .collect()
}

async fn wait_for(cond: impl Fn() -> bool) {
    for _ in 0..200 {
        if cond() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("condition not met");
}

#[tokio::test]
async fn urgent_cue_plays_before_the_human_moves_when_enabled() {
    let mut fb = FeedbackConfig::default();
    fb.urgent_cue.enabled = true;
    let (s, rec) = session_with(urgent_fake(), fb).await;
    s.new_game(NewGame::default()).await.unwrap();
    wait_for(|| urgents(&rec) == [0]).await;
    assert!(s.state().await.unwrap().urgent);
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    wait_for(|| urgents(&rec) == [0, 2]).await;
}

#[tokio::test]
async fn urgent_cue_is_silent_when_disabled() {
    let (s, rec) = session(urgent_fake(), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    wait_for(|| rec.kinds().len() >= 2).await; // ponder state arrived
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    tokio::time::sleep(Duration::from_millis(20)).await;
    assert!(urgents(&rec).is_empty());
    assert!(s.state().await.unwrap().urgent, "still shown in state");
}

#[tokio::test]
async fn background_analysis_is_reused_for_the_rating() {
    let engine = fake(0.0);
    let probe = engine.clone();
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    wait_for(|| rec.kinds().len() >= 2).await;
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let turns: Vec<_> = probe
        .queries()
        .iter()
        .map(|q| q.analyze_turns.clone().unwrap())
        .collect();
    assert_eq!(turns[0], [0], "ponder on the empty board");
    assert_eq!(turns[1], [1], "rating only analyses the new position");
    assert_eq!(rec.rated()[0].rating.grade, Grade::Excellent);
}

#[tokio::test]
async fn moving_during_the_analysis_does_not_start_it_again() {
    let engine = slow_fake(0.0, 0.0, Duration::from_millis(50));
    let probe = engine.clone();
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    wait_for(|| probe.queries().len() == 1).await;
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    wait_for(|| probe.queries().len() == 3).await;
    assert!(probe.terminated().is_empty());
    let turns: Vec<_> = probe
        .queries()
        .iter()
        .map(|q| q.analyze_turns.clone())
        .collect();
    assert_eq!(turns, [Some(vec![0]), Some(vec![1]), Some(vec![2])]);
    assert_eq!(rec.rated().len(), 1);
    // An undo stops what is of no use any more.
    s.undo().await.unwrap();
    assert_eq!(probe.terminated().len(), 1);
}

#[tokio::test]
async fn weakened_ai_plays_from_the_policy() {
    // The search says E5/D4, but the policy has an obvious A9.
    let engine = FakeEngine::new(|q: &Query| {
        let mut out = answers(q, 0.0, false);
        if q.include_policy {
            for r in &mut out {
                let mut policy = vec![0.001; 82];
                policy[0] = 0.9; // A9 on 9x9
                r.policy = Some(policy);
            }
        }
        Ok(out)
    });
    let probe = engine.clone();
    let (s, _) = session(engine, Mode::Instant).await;
    s.new_game(NewGame {
        strength: AiStrength::Rank {
            rank: coach::Rank::Kyu(15),
        },
        ..NewGame::default()
    })
    .await
    .unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.stones[0][0], Some(Color::White), "AI played A9");
    assert!(probe.queries().iter().any(|q| q.include_policy));
}

#[tokio::test]
async fn full_strength_does_not_request_the_policy() {
    let engine = fake(0.0);
    let probe = engine.clone();
    let (s, _) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    assert!(probe.queries().iter().all(|q| !q.include_policy));
}

#[tokio::test]
async fn handicap_game_lets_white_ai_move_first() {
    let engine = fake(0.0);
    let probe = engine.clone();
    let (s, _) = session(engine, Mode::Instant).await;
    s.new_game(NewGame {
        handicap: 2,
        komi: 0.5,
        ..NewGame::default()
    })
    .await
    .unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 1, "White (AI) moved first");
    assert_eq!(st.to_move, Color::Black);
    let black = st
        .stones
        .iter()
        .flatten()
        .filter(|c| **c == Some(Color::Black))
        .count();
    assert_eq!(black, 2, "two handicap stones");
    assert_eq!(probe.queries()[0].initial_stones.len(), 2);
}

#[tokio::test]
async fn heartbeat_bpm_in_state_when_enabled() {
    let (s, _) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    assert_eq!(s.state().await.unwrap().heartbeat, None);
    let mut fb = s.feedback().await;
    fb.heartbeat.enabled = true;
    s.set_feedback(fb.clone()).await;
    let bpm = s.state().await.unwrap().heartbeat.unwrap().bpm;
    assert_eq!(bpm, fb.heartbeat.base_bpm, "even game = base bpm");
}

#[tokio::test]
async fn rejects_moves_out_of_turn_and_illegal_moves() {
    let (s, _) = session(fake(0.0), Mode::Instant).await;
    assert_eq!(s.play(p(0, 0)).await, Err(SessionError::NoGame));
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    // AI may still be thinking -> Busy or NotYourTurn.
    let r = s.play(p(1, 1)).await;
    assert!(
        matches!(r, Err(SessionError::Busy | SessionError::NotYourTurn)),
        "{r:?}"
    );
    settle(&s).await;
    assert!(matches!(
        s.play(p(4, 4)).await,
        Err(SessionError::Game(go_core::GameError::Illegal(_)))
    ));
}

#[tokio::test]
async fn ai_moves_first_when_human_is_white() {
    let (s, rec) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame {
        human: Color::White,
        ..NewGame::default()
    })
    .await
    .unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.move_number, 1);
    assert_eq!(st.stones[4][4], Some(Color::Black));
    assert_eq!(st.to_move, Color::White);
    assert!(rec.rated().is_empty());
}

#[tokio::test]
async fn undo_returns_to_human_turn_and_drops_rating() {
    let (s, _) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    let st = s.undo().await.unwrap();
    assert_eq!(st.move_number, 0);
    assert!(st.ratings.is_empty());
    assert_eq!(st.to_move, Color::Black);
}

#[tokio::test]
async fn engine_errors_are_reported_and_unblock() {
    let engine = FakeEngine::new(|_| Err(EngineError::Died));
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await;
    assert_eq!(rec.errors().len(), 1);
    assert!(!s.state().await.unwrap().thinking);
}

#[tokio::test]
async fn pass_pass_ends_game() {
    // Fake AI always passes.
    let engine = FakeEngine::new(|q: &Query| {
        Ok(q.analyze_turns
            .clone()
            .unwrap()
            .iter()
            .map(|&t| resp(t, if t % 2 == 0 { "B" } else { "W" }, 0.0, "pass"))
            .collect())
    });
    let (s, _) = session(engine, Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    s.play(p(4, 4)).await.unwrap();
    settle(&s).await; // AI passed
    s.pass().await.unwrap();
    let st = s.state().await.unwrap();
    assert!(st.result.is_some());
    assert!(!st.thinking);
}

#[tokio::test]
async fn passing_out_counts_with_dead_stones_removed() {
    // AI always passes; the count's ownership gives every point to Black,
    // so White's lone stone is dead.
    let engine = FakeEngine::new(|q: &Query| {
        Ok(q.analyze_turns
            .clone()
            .unwrap()
            .iter()
            .map(|&t| {
                let mut r = resp(t, if t % 2 == 0 { "B" } else { "W" }, 0.0, "pass");
                if q.include_ownership {
                    r.ownership = Some(vec![1.0; 81]);
                }
                r
            })
            .collect())
    });
    let (s, rec) = session(engine, Mode::Instant).await;
    s.new_game(NewGame {
        human: Color::White,
        ..NewGame::default()
    })
    .await
    .unwrap();
    settle(&s).await; // Black (AI) passed
    s.play(p(1, 7)).await.unwrap();
    settle(&s).await; // AI passed again
    s.pass().await.unwrap();
    settle(&s).await;
    let st = s.state().await.unwrap();
    assert_eq!(st.dead, vec![p(1, 7)]);
    assert_eq!(st.ownership.as_ref().map(Vec::len), Some(81));
    // Without the dead stone the board is empty: White wins by komi.
    assert_eq!(
        st.result,
        Some(GameResult::Score {
            winner: Some(Color::White),
            margin: NewGame::default().komi
        })
    );
    assert!(rec.errors().is_empty());
    // Undo drops the count.
    let st = s.undo().await.unwrap();
    assert!(st.result.is_none() && st.ownership.is_none() && st.dead.is_empty());
}

#[test]
fn dead_stones_follow_the_opponents_ownership() {
    let mut b = Board::new(9).unwrap();
    b.set(p(0, 0), Some(Color::Black));
    b.set(p(1, 0), Some(Color::White));
    b.set(p(2, 0), Some(Color::White));
    let mut own = vec![0.0; 81];
    own[0] = -0.9; // black stone in White's area: dead
    own[1] = 0.3; // white stone, unclear: alive
    own[2] = 0.8; // white stone in Black's area: dead
    assert_eq!(dead_stones(&b, &own), vec![p(0, 0), p(2, 0)]);
}

#[test]
fn ko_points_forbid_the_immediate_retake() {
    let mut g = Game::new(9, 7.0).unwrap();
    let gtp = |m: &str| from_gtp(m, 9).unwrap().unwrap();
    for m in ["C5", "E6", "D6", "E4", "D4", "F5", "A1", "D5", "E5"] {
        g.play(gtp(m)).unwrap();
    }
    assert_eq!(ko_points(&g), vec![gtp("D5")]);
    g.play(gtp("J9")).unwrap();
    assert!(ko_points(&g).is_empty());
}

/// Full pipeline against real KataGo. Run with:
/// `cargo test -p kiai -- --ignored live_game`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn live_game_rates_moves_with_real_katago() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let dirs = crate::paths::Dirs {
        exe_dir: None,
        resource_dir: None,
        data_dir: std::env::temp_dir().join("kiai-live-test"),
    };
    let cfg = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None, false)
        .expect("katago available");
    assert!(cfg.binary.starts_with(&root) || cfg.binary.is_file());
    let kg = engine::KataGo::spawn(&cfg).unwrap();
    tokio::time::timeout(Duration::from_secs(600), kg.wait_ready())
        .await
        .unwrap()
        .unwrap();
    let rec = Arc::new(Recorder::default());
    let s = Session::new(
        rec.clone(),
        FeedbackConfig {
            min_grade: Grade::Brilliant,
            ..FeedbackConfig::default()
        },
        Timing {
            ai_delay: Duration::ZERO,
            ..Timing::default()
        },
    );
    s.set_engine(Arc::new(kg)).await;
    s.set_visits(100).await;
    s.new_game(NewGame::default()).await.unwrap();

    // Tengen (E5) is a fine first move on 9x9; A1 later is a clear blunder.
    s.play(p(4, 4)).await.unwrap();
    for _ in 0..3000 {
        if !s.state().await.unwrap().thinking {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let first = rec.rated()[0].clone();
    assert!(first.rating.grade <= Grade::Good, "{first:?}");
    assert_eq!(s.state().await.unwrap().move_number, 2);

    let st = s.state().await.unwrap();
    let corner = if st.stones[8][0].is_none() {
        p(0, 8)
    } else {
        p(8, 0)
    };
    s.play(corner).await.unwrap();
    for _ in 0..3000 {
        if !s.state().await.unwrap().thinking {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let second = rec.rated()[1].clone();
    eprintln!("first: {:?}\nsecond: {:?}", first.rating, second.rating);
    assert!(second.rating.point_loss > 1.0, "{second:?}");
    assert!(second.rating.grade >= Grade::Inaccuracy, "{second:?}");
    assert!(rec.errors().is_empty(), "{:?}", rec.errors());
}

async fn real_katago() -> (engine::KataGo, bool) {
    let dirs = crate::paths::Dirs {
        exe_dir: None,
        resource_dir: None,
        data_dir: std::env::temp_dir().join("kiai-live-test"),
    };
    let cfg = crate::paths::katago_config(&dirs, crate::setup::Backend::Gpu, None, true).unwrap();
    let human = cfg.human_model.is_some();
    let kg = engine::KataGo::spawn(&cfg).unwrap();
    tokio::time::timeout(Duration::from_secs(600), kg.wait_ready())
        .await
        .unwrap()
        .unwrap();
    (kg, human)
}

/// The move `strength` plays in `game`, chosen like in [`Session`].
async fn choose(
    kg: &engine::KataGo,
    game: &Game,
    strength: AiStrength,
    id: &str,
    rng: &mut ai_styles::Rng,
) -> Move {
    let size = game.size();
    let mut q = Query::for_game(format!("{id}k"), game)
        .turns(vec![game.move_count()])
        .visits(if strength == AiStrength::Full { 100 } else { 1 });
    q.include_policy = strength.needs_policy();
    if let Some(profile) = strength.human_profile() {
        q = Query::human(format!("{id}h"), game, &profile);
    }
    let r = engine::collect_final(kg.analyze(q).unwrap())
        .await
        .unwrap()
        .remove(0);
    match strength {
        AiStrength::Rank { rank } => {
            ai_styles::pick_move(r.policy.as_ref().unwrap(), size, rank, rng)
        }
        AiStrength::Human { .. } | AiStrength::Pro { .. } => {
            ai_styles::pick_human_move(r.human_policy.as_ref().unwrap(), size, rng)
        }
        AiStrength::Full => match from_gtp(&r.best().unwrap().mv, size) {
            Ok(Some(point)) => Move::Play { point },
            _ => Move::Pass,
        },
    }
}

/// Average points lost per move when `strength` plays itself. The games
/// run at the same time, so KataGo can batch them.
async fn self_play_loss(
    kg: &Arc<engine::KataGo>,
    strength: AiStrength,
    size: u8,
    games: u64,
    moves: usize,
) -> f64 {
    let mut running = Vec::new();
    for g in 0..games {
        let kg = kg.clone();
        running.push(tokio::spawn(async move {
            let mut rng = ai_styles::Rng::new(g * 7919 + 1);
            let mut game = Game::new(size, 7.0).unwrap();
            while game.move_count() < moves && !game.is_over() {
                let id = format!("{strength}-{size}-{g}-{}", game.move_count());
                match choose(&kg, &game, strength, &id, &mut rng).await {
                    Move::Play { point } => {
                        game.play(point).unwrap();
                    }
                    Move::Pass => game.pass().unwrap(),
                }
            }
            let n = game.move_count();
            let q = Query::for_game(format!("{strength}-{size}-{g}-eval"), &game)
                .turns((0..=n).collect())
                .visits(100);
            let evals = engine::collect_final(kg.analyze(q).unwrap()).await.unwrap();
            let lost: f64 = evals
                .windows(2)
                .map(|w| {
                    let d = w[0].root_info.score_lead - w[1].root_info.score_lead;
                    match w[0].root_info.to_move() {
                        Color::Black => d.max(0.0),
                        Color::White => (-d).max(0.0),
                    }
                })
                .sum();
            (lost, n)
        }));
    }
    let (mut total, mut count) = (0.0, 0);
    for r in running {
        let (lost, n) = r.await.unwrap();
        total += lost;
        count += n;
    }
    let avg = total / count as f64;
    eprintln!("{size}x{size} {strength}: {avg:.2} points lost per move ({count} moves)");
    avg
}

fn human(rank: &str) -> AiStrength {
    AiStrength::Human {
        rank: rank.parse().unwrap(),
        classic: false,
    }
}

/// WP 2.7 acceptance: each level self-plays 9x9 games; KataGo then
/// measures the average point loss per move. Run with:
/// `cargo test -p kiai -- --ignored strength_levels --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn strength_levels_differ_in_self_play() {
    let kg = Arc::new(real_katago().await.0);
    let mut levels = vec![AiStrength::Full];
    // A sample of the 29 ranks; neighbours are too close to tell apart
    // in a few games.
    levels.extend(
        ["20k", "15k", "10k", "5k", "1k", "3d", "6d", "9d"].map(|r| AiStrength::Rank {
            rank: r.parse().unwrap(),
        }),
    );
    let mut table = Vec::new();
    for strength in levels {
        table.push(self_play_loss(&kg, strength, 9, 4, 40).await);
    }
    // table = [full, 20k, 15k, 10k, 5k, 1k, 3d, 6d, 9d]. Weaker levels
    // lose more; compare levels far enough apart to beat the noise.
    assert!(table[1] > table[3], "20k vs 10k: {table:?}");
    assert!(table[3] > table[5], "10k vs 1k: {table:?}");
    assert!(table[5] > table[8], "1k vs 9d: {table:?}");
    assert!(table[8] >= table[0], "9d vs full: {table:?}");
}

/// Issue #23: the human-like ranks are in the right order. Needs the
/// human net (`scripts/fetch-katago.sh --human`). Run with:
/// `cargo test -p kiai -- --ignored human_ranks --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn human_ranks_are_in_order_on_9x9() {
    human_ranks_in_order(9, 16, 40).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn human_ranks_are_in_order_on_19x19() {
    human_ranks_in_order(19, 8, 120).await;
}

async fn human_ranks_in_order(size: u8, games: u64, moves: usize) {
    let (kg, has_human) = real_katago().await;
    assert!(has_human, "human net missing");
    let kg = Arc::new(kg);
    let mut table = Vec::new();
    for rank in ["20k", "15k", "10k", "5k", "1d", "5d", "9d"] {
        table.push(self_play_loss(&kg, human(rank), size, games, moves).await);
    }
    // Neighbours may swap by chance; two steps apart they must not.
    for w in table.windows(3) {
        assert!(w[0] > w[2], "{size}x{size}: {table:?}");
    }
}

/// One KataGo for several sessions: every session counts its query ids
/// from 1, so each gets a prefix of its own.
struct Scoped(Arc<engine::KataGo>, String);

impl Engine for Scoped {
    fn analyze(&self, mut q: Query) -> Result<engine::AnalysisStream, engine::EngineError> {
        q.id = format!("{}{}", self.1, q.id);
        self.0.analyze(q)
    }
    fn terminate(&self, id: &str) {
        self.0.terminate(&format!("{}{id}", self.1));
    }
}

/// Issue #23: whole games against human-like opponents, with passes and
/// the count. The other side is played by the human net too.
async fn full_game(kg: Arc<engine::KataGo>, size: u8, rank: &str) {
    let rec = Arc::new(Recorder::default());
    let timing = Timing {
        ai_delay: Duration::ZERO,
        ..Timing::default()
    };
    let s = Session::new(rec.clone(), FeedbackConfig::default(), timing);
    s.set_engine(Arc::new(Scoped(kg.clone(), format!("{size}-{rank}-"))))
        .await;
    s.set_visits(50).await;
    s.new_game(NewGame {
        size,
        strength: human(rank),
        ..NewGame::default()
    })
    .await
    .unwrap();
    let mut rng = ai_styles::Rng::new(11);
    let started = std::time::Instant::now();
    let limit = usize::from(size) * usize::from(size) * 2;
    loop {
        let st = s.state().await.unwrap();
        assert!(rec.errors().is_empty(), "{:?}", rec.errors());
        assert!(st.move_number < limit, "{size}x{size} {rank} never ends");
        if st.result.is_some() && !st.counting {
            break;
        }
        if st.thinking || st.counting {
            tokio::time::sleep(Duration::from_millis(5)).await;
            continue;
        }
        let game = s.current_game().await.unwrap().game;
        let id = format!("me-{size}-{rank}-{}", st.move_number);
        // Pass when KataGo would, like the opponent.
        let kata = choose(&kg, &game, AiStrength::Full, &id, &mut rng).await;
        let mv = match kata {
            Move::Pass => Move::Pass,
            _ => choose(&kg, &game, human(rank), &id, &mut rng).await,
        };
        match mv {
            Move::Play { point } => s.play(point).await.unwrap(),
            Move::Pass => s.pass().await.unwrap(),
        }
    }
    let st = s.state().await.unwrap();
    eprintln!(
        "{size}x{size} {rank}: {} moves, {:?}, counted: {}, {:.0} s",
        st.move_number,
        st.result,
        st.ownership.is_some(),
        started.elapsed().as_secs_f64()
    );
}

/// `cargo test -p kiai -- --ignored human_games --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn human_games_on_9x9_run_to_the_end() {
    human_games(9).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn human_games_on_19x19_run_to_the_end() {
    human_games(19).await;
}

async fn human_games(size: u8) {
    let (kg, has_human) = real_katago().await;
    assert!(has_human, "human net missing");
    let kg = Arc::new(kg);
    let games = ["15k", "5k", "1d"].map(|rank| tokio::spawn(full_game(kg.clone(), size, rank)));
    for g in games {
        g.await.unwrap();
    }
}

/// A 9×9 game the AI is losing by `lead(turn)` points. The human fills three
/// rows; the fake AI plays E5 and D4, then passes. Returns the number of
/// moves after which it resigned.
async fn resigned_after(lead: impl Fn(usize) -> f64 + Send + Sync + 'static) -> Option<usize> {
    let engine = FakeEngine::new(move |q: &Query| {
        let mut out = answers(q, 0.0, false);
        for r in &mut out {
            r.root_info.winrate = 0.999; // Black's, the human's
            r.root_info.score_lead = lead(r.turn_number);
        }
        Ok(out)
    });
    let (s, _) = session(engine, Mode::Off).await;
    s.new_game(NewGame::default()).await.unwrap();
    for i in 0..26u8 {
        s.play(p(i % 9, i / 9)).await.unwrap();
        settle(&s).await;
        let st = s.state().await.unwrap();
        if let Some(result) = st.result {
            let winner = Color::Black;
            assert_eq!(result, GameResult::Resign { winner });
            return Some(st.move_number);
        }
    }
    None
}

#[tokio::test]
async fn a_hopeless_ai_resigns_but_not_early() {
    // Full strength on 9×9: more than 10 points, from move 32.
    assert_eq!(resigned_after(|_| 30.0).await, Some(33));
}

#[tokio::test]
async fn the_ai_plays_a_close_game_to_the_end() {
    assert_eq!(resigned_after(|_| 9.0).await, None);
}

#[tokio::test]
async fn the_ai_resigns_only_after_ten_lost_turns_in_a_row() {
    // Its turns are the odd ones: lost at 31, 33 … 49.
    let lead = |turn| if turn < 30 { 5.0 } else { 30.0 };
    assert_eq!(resigned_after(lead).await, Some(49));
}

#[tokio::test]
async fn resign() {
    let (s, _) = session(fake(0.0), Mode::Instant).await;
    s.new_game(NewGame::default()).await.unwrap();
    let st = s.resign().await.unwrap();
    assert_eq!(
        st.result,
        Some(GameResult::Resign {
            winner: Color::White
        })
    );
}

// ---- online games (two sessions over a local iroh link) ----

/// Host (Black) and guest (White), connected on this machine. Only the
/// host has a KataGo.
async fn online_pair(
    engine: FakeEngine,
    feedback: bool,
) -> ((Session, Arc<Recorder>), (Session, Arc<Recorder>)) {
    let setup = GameSetup {
        size: 9,
        komi: 7.0,
        handicap: 0,
        host: Color::Black,
        feedback,
    };
    let invite = Invite::new(net::Network::Local).await.unwrap();
    let code = invite.code().to_string();
    let waiting = tokio::spawn(invite.wait(setup.clone()));
    let offer = Offer::get(&code, net::Network::Local).await.unwrap();
    assert_eq!(offer.setup, setup);
    let guest_link = offer.accept();
    let host_link = waiting.await.unwrap().unwrap();
    let host = session(engine, Mode::Instant).await;
    let guest = session(fake(0.0), Mode::Instant).await;
    *guest.0.engine.lock().await = None;
    host.0.start_online(host_link, &setup, true).await.unwrap();
    guest
        .0
        .start_online(guest_link, &setup, false)
        .await
        .unwrap();
    (host, guest)
}

/// Waits until `f` holds for `s`'s state.
async fn until(s: &Session, f: impl Fn(&GameState) -> bool) -> GameState {
    for _ in 0..500 {
        let st = s.state().await.unwrap();
        if f(&st) {
            return st;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("condition not reached: {:?}", s.state().await.unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn online_moves_reach_the_friend_and_each_side_rates_its_own() {
    let ((host, hrec), (guest, grec)) = online_pair(fake(10.0), true).await;
    assert_eq!(guest.state().await.unwrap().human, Color::White);
    assert_eq!(
        guest.play(p(2, 2)).await,
        Err(SessionError::NotYourTurn),
        "Black moves first"
    );

    host.play(p(4, 4)).await.unwrap(); // E5
    let st = until(&guest, |s| s.move_number == 1).await;
    assert_eq!(st.stones[4][4], Some(Color::Black));
    guest.play(p(0, 0)).await.unwrap(); // A9: loses 10 points
    until(&host, |s| s.move_number == 2).await;
    until(&guest, |s| s.ratings.len() == 1).await;
    until(&host, |s| s.ratings.len() == 1).await;

    assert_eq!(hrec.rated()[0].rating.grade, Grade::Excellent);
    assert_eq!(grec.rated()[0].rating.grade, Grade::Blunder);
    assert_eq!(grec.rated()[0].move_number, 2);
    // Both know every position, so neither review needs KataGo.
    for s in [&host, &guest] {
        for _ in 0..200 {
            if s.current_game().await.unwrap().analyses.len() == 3 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let g = s.current_game().await.unwrap();
        assert_eq!(g.analyses.keys().copied().collect::<Vec<_>>(), [0, 1, 2]);
        assert!(g.pending.is_empty());
    }
    // Nobody played for the friend, and nothing was taken back.
    let st = host.state().await.unwrap();
    assert_eq!(st.move_number, 2);
    assert!(st.online.as_ref().unwrap().connected);
    assert_eq!(host.undo().await.unwrap_err(), SessionError::Online);
    assert!(hrec.errors().is_empty() && grec.errors().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn online_without_feedback_rates_nothing() {
    let ((host, hrec), (guest, grec)) = online_pair(fake(10.0), false).await;
    host.play(p(0, 0)).await.unwrap();
    until(&guest, |s| s.move_number == 1).await;
    guest.play(p(1, 1)).await.unwrap();
    let st = until(&host, |s| s.move_number == 2).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(hrec.rated().is_empty() && grec.rated().is_empty());
    assert!(st.heartbeat.is_none() && !st.urgent);
    assert!(!st.online.unwrap().feedback);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_declined_offer_starts_no_game() {
    let setup = GameSetup {
        size: 9,
        komi: 7.0,
        handicap: 0,
        host: Color::Black,
        feedback: false,
    };
    let invite = Invite::new(net::Network::Local).await.unwrap();
    let code = invite.code().to_string();
    let waiting = tokio::spawn(invite.wait(setup));
    let offer = Offer::get(&code, net::Network::Local).await.unwrap();
    offer.decline().await;
    let result = waiting.await.unwrap();
    assert!(matches!(result, Err(net::NetError::Declined)));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_hosts_count_ends_the_game_for_both() {
    let engine = FakeEngine::new(|q: &Query| {
        let mut out = answers(q, 0.0, false);
        for r in &mut out {
            r.ownership = Some(vec![1.0; 81]);
        }
        Ok(out)
    });
    let ((host, hrec), (guest, grec)) = online_pair(engine, false).await;
    host.play(p(4, 4)).await.unwrap();
    until(&guest, |s| s.move_number == 1).await;
    guest.play(p(0, 0)).await.unwrap();
    until(&host, |s| s.move_number == 2).await;
    host.pass().await.unwrap();
    until(&guest, |s| s.move_number == 3).await;
    guest.pass().await.unwrap();
    let h = until(&host, |s| s.ownership.is_some()).await;
    let g = until(&guest, |s| s.ownership.is_some()).await;
    assert_eq!((h.result, &h.dead), (g.result, &g.dead));
    assert_eq!(g.dead, [p(0, 0)]);
    assert!(hrec.errors().is_empty() && grec.errors().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn online_resign_and_two_passes_end_the_game_on_both_sides() {
    let ((host, _), (guest, _)) = online_pair(fake(10.0), false).await;
    host.pass().await.unwrap();
    until(&guest, |s| s.move_number == 1).await;
    guest.pass().await.unwrap();
    // The fake KataGo gives no ownership, so the host's count fails and
    // both keep the plain area score.
    let h = until(&host, |s| s.result.is_some() && !s.counting).await;
    let g = until(&guest, |s| s.result.is_some() && !s.counting).await;
    assert_eq!(h.result, g.result);

    let ((host, _), (guest, grec)) = online_pair(fake(10.0), false).await;
    host.resign().await.unwrap();
    let g = until(&guest, |s| s.result.is_some()).await;
    assert!(matches!(
        g.result,
        Some(GameResult::Resign {
            winner: Color::White
        })
    ));
    assert!(grec.errors().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn online_friend_leaving_is_reported() {
    let ((host, _), (guest, grec)) = online_pair(fake(10.0), false).await;
    host.new_game(NewGame::default()).await.unwrap(); // leaves the online game
    let st = until(&guest, |s| !s.online.as_ref().unwrap().connected).await;
    assert!(st.result.is_none());
    assert_eq!(grec.errors().len(), 1);
    guest.play(p(4, 4)).await.unwrap_err();
}
