//! Compose one 640 by 360 arcade frame from the fixed clock and sprite sheets.
mod ink;
use ink::{Art, BLUE, Canvas, Colour, GOLD, INK, MINT, RED, STEEL, WHITE};

use crate::game::{Cue, DEADLINE, Game, Phase, Request};

const AGENTS: [(&str, Colour); 4] = [
    ("CODEX", MINT),
    ("GEMINI", BLUE),
    ("DEEPSEEK", [116, 164, 255]),
    ("CLAUDE", [255, 146, 57]),
];
const HAZARDS: [&str; 6] = ["BELL", "GOBLIN", "RSI", "SHOGOTH", "PELICAN", "PURPLE CARD"];

pub(crate) struct View {
    art: Art,
    frame: Canvas,
    pub quiet: bool,
    clock: i32,
    pop: Option<(Cue, i32, i32)>,
    recoil: i32,
}

impl View {
    /// Load all cabinet art, e.g. once before opening the window.
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let art = Art::load()?;
        Ok(Self {
            frame: Canvas(art.office.clone()),
            art,
            clock: 0,
            quiet: false,
            pop: None,
            recoil: 0,
        })
    }

    /// Start a brief response, e.g. Wrong kicks the selected belt.
    pub fn respond(&mut self, cue: Cue, lane: usize) {
        if cue == Cue::Start {
            self.pop = None;
            self.recoil = 0;
        }
        if matches!(cue, Cue::Wrong | Cue::Late) {
            self.recoil = 9;
        }
        if !matches!(cue, Cue::Move | Cue::Drop | Cue::Start) {
            self.pop = Some((cue, 0, 64 + 64 * i32::try_from(lane).unwrap_or_default()));
        }
    }

    /// Advance animations once, e.g. 30 calls expire a verdict.
    pub fn advance(&mut self) {
        self.clock = (self.clock + 1).rem_euclid(3600);
        self.recoil = (self.recoil - 1).max(0);
        self.pop = self
            .pop
            .and_then(|(cue, t, y)| (t < 29).then_some((cue, t + 1, y)));
    }

    /// Return a packed RGBA frame, e.g. for `Pixels::frame_mut`.
    pub fn draw(&mut self, game: &Game, sound: &str) -> &[u8] {
        self.frame.0.clone_from(&self.art.office);
        let t = if self.quiet { 0 } else { self.clock };
        if !self.quiet {
            self.office(t);
        }
        if game.phase == Phase::Title {
            self.title(t);
        } else {
            self.hud(game);
            self.belts(game, t);
            self.feedback();
            self.overlay(game);
        }
        self.legend();
        self.frame.text((10, 346, 1), sound, BLUE);
        self.frame.text(
            (115, 346, 1),
            if self.quiet {
                "F LOW MOTION"
            } else {
                "F FULL FX"
            },
            BLUE,
        );
        self.frame.text(
            (220, 346, 1),
            "UP/DOWN LANE    Z MERGE    X REJECT    SPACE COFFEE    P PAUSE",
            WHITE,
        );
        self.frame.0.as_raw()
    }

    /// Alternate keystroke accents and let a bead of sweat fall from the temple.
    fn office(&mut self, t: i32) {
        let c = &mut self.frame;
        let y = t.rem_euclid(90);
        if y < 42 {
            let drop = 187 + ((y * y) >> 6);
            c.rect([180, drop, 3, 5], BLUE);
            c.rect([181, drop - 2, 1, 5], WHITE);
        }
        let key = if t & 4 == 0 { 160 } else { 218 };
        for i in 0..6 {
            c.rect([key + i, 259 - i, 2, 2], GOLD);
            c.rect([key - 5, 257 - i, 2, 2], WHITE);
        }
        if t.rem_euclid(130) < 10 {
            c.rect([206, 171, 2, 12], WHITE);
            c.rect([201, 176, 12, 2], WHITE);
        }
    }

    /// Keep the blocked tile list visible during every phase.
    fn legend(&mut self) {
        let c = &mut self.frame;
        c.rect([0, 293, 640, 67], INK);
        c.rect([0, 293, 640, 2], RED);
        c.text((10, 307, 2), "REJECT", RED);
        c.text((11, 327, 1), "ANY OF THESE", WHITE);
        for ((x, name), sprite) in (131..).step_by(89).zip(HAZARDS).zip(&self.art.icons) {
            c.sprite((x - 16, 296), sprite);
            c.centre((x, 329, 1), name, WHITE);
        }
        c.rect([0, 341, 640, 1], STEEL);
    }

    /// Give the title an attract-mode cast and a short playable brief.
    fn title(&mut self, t: i32) {
        let c = &mut self.frame;
        c.sprite((272, 3), &self.art.logo);
        for ((x, bot), (name, colour)) in (305..).step_by(88).zip(&self.art.bots).zip(AGENTS) {
            c.sprite((x - 23, 147 + bob(t + x)), bot);
            c.rect([x - 27, 195, 54, 11], INK);
            c.centre((x, 197, 1), name, colour);
        }
        c.rect([263, 211, 368, 75], INK);
        c.rect([263, 211, 368, 2], BLUE);
        c.centre(
            (447, 220, 1),
            "REVIEW THE LEFTMOST PR IN EACH LANE BEFORE IT HITS!",
            WHITE,
        );
        c.centre(
            (447, 234, 1),
            "REJECT IF ANY TILE MATCHES BELOW. MERGE THE REST.",
            MINT,
        );
        c.centre((447, 254 + bob(t), 2), "> ENTER TO CLOCK IN", GOLD);
        c.rect([5, 7, 240, 31], INK);
        c.text((11, 13, 1), "RSI / RECURSIVE SELF-IMPROVEMENT", GOLD);
        c.text((11, 25, 1), "MY WRIST BEGS TO DIFFER.", WHITE);
    }

    /// Score and health stay anchored during recoil.
    fn hud(&mut self, g: &Game) {
        let c = &mut self.frame;
        c.rect([0, 0, 640, 32], INK);
        c.rect([0, 30, 640, 2], BLUE);
        c.text((9, 6, 1), "SENIOR DEV", GOLD);
        c.text((9, 17, 1), "OVERTIME", RED);
        for i in 0..i32::from(g.lives) {
            c.sprite((79 + i * 22, 4), &self.art.hearts);
        }
        c.text((211, 8, 2), &format!("{:06}", g.score), WHITE);
        c.text((306, 8, 2), &format!("X{:02}", g.combo), GOLD);
        c.text(
            (363, 5, 1),
            &format!("WAVE {}   PR {:02}/48", g.wave(), g.reviewed),
            BLUE,
        );
        c.rect([363, 18, 96, 5], STEEL);
        c.rect([363, 18, 2 * i32::from(g.reviewed), 5], MINT);
        let label = match (g.freeze, g.coffee) {
            (1.., _) => "FROZEN!",
            (_, 6) => "SPACE!",
            _ => "COFFEE",
        };
        c.text((485, 12, 1), label, GOLD);
        for i in 0..6 {
            let colour = if i < i32::from(g.coffee) { GOLD } else { STEEL };
            c.rect([530 + 17 * i, 9, 14, 12], colour);
        }
    }

    /// Tile the four belts, highlighting only the actionable request.
    fn belts(&mut self, g: &Game, t: i32) {
        let kick = if self.quiet {
            0
        } else {
            (self.recoil.rem_euclid(3) - 1) * (self.recoil >> 1)
        };
        for (i, ((y, lane), (name, colour))) in
            (36..).step_by(64).zip(&g.lanes).zip(AGENTS).enumerate()
        {
            let selected = i == g.cursor;
            let c = &mut self.frame;
            let edge = if selected { GOLD } else { STEEL };
            c.rect([252 + kick, y, 382, 60], edge);
            c.rect([254 + kick, y + 2, 378, 56], INK);
            let offset = if g.freeze > 0 {
                0
            } else {
                (t >> 1).rem_euclid(16)
            };
            for x in (273..568).step_by(16) {
                c.rect([x - offset, y + 5, 10, 2], STEEL);
                c.rect([x - offset, y + 53, 10, 2], STEEL);
            }
            c.rect([256, y + 8, 3, 44], RED);
            if selected {
                c.text((232 + kick, y + 20, 3), ">", GOLD);
            }
            if let Some(bot) = self.art.bots.get(i) {
                c.sprite((580, y + 2 + bob(t + y)), bot);
            }
            c.centre((603, y + 49, 1), name, colour);
            for (j, pr) in lane.iter().enumerate() {
                self.bundle(pr, y, selected && j == 0);
            }
        }
    }

    /// Use a common distance scale so relative urgency is visible across lanes.
    fn bundle(&mut self, pr: &Request, y: i32, active: bool) {
        let c = &mut self.frame;
        let left = i32::from(DEADLINE.saturating_sub(pr.age));
        let x = 261 + (left * 21).div_euclid(60);
        let colour = if active { GOLD } else { [128, 152, 205] };
        c.rect([x, y + 10, 102, 40], colour);
        c.rect([x + 2, y + 12, 98, 36], [30, 29, 63]);
        c.rect(
            [x + 2, y + 47, left.div_euclid(6), 2],
            if left < 150 { RED } else { MINT },
        );
        for (dx, id) in [3, 35, 67].into_iter().zip(pr.tiles) {
            if let Some(tile) = self.art.icons.get(usize::from(id)) {
                c.sprite((x + dx, y + 13), tile);
            }
        }
        if left < 150 {
            c.text((x - 9, y + 23, 2), "!", RED);
        }
    }

    /// Confine sparks and floating verdicts to the operator side of the desk.
    fn feedback(&mut self) {
        let Some((cue, t, y)) = self.pop else {
            return;
        };
        let (word, col) = match cue {
            Cue::Merge => ("MERGED!", MINT),
            Cue::Reject => ("BLOCKED!", GOLD),
            Cue::Wrong => ("BAD CALL!", RED),
            Cue::Late => ("TOO LATE!", RED),
            Cue::Coffee => ("TIME STOP!", BLUE),
            _ => ("NOT READY", WHITE),
        };
        let c = &mut self.frame;
        let lift = if self.quiet { 0 } else { (t * (60 - t)) >> 6 };
        c.rect([94, y - lift - 10, 132, 22], INK);
        c.centre((160, y - lift - 6, 2), word, col);
        if !self.quiet && t < 18 {
            for i in -4_i32..=4 {
                c.rect(
                    [
                        221 - t * (6 - i.abs()),
                        y + ((i * t) >> 1) + ((t * t) >> 4),
                        3,
                        3,
                    ],
                    col,
                );
            }
        }
    }

    /// Keep end screens on the operator side so the last board remains readable.
    fn overlay(&mut self, g: &Game) {
        let (title, action) = match g.phase {
            Phase::Won => ("SHIPPED!", "ENTER / NEW SHIFT"),
            Phase::Lost => ("BURNOUT", "ENTER / RETRY"),
            Phase::Paused => ("PAUSED", "P / RESUME"),
            _ => return,
        };
        let c = &mut self.frame;
        if g.phase == Phase::Won && !self.quiet {
            for (i, colour) in (0_i32..48).zip([MINT, GOLD].into_iter().cycle()) {
                let y = 32 + (self.clock * (2 + i.rem_euclid(3)) + i * 43).rem_euclid(254);
                c.rect([(i * 73).rem_euclid(640), y, 4, 3], colour);
            }
        }
        c.rect([12, 110, 220, 76], GOLD);
        c.rect([14, 112, 216, 72], INK);
        c.centre((122, 124, 3), title, WHITE);
        c.centre((122, 160, 1), action, GOLD);
    }
}

/// Step through four resting poses on an arcade animation clock.
const fn bob(t: i32) -> i32 {
    match (t >> 3) & 3 {
        0 => -1,
        2 => 1,
        _ => 0,
    }
}
