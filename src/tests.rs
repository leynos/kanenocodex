//! Headless cabinet exercise using the real controls and embedded art.
use super::*;

#[test]
fn keyboard_shift_and_replay() {
    let mut app = Cabinet {
        display: None,
        view: View::new().expect("embedded sprite sheets should decode"),
        game: Game::new(1),
        sound: None,
        next: Instant::now(),
        error: None,
    };
    app.game.phase = Phase::Title;
    let title = app.view.draw(&app.game, "NO AUDIO").to_vec();
    app.press(KeyCode::Enter);
    app.press(KeyCode::ArrowUp);
    assert_eq!(app.game.cursor, 3, "up should wrap to Claude");
    app.press(KeyCode::ArrowDown);
    assert_eq!(app.game.cursor, 0, "down should wrap to Codex");
    let frame = app.view.draw(&app.game, "NO AUDIO");
    assert_eq!(
        frame.len(),
        640 * 360 * 4,
        "Pixels requires one RGBA value per pixel"
    );
    assert!(frame != title, "starting a shift should replace the title");
    app.press(KeyCode::KeyP);
    app.press(KeyCode::KeyX);
    assert_eq!(app.game.reviewed, 0, "a paused game cannot consume PRs");
    app.press(KeyCode::KeyP);
    app.press(KeyCode::KeyZ);
    assert_eq!(app.game.reviewed, 1, "one keypress consumes one PR");
    for _ in 0..4000 {
        app.game.tick();
    }
    assert_eq!(
        app.game.phase,
        Phase::Lost,
        "inactivity should cost the shift"
    );
    app.press(KeyCode::Enter);
    assert_eq!(
        (app.game.reviewed, app.game.lives),
        (0, 5),
        "retry resets the shift"
    );
}
