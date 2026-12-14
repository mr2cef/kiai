//! Parses recorded real KataGo output.

use engine::EngineMessage;

#[test]
fn parses_recorded_opening() {
    let data = include_str!("fixtures/opening_19x19.jsonl");
    let responses: Vec<_> = data
        .lines()
        .map(|l| match EngineMessage::parse(l).unwrap() {
            EngineMessage::Analysis(r) => r,
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(responses.len(), 2);
    let r1 = &responses[0];
    assert_eq!(r1.turn_number, 1);
    assert_eq!(r1.root_info.to_move(), go_core::Color::White);
    assert!(r1.best().is_some());
    assert_eq!(r1.ranked()[0].order, 0);
    assert!(r1.find("d4").is_some());
    assert!((0.0..=1.0).contains(&r1.root_info.winrate));
}
