//! Four FIFO lanes with a shared clock. No rendering or device state enters a tick.
use std::collections::VecDeque;

#[cfg(test)]
mod tests;

pub(crate) const QUOTA: u16 = 48;
pub(crate) const DEADLINE: u16 = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Title,
    Running,
    Paused,
    Won,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    Move,
    Drop,
    Merge,
    Reject,
    Wrong,
    Late,
    Coffee,
    Start,
    Empty,
}

pub(crate) struct Request {
    pub tiles: [u8; 3],
    pub age: u16,
}

impl Request {
    /// The first six atlas positions match the rejection legend.
    fn dirty(&self) -> bool { self.tiles.iter().any(|tile| *tile < 6) }

    /// Choose the verdict first so that clean bundles remain equally likely.
    fn draw(rng: &mut fastrand::Rng) -> Self {
        let mut tiles: [u8; 3] = std::array::from_fn(|_| rng.u8(6..16));
        if rng.bool() {
            if let Some(slot) = tiles.first_mut() {
                *slot = rng.u8(0..6);
            }
            rng.shuffle(&mut tiles);
        }
        Self { tiles, age: 0 }
    }
}

pub(crate) struct Game {
    pub phase: Phase,
    pub lanes: [VecDeque<Request>; 4],
    pub cursor: usize,
    pub score: u32,
    pub combo: u16,
    pub lives: u8,
    pub reviewed: u16,
    pub coffee: u16,
    pub freeze: u16,
    rng: fastrand::Rng,
    sent: u16,
    delay: u16,
}

impl Game {
    /// Start with one staggered delivery per lane. `Game::new(7)` repeats that deal.
    pub fn new(seed: u64) -> Self {
        let mut rng = fastrand::Rng::with_seed(seed);
        let lanes = [300, 200, 100, 0].map(|age| {
            let mut item = Request::draw(&mut rng);
            item.age = age;
            VecDeque::from([item])
        });
        Self {
            phase: Phase::Running,
            lanes,
            cursor: 0,
            score: 0,
            combo: 0,
            lives: 5,
            reviewed: 0,
            coffee: 0,
            freeze: 0,
            rng,
            sent: 4,
            delay: 100,
        }
    }

    /// Return the current difficulty, e.g. 16 completed reviews start wave 2.
    pub const fn wave(&self) -> u16 {
        match self.reviewed {
            0..16 => 1,
            16..32 => 2,
            _ => 3,
        }
    }

    /// Advance one sixtieth of a second. A missed PR returns its lane and Late.
    pub fn tick(&mut self) -> Option<(usize, Cue)> {
        if self.phase != Phase::Running {
            return None;
        }
        if self.freeze > 0 {
            self.freeze -= 1;
            return None;
        }
        let speed = self.wave();
        for request in self.lanes.iter_mut().flatten() {
            request.age += speed;
        }
        let late = self
            .lanes
            .iter()
            .position(|lane| lane.front().is_some_and(|pr| pr.age >= DEADLINE));
        if let Some(index) = late {
            self.lanes.get_mut(index)?.pop_front()?;
            self.resolve(false);
            return Some((index, Cue::Late));
        }
        self.deliver()
    }

    /// Leave enough belt between bundles to keep every tile legible.
    fn deliver(&mut self) -> Option<(usize, Cue)> {
        // Keep a choice of work for fast players without accelerating deadlines.
        let sparse = self.lanes.iter().filter(|lane| !lane.is_empty()).count() < 2;
        if sparse {
            self.delay = self.delay.min(24);
        }
        self.delay = self.delay.saturating_sub(1);
        if self.delay > 0 || self.sent >= QUOTA {
            return None;
        }
        let mut order = [0, 1, 2, 3];
        self.rng.shuffle(&mut order);
        let index = order.into_iter().find(|&i| {
            self.lanes
                .get(i)
                .is_some_and(|lane| lane.back().is_none_or(|pr| !sparse && pr.age >= 300))
        })?;
        self.lanes
            .get_mut(index)?
            .push_back(Request::draw(&mut self.rng));
        self.sent += 1;
        self.delay = match self.wave() {
            1 => 94,
            2 => 67,
            _ => 48,
        };
        Some((index, Cue::Drop))
    }

    /// Review only the selected front. For example, judge(true) attempts rejection.
    pub fn judge(&mut self, reject: bool) -> Cue {
        if self.phase != Phase::Running {
            return Cue::Empty;
        }
        let Some(item) = self
            .lanes
            .get_mut(self.cursor)
            .and_then(VecDeque::pop_front)
        else {
            return Cue::Empty;
        };
        let correct = item.dirty() == reject;
        self.resolve(correct);
        match (correct, reject) {
            (false, _) => Cue::Wrong,
            (true, true) => Cue::Reject,
            (true, false) => Cue::Merge,
        }
    }

    /// Settle one request, giving burnout priority over a final delivery.
    fn resolve(&mut self, correct: bool) {
        self.reviewed += 1;
        if correct {
            self.combo += 1;
            self.coffee = (self.coffee + 1).min(6);
            self.score += 100 * u32::from(self.combo.min(10));
        } else {
            self.lives -= 1;
            self.combo = 0;
        }
        if self.lives == 0 {
            self.phase = Phase::Lost;
        } else if self.reviewed == QUOTA {
            self.phase = Phase::Won;
        }
    }

    /// Spend a full meter. For example, six successes buy three seconds.
    pub const fn drink(&mut self) -> Cue {
        if !matches!(
            (self.coffee, self.freeze, self.phase),
            (6, 0, Phase::Running)
        ) {
            return Cue::Empty;
        }
        self.coffee = 0;
        self.freeze = 180;
        Cue::Coffee
    }
}
