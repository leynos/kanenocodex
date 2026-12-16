//! Check the shipped score against the same audio clock as the game.
use super::*;

#[test]
fn tempo_changes_row_spacing_without_retuning_samples() {
    let mut slow = Player::load(8000).expect("valid embedded MOD");
    let mut fast = Player::load(8000).expect("valid embedded MOD");
    let mut peak = 0;
    for _ in 0..600 {
        let a = slow.frame(125);
        let b = fast.frame(180);
        assert_eq!(a, b, "tempo cannot affect sample pitch before the next row");
        peak = peak.max(a.0.abs());
    }
    assert!(peak > 500, "the first chord must produce an audible level");
    for _ in 0..300 {
        slow.frame(125);
        fast.frame(180);
    }
    assert_eq!(slow.row, 1, "125 BPM still plays the first row");
    assert_eq!(fast.row, 2, "180 BPM should have advanced one extra row");
}

#[test]
fn pause_holds_position_and_full_score_wraps() {
    let mut player = Player::load(8000).expect("score should load");
    let first: Vec<_> = (0..960).map(|_| player.frame(125)).collect();
    for _ in 0..1000 {
        assert_eq!(player.frame(0), (0, 0), "pause must hold in silence");
    }
    for _ in 1..512 {
        for _ in 0..960 {
            player.frame(125);
        }
    }
    let replay: Vec<_> = (0..960).map(|_| player.frame(125)).collect();
    assert_eq!(first, replay, "the loop must land on the opening downbeat");
}

#[test]
fn pressure_follows_queue_and_wave() {
    let mut game = Game::new(3);
    let busy = tempo(&game);
    for lane in &mut game.lanes {
        lane.clear();
    }
    let calm = tempo(&game);
    assert!(busy > calm, "more PRs should speed up the groove");
    game.reviewed = 32;
    assert!(tempo(&game) > calm, "the final wave should raise the floor");
    game.freeze = 1;
    assert_eq!(tempo(&game), 108, "a coffee break should slow the groove");
    game.phase = Phase::Paused;
    assert_eq!(tempo(&game), 0, "pause must stop the tracker");
}

#[test]
fn score_uses_only_supported_protracker_events() {
    let player = Player::load(44100).expect("embedded module must decode");
    let song = &player.module;
    assert_eq!(song.num_channels, 4, "mixer expects four channels");
    assert_eq!(song.length, 8, "score must span eight patterns");
    for sample in &song.sample_info {
        assert!(
            sample.repeat_length <= 1 && sample.finetune == 0,
            "use one-shots at natural tuning"
        );
        assert_eq!(
            sample.data.len(),
            usize::from(sample.length) * 2,
            "sample data must be complete"
        );
    }
    for cell in song
        .patterns
        .iter()
        .flat_map(|p| &p.rows)
        .flat_map(|r| &r.channels)
    {
        assert_eq!(
            cell.effect, 0,
            "the cabinet supplies the tempo and supports no tracker effects"
        );
        assert_eq!(
            cell.period == 0,
            cell.sample_number == 0,
            "each note must supply an instrument"
        );
    }
}

#[test]
fn restart_clears_sustaining_voices() {
    let mut player = Player::load(48000).expect("the score should load");
    let opening: Vec<_> = (0..8000).map(|_| player.frame(152)).collect();
    player.restart();
    let retry: Vec<_> = (0..8000).map(|_| player.frame(152)).collect();
    assert_eq!(
        opening, retry,
        "retry must start with clean voices on row zero"
    );
}
