//! Short square-wave arpeggios. The device owns a single interruptible voice.
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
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

use crate::game::Cue;

type Notes = [u32; 4];
#[derive(Default)]
struct Playback {
    failed: AtomicBool,
    #[cfg(test)]
    audible: AtomicBool,
}

pub(crate) struct Sound {
    playback: Arc<Playback>,
    _stream: Stream,
    sender: SyncSender<Notes>,
    pub muted: bool,
}

impl Sound {
    /// Report the current switch, e.g. M MUTED when disabled.
    pub fn label(&self) -> &'static str {
        if self.playback.failed.load(Ordering::Relaxed) {
            "NO AUDIO"
        } else if self.muted {
            "M MUTED"
        } else {
            "M SOUND ON"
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
            muted: false,
        })
    }

    /// Queue a cue, e.g. ten consecutive merges raise the pitch by 200 Hz.
    pub fn play(&self, cue: Cue, combo: u16) {
        if self.muted {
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

/// Mix one decaying four-note phrase without allocating in the callback.
fn stream<T: SizedSample + FromSample<i16>>(
    device: &Device,
    cfg: StreamConfig,
    rx: Receiver<Notes>,
    playback: &Arc<Playback>,
) -> Result<Stream, cpal::Error> {
    let rate = cfg.sample_rate;
    let length = rate.div_euclid(22).max(1);
    let mut notes = [0; 4];
    let mut age = 4 * length;
    let channels = usize::from(cfg.channels);
    let health = Arc::clone(playback);
    #[cfg(test)]
    let probe = Arc::clone(playback);
    device.build_output_stream(
        cfg,
        move |out: &mut [T], _| {
            if let Ok(next) = rx.try_recv() {
                notes = next;
                age = 0;
            }
            for frame in out.chunks_mut(channels) {
                let i = usize::try_from(age.div_euclid(length)).unwrap_or_default();
                let hz = notes.get(i).copied().unwrap_or_default();
                let sample = pulse(hz, age.rem_euclid(length), rate, length);
                frame.fill(T::from_sample(sample));
                #[cfg(test)]
                if sample != 0 {
                    probe.audible.store(true, Ordering::Relaxed);
                }
                age = (age + 1).min(4 * length);
            }
        },
        move |_| health.failed.store(true, Ordering::Relaxed),
        Some(std::time::Duration::from_secs(2)),
    )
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
    let start = std::time::Instant::now();
    while !sound.playback.audible.load(Ordering::Relaxed) {
        assert!(
            start.elapsed() < std::time::Duration::from_secs(3),
            "the output callback never received a non-zero sample"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(sound.label(), "M SOUND ON", "playback must stay available");
}
