//! Desktop cabinet for Kane no Codex.
mod audio;
mod game;
mod music;
#[cfg(test)]
mod tests;
mod view;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use audio::Sound;
use game::{Cue, Game, Phase};
use pixels::{Pixels, SurfaceTexture};
use view::View;
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Window, WindowId},
};

type Failure = Box<dyn std::error::Error>;
const STEP: Duration = Duration::from_nanos(16_666_667);

struct Cabinet {
    display: Option<(Arc<Window>, Pixels<'static>)>,
    view: View,
    game: Game,
    sound: Option<Sound>,
    next: Instant,
    error: Option<Failure>,
}

/// Open the arcade window and play until the player exits.
///
/// # Errors
///
/// Returns asset, desktop event loop or graphics failures.
///
/// # Examples
///
/// ```no_run
/// kane_no_codex::run()?; // Closing the window returns control.
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn run() -> Result<(), Failure> {
    let events = EventLoop::new()?;
    let mut game = Game::new(0);
    game.phase = Phase::Title;
    let mut app = Cabinet {
        display: None,
        game,
        view: View::new()?,
        sound: Sound::open().ok(),
        next: Instant::now(),
        error: None,
    };
    events.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

impl Cabinet {
    /// Exit on Escape and pass physical controls through unchanged.
    fn keyboard(&mut self, events: &ActiveEventLoop, key: PhysicalKey) {
        match key {
            PhysicalKey::Code(KeyCode::Escape) => events.exit(),
            PhysicalKey::Code(code) => self.press(code),
            PhysicalKey::Unidentified(_) => {}
        }
    }

    /// Consume at most five steps after a stall.
    fn catch_up(&mut self, now: Instant) {
        while self.next <= now {
            if self.game.phase != Phase::Paused {
                self.view.advance();
            }
            if let Some((lane, cue)) = self.game.tick() {
                self.respond(lane, cue);
            }
            self.next += STEP;
        }
    }

    /// Keep the native window alive for the entire surface lifetime.
    fn open(&mut self, events: &ActiveEventLoop) -> Result<(), Failure> {
        let options = Window::default_attributes()
            .with_title("Kane no Codex")
            .with_inner_size(PhysicalSize::new(1280, 720))
            .with_min_inner_size(PhysicalSize::new(640, 360));
        let window = Arc::new(events.create_window(options)?);
        let size = window.inner_size();
        let surface = SurfaceTexture::new(size.width, size.height, Arc::clone(&window));
        self.display = Some((window, Pixels::new(640, 360, surface)?));
        Ok(())
    }

    /// Couple each gameplay event to its sound and visual response.
    fn respond(&mut self, lane: usize, cue: Cue) {
        self.view.respond(cue, lane);
        if let Some(sound) = &self.sound {
            sound.play(cue, self.game.combo);
        }
    }

    /// Handle global switches separately from the active review keys.
    fn press(&mut self, key: KeyCode) {
        match key {
            KeyCode::KeyF => self.view.quiet = !self.view.quiet,
            KeyCode::KeyM => {
                if let Some(sound) = &self.sound {
                    sound.toggle_master();
                }
            }
            KeyCode::KeyN => {
                if let Some(sound) = &self.sound {
                    sound.toggle_music();
                }
            }
            KeyCode::KeyP | KeyCode::Enter => self.transition(key),
            _ if self.game.phase == Phase::Running => self.review(key),
            _ => {}
        }
    }

    /// A fresh shift owns a fresh random sequence.
    fn transition(&mut self, key: KeyCode) {
        match self.game.phase {
            Phase::Running if key == KeyCode::KeyP => self.game.phase = Phase::Paused,
            Phase::Paused => self.game.phase = Phase::Running,
            Phase::Title | Phase::Won | Phase::Lost if key == KeyCode::Enter => {
                self.game = Game::new(fastrand::u64(..));
                self.respond(0, Cue::Start);
            }
            _ => {}
        }
    }

    /// Wrap lane selection at either end of the board.
    fn review(&mut self, key: KeyCode) {
        let g = &mut self.game;
        let cue = match key {
            KeyCode::ArrowUp => {
                g.cursor = (g.cursor + 3) & 3;
                Cue::Move
            }
            KeyCode::ArrowDown => {
                g.cursor = (g.cursor + 1) & 3;
                Cue::Move
            }
            KeyCode::KeyZ | KeyCode::KeyX => g.judge(key == KeyCode::KeyX),
            KeyCode::Space => g.drink(),
            _ => return,
        };
        let lane = g.cursor;
        self.respond(lane, cue);
    }

    /// Skip zero-sized surfaces while minimized.
    fn paint(&mut self, event: &WindowEvent) -> Result<(), Failure> {
        let Some((_, pixels)) = &mut self.display else {
            return Ok(());
        };
        match event {
            WindowEvent::Resized(s) if s.width > 0 && s.height > 0 => {
                pixels.resize_surface(s.width, s.height)?;
            }
            WindowEvent::RedrawRequested => {
                let status = self.sound.as_ref().map_or("NO AUDIO", Sound::label);
                pixels
                    .frame_mut()
                    .copy_from_slice(self.view.draw(&self.game, status));
                pixels.render()?;
            }
            _ => {}
        }
        Ok(())
    }
}

impl ApplicationHandler for Cabinet {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.display.is_none()
            && let Err(error) = self.open(events)
        {
            self.error = Some(error);
            events.exit();
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Focused(false) if self.game.phase == Phase::Running => {
                self.game.phase = Phase::Paused;
            }
            WindowEvent::KeyboardInput { event: key, .. }
                if !key.repeat && key.state == ElementState::Pressed =>
            {
                self.keyboard(events, key.physical_key);
            }
            _ => {
                if let Err(error) = self.paint(&event) {
                    self.error = Some(error);
                    events.exit();
                }
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        if now >= self.next {
            // Discard long stalls so resuming a laptop cannot cost a whole shift.
            self.next = self.next.max(now.checked_sub(STEP * 4).unwrap_or(now));
            self.catch_up(now);
            if let Some(sound) = &self.sound {
                sound.sync(&self.game);
            }
            if let Some((window, _)) = &self.display {
                window.request_redraw();
            }
        }
        events.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
}
