//! Exercise the same decisions as the keyboard adapter.
use rstest::rstest;

use super::*;

#[rstest]
#[case([0,7,8])]
#[case([6,1,10])]
#[case([8,10,2])]
#[case([3,14,8])]
#[case([8,4,11])]
#[case([11,12,5])]
fn reject_any_forbidden_tile(#[case] tiles: [u8; 3]) {
    assert!(Request { tiles, age: 0 }.dirty(), "should reject {tiles:?}");
}

#[test]
fn unattended_shift_burns_out() {
    let mut game = Game::new(42);
    for _ in 0..4000 {
        game.tick();
    }
    assert_eq!(
        game.phase,
        Phase::Lost,
        "missed deadlines must end the shift"
    );
    assert_eq!(game.lives, 0, "each miss costs one heart");
}

#[test]
fn perfect_run_can_clear_every_wave() {
    let mut game = Game::new(19);
    for _ in 0..5000 {
        game.tick();
        if let Some((i, dirty)) = game
            .lanes
            .iter()
            .enumerate()
            .find_map(|(i, l)| l.front().map(|p| (i, p.dirty())))
        {
            game.cursor = i;
            game.judge(dirty);
        }
    }
    assert_eq!(
        game.phase,
        Phase::Won,
        "all 48 verdicts should close the shift"
    );
    assert_eq!(game.score, 43500, "points must cap at ten times base");
}

#[test]
fn pause_and_coffee_preserve_deadlines() {
    let mut game = Game::new(21);
    game.phase = Phase::Paused;
    game.tick();
    assert_eq!(game.judge(true), Cue::Empty, "paused input must be ignored");
    game.phase = Phase::Running;
    game.coffee = 6;
    assert_eq!(game.drink(), Cue::Coffee, "full meter should freeze play");
    for _ in 0..180 {
        game.tick();
    }
    assert_eq!(
        game.lanes.first().and_then(|l| l.front()).map(|p| p.age),
        Some(300),
        "no belt motion during freeze"
    );
}

#[test]
fn quick_reviews_keep_a_choice_of_lanes() {
    let mut game = Game::new(4);
    for i in 0..3 {
        game.cursor = i;
        game.judge(true);
    }
    for _ in 0..24 {
        game.tick();
    }
    assert!(
        game.lanes.iter().filter(|lane| !lane.is_empty()).count() >= 2,
        "fast reviewers should have another lane within 400 ms"
    );
}

#[rstest]
#[case(true, Cue::Reject, 5)]
#[case(false, Cue::Wrong, 4)]
fn verdict_consumes_only_front(#[case] reject: bool, #[case] expected: Cue, #[case] lives: u8) {
    let mut game = Game::new(14);
    let queue = game.lanes.first_mut().expect("four lanes");
    *queue = VecDeque::from([
        Request {
            tiles: [9, 2, 15],
            age: 550,
        },
        Request {
            tiles: [6, 7, 8],
            age: 0,
        },
    ]);
    assert_eq!(game.judge(reject), expected, "RSI must be blocked");
    assert_eq!(game.lives, lives, "only a bad call costs a life");
    assert_eq!(
        game.judge(false),
        Cue::Merge,
        "the clean follow-up remains actionable"
    );
    assert_eq!(game.judge(false), Cue::Empty, "no duplicate verdicts");
    assert_eq!(game.reviewed, 2, "an empty lane consumes no quota");
}
