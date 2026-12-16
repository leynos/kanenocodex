//! Four-channel `ProTracker` playback for the embedded arcade score.
#[cfg(test)]
mod tests;

use modfile::ptmf::{self, PTModule, SampleInfo};

use crate::game::{Game, Phase};

/// Select beats per minute. For example, four opening PRs give 152 BPM.
pub(crate) fn tempo(game: &Game) -> u16 {
    match game.phase {
        Phase::Title => 125,
        Phase::Running if game.freeze > 0 => 108,
        Phase::Running => {
            let pending: usize = game.lanes.iter().map(std::collections::VecDeque::len).sum();
            let pressure = u16::try_from(pending).unwrap_or(8).min(8);
            120 + 12 * game.wave() + 5 * pressure
        }
        Phase::Paused | Phase::Won | Phase::Lost => 0,
    }
}

#[derive(Default, Clone, Copy)]
struct Voice {
    sample: usize,
    position: u64,
    step: u64,
}

impl Voice {
    /// Advance a signed eight-bit sample with linear interpolation in Q16.
    fn next(&mut self, samples: &[SampleInfo]) -> i32 {
        let Some(instrument) = samples.get(self.sample) else {
            return 0;
        };
        let Ok(index) = usize::try_from(self.position >> 16) else {
            return 0;
        };
        let Some(&current) = instrument.data.get(index) else {
            return 0;
        };
        let next = instrument.data.get(index + 1).copied().unwrap_or_default();
        let a = i32::from(current.cast_signed());
        let b = i32::from(next.cast_signed());
        let fraction = i32::try_from(self.position & 65535).unwrap_or_default();
        self.position += self.step;
        (a + (((b - a) * fraction) >> 16)) * i32::from(instrument.volume)
    }
}

pub(crate) struct Player {
    module: PTModule,
    voices: [Voice; 4],
    rate: u32,
    elapsed: u32,
    row: usize,
}

impl Player {
    /// Parse the built-in song once, e.g. at 48,000 output frames per second.
    pub fn load(rate: u32) -> Result<Self, Box<dyn std::error::Error>> {
        let mut bytes = include_bytes!("../../assets/merge-rush.mod").as_slice();
        let module = ptmf::read_mod(&mut bytes, false)
            .map_err(|error| format!("invalid Merge Rush module: {error:?}"))?;
        Ok(Self {
            module,
            voices: [Voice::default(); 4],
            rate,
            elapsed: rate * 15,
            row: 0,
        })
    }

    /// Rewind on a fresh shift, e.g. after the game-over screen.
    pub fn restart(&mut self) {
        self.voices = [Voice::default(); 4];
        self.elapsed = self.rate * 15;
        self.row = 0;
    }

    /// Four rows per beat. Carry the fractional row through changes of tempo.
    /// For example, zero BPM holds both the row and the sample positions.
    pub fn frame(&mut self, bpm: u16) -> (i16, i16) {
        if bpm == 0 {
            return (0, 0);
        }
        if self.elapsed >= self.rate * 15 {
            self.elapsed -= self.rate * 15;
            self.trigger();
        }
        self.elapsed += u32::from(bpm);
        let [lead, bass, chords, drums] = self
            .voices
            .each_mut()
            .map(|v| v.next(&self.module.sample_info));
        // Crossfeed the Amiga L-R-R-L layout to keep the rhythm centred on headphones.
        let left = lead + drums;
        let right = bass + chords;
        (mix(left, right), mix(right, left))
    }

    /// Read the order list, retriggering only occupied cells.
    fn trigger(&mut self) {
        let pattern = self
            .module
            .positions
            .data
            .get(self.row >> 6)
            .and_then(|&index| self.module.patterns.get(usize::from(index)));
        let Some(line) = pattern.and_then(|p| p.rows.get(self.row & 63)) else {
            return;
        };
        for (voice, cell) in self.voices.iter_mut().zip(&line.channels) {
            if cell.period != 0 && cell.sample_number != 0 {
                // PAL Paula clock. Only tracker time depends on game pressure.
                *voice = Voice {
                    sample: usize::from(cell.sample_number - 1),
                    position: 0,
                    step: (3_546_895_u64 << 16)
                        .div_euclid(u64::from(self.rate) * u64::from(cell.period)),
                };
            }
        }
        self.row = (self.row + 1).rem_euclid(usize::from(self.module.length) * 64);
    }
}

/// Leave headroom for the independent verdict voice even on a full chord.
fn mix(near: i32, far: i32) -> i16 { i16::try_from((near * 5 + far * 3) >> 5).unwrap_or_default() }
