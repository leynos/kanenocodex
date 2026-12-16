//! Mix the tracker and interruptible arcade cues on one desktop stream.
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU16, Ordering},
    mpsc::{Receiver, SyncSender, sync_channel},
};

use cpal::{
    Device,
    FromSample,
    SizedSample,
    Stream,
    StreamConfig,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use crate::{
    game::{Cue, Game},
    music::{self, Player},
};

type Notes = [u32; 4];
#[derive(Default)]
struct Playback {
    failed: AtomicBool,
    tempo: AtomicU16,
    restart: AtomicBool,
    muted: AtomicBool,
    music_off: AtomicBool,
    #[cfg(test)]
    audible: AtomicBool,
}

pub(crate) struct Sound {
    playback: Arc<Playback>,
    _stream: Stream,
    sender: SyncSender<Notes>,
}

impl Sound {
    /// Publish the latest pressure, e.g. pause sets tempo to zero.
    pub fn sync(&self, game: &Game) {
        self.playback
            .tempo
            .store(music::tempo(game), Ordering::Relaxed);
    }

    /// Toggle the master switch, e.g. to silence all voices.
    pub fn toggle_master(&self) { self.playback.muted.fetch_xor(true, Ordering::Relaxed); }

    /// Toggle the score, e.g. to hear only the verdict cues.
    pub fn toggle_music(&self) { self.playback.music_off.fetch_xor(true, Ordering::Relaxed); }

    /// Report the current switches, e.g. M MUTED when disabled.
    pub fn label(&self) -> &'static str {
        if self.playback.failed.load(Ordering::Relaxed) {
            "NO AUDIO"
        } else if self.playback.muted.load(Ordering::Relaxed) {
            "M MUTED"
        } else if self.playback.music_off.load(Ordering::Relaxed) {
            "M ON  N FX ONLY"
        } else {
            "M ON  N MUSIC"
        }
    }

    /// Start the default output device. For example, unavailable audio yields an error.
    pub fn open() -> Result<Self, Box<dyn std::error::Error>> {
        let host = cpal::default_host();
        let device = host.default_output_device().ok_or("no output device")?;
        let supported = device.default_output_config()?;
        // WSLg can buffer seconds of silence with the server default.
        #[cfg(target_os = "linux")]
        let buffer_size = if host.id() == cpal::HostId::PulseAudio {
            cpal::BufferSize::Fixed(512)
        } else {
            cpal::BufferSize::Default
        };
        #[cfg(not(target_os = "linux"))]
        let buffer_size = cpal::BufferSize::Default;
        let config = StreamConfig {
            buffer_size,
            ..supported.config()
        };
        let (sender, rx) = sync_channel(4);
        let playback = Arc::new(Playback::default());
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => stream::<f32>(&device, config, rx, &playback)?,
            cpal::SampleFormat::I16 => stream::<i16>(&device, config, rx, &playback)?,
            cpal::SampleFormat::U16 => stream::<u16>(&device, config, rx, &playback)?,
            _ => return Err("unsupported output format".into()),
        };
        stream.play()?;
        Ok(Self {
            _stream: stream,
            playback,
            sender,
        })
    }

    /// Queue a cue, e.g. ten consecutive merges raise the pitch by 200 Hz.
    pub fn play(&self, cue: Cue, combo: u16) {
        if cue == Cue::Start {
            self.playback.restart.store(true, Ordering::Relaxed);
        }
        if self.playback.muted.load(Ordering::Relaxed) {
            return;
        }
        let lift = 20 * u32::from(combo.min(10));
        let notes = match cue {
            Cue::Move => [780, 0, 0, 0],
            Cue::Drop => [310, 0, 0, 0],
            Cue::Start => [392, 523, 659, 784],
            Cue::Empty => [140, 0, 0, 0],
            Cue::Merge => [523 + lift, 659 + lift, 784 + lift, 0],
            Cue::Reject => [880 + lift, 440 + lift, 660 + lift, 0],
            Cue::Wrong => [180, 125, 90, 65],
            Cue::Late => [330, 220, 165, 110],
            Cue::Coffee => [440, 660, 880, 1320],
        };
        // Drop excess cues instead of blocking the window on an audio callback.
        let _delivery = self.sender.try_send(notes);
    }
}

struct Mixer {
    music: Player,
    notes: Notes,
    age: u32,
    rate: u32,
    length: u32,
}

impl Mixer {
    /// Decode samples and allocate all score storage before the callback.
    fn new(rate: u32) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            music: Player::load(rate)?,
            notes: [0; 4],
            age: 0,
            rate,
            length: rate.div_euclid(22).max(1),
        })
    }

    /// Consume control changes once per buffer.
    fn update(&mut self, state: &Playback, rx: &Receiver<Notes>) {
        if state.restart.swap(false, Ordering::Relaxed) {
            self.music.restart();
        }
        if let Ok(next) = rx.try_recv() {
            self.notes = next;
            self.age = 0;
        }
        if state.muted.load(Ordering::Relaxed) {
            self.notes = [0; 4];
        }
    }

    /// Keep the cue oscillator independent of row and sample timing.
    fn cue(&mut self) -> i16 {
        let i = usize::try_from(self.age.div_euclid(self.length)).unwrap_or_default();
        let hz = self.notes.get(i).copied().unwrap_or_default();
        let sample = pulse(hz, self.age.rem_euclid(self.length), self.rate, self.length);
        self.age = (self.age + 1).min(4 * self.length);
        sample
    }

    /// Route stereo to the front pair and preserve both sides on mono devices.
    fn fill<T: SizedSample + FromSample<i16>>(
        &mut self,
        out: &mut [T],
        channels: usize,
        state: &Playback,
    ) {
        let bpm = state.tempo.load(Ordering::Relaxed);
        let mute = state.muted.load(Ordering::Relaxed);
        let score = !mute && !state.music_off.load(Ordering::Relaxed);
        for frame in out.chunks_mut(channels) {
            let (left, right) = self.music.frame(bpm);
            let cue = if mute { 0 } else { self.cue() };
            let stereo = if score {
                (left + cue, right + cue)
            } else {
                (cue, cue)
            };
            write_frame(frame, stereo);
            #[cfg(test)]
            if stereo != (0, 0) {
                state.audible.store(true, Ordering::Relaxed);
            }
        }
    }
}

/// Silence unused surround channels.
fn write_frame<T: SizedSample + FromSample<i16>>(frame: &mut [T], (left, right): (i16, i16)) {
    match frame {
        [mono] => *mono = T::from_sample(left.midpoint(right)),
        [l, r, rest @ ..] => {
            *l = T::from_sample(left);
            *r = T::from_sample(right);
            rest.fill(T::from_sample(0));
        }
        [] => {}
    }
}

/// Keep a single audio clock for the tracker and effects.
fn stream<T: SizedSample + FromSample<i16>>(
    device: &Device,
    cfg: StreamConfig,
    rx: Receiver<Notes>,
    playback: &Arc<Playback>,
) -> Result<Stream, Box<dyn std::error::Error>> {
    let mut mixer = Mixer::new(cfg.sample_rate)?;
    let channels = usize::from(cfg.channels);
    let state = Arc::clone(playback);
    let health = Arc::clone(playback);
    Ok(device.build_output_stream(
        cfg,
        move |out: &mut [T], _| {
            mixer.update(&state, &rx);
            mixer.fill(out, channels, &state);
        },
        move |_| health.failed.store(true, Ordering::Relaxed),
        Some(std::time::Duration::from_secs(2)),
    )?)
}

/// Fade to zero at each note boundary.
fn pulse(hz: u32, time: u32, rate: u32, length: u32) -> i16 {
    if hz == 0 {
        return 0;
    }
    let amplitude = i16::try_from((2600 * (length - time)).div_euclid(length)).unwrap_or_default();
    if (time * hz).rem_euclid(rate) < rate >> 1 {
        amplitude
    } else {
        -amplitude
    }
}

#[test]
fn pulse_has_both_polarities_and_rests() {
    let wave = (0..2000).map(|t| pulse(440, t, 44100, 2000));
    assert!(
        wave.clone().any(|s| s > 0),
        "tone should have positive samples"
    );
    assert!(
        wave.clone().any(|s| s < 0),
        "tone should have negative samples"
    );
    assert_eq!(pulse(0, 1, 44100, 2000), 0, "rests must be silent");
}

/// Exercise the actual desktop output when a playback server is available.
#[test]
#[ignore = "requires a live audio device and plays the clock-in cue"]
fn desktop_playback() {
    let sound = Sound::open().expect("desktop playback should open");
    sound.play(Cue::Start, 0);
    wait_for_signal(&sound);
    drop(sound);
    let music = Sound::open().expect("desktop music stream should open");
    music.sync(&Game::new(7));
    wait_for_signal(&music);
}

/// Bound the live test even when a backend silently stops invoking its callback.
#[cfg(test)]
fn wait_for_signal(sound: &Sound) {
    let start = std::time::Instant::now();
    while !sound.playback.audible.load(Ordering::Relaxed) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(3),
            "the output callback never received a non-zero sample"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        sound.label(),
        "M ON  N MUSIC",
        "playback must stay available"
    );
}

#[test]
fn music_switch_preserves_cues_and_master_silences_both() {
    let mut mixer = Mixer::new(44100).expect("embedded score must decode");
    let controls = Playback::default();
    controls.tempo.store(150, Ordering::Relaxed);
    let mut output = [0_i16; 2048];
    mixer.fill(&mut output, 2, &controls);
    assert!(
        output.iter().any(|&sample| sample != 0),
        "the score must play without cues"
    );
    controls.music_off.store(true, Ordering::Relaxed);
    mixer.fill(&mut output, 2, &controls);
    assert!(
        output.iter().all(|&sample| sample == 0),
        "music switch should silence the score"
    );
    let (tx, rx) = sync_channel(1);
    tx.try_send([440; 4]).expect("test channel starts empty");
    mixer.update(&controls, &rx);
    mixer.fill(&mut output, 2, &controls);
    assert!(
        output.iter().any(|&sample| sample != 0),
        "verdicts must survive the music switch"
    );
    controls.music_off.store(false, Ordering::Relaxed);
    controls.muted.store(true, Ordering::Relaxed);
    mixer.update(&controls, &rx);
    mixer.fill(&mut output, 2, &controls);
    assert!(
        output.iter().all(|&sample| sample == 0),
        "master mute must silence all five voices"
    );
}
