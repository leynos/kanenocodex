//! Native-resolution blitting and a five-column arcade typeface.
use image::{
    Rgba,
    RgbaImage,
    imageops::{self, FilterType},
};

pub(super) type Colour = [u8; 3];
pub(super) const INK: Colour = [10, 9, 32];
pub(super) const GOLD: Colour = [255, 215, 59];
pub(super) const WHITE: Colour = [255, 250, 225];
pub(super) const RED: Colour = [255, 79, 101];
pub(super) const MINT: Colour = [84, 255, 181];
pub(super) const BLUE: Colour = [98, 215, 255];
pub(super) const STEEL: Colour = [63, 78, 133];

pub(super) struct Art {
    pub logo: RgbaImage,
    pub office: RgbaImage,
    pub icons: Vec<RgbaImage>,
    pub bots: Vec<RgbaImage>,
    pub hearts: RgbaImage,
}

/// Slice the source sheet once at boot.
fn sheet(bytes: &[u8], rows: u32, size: u32) -> image::ImageResult<Vec<RgbaImage>> {
    let source = image::load_from_memory(bytes)?.into_rgba8();
    let width = source.width() >> 2;
    let height = source.height().div_euclid(rows);
    let mut sprites = Vec::new();
    for y in 0..rows {
        for x in 0..4 {
            let cell = imageops::crop_imm(
                &source,
                x * width,
                y * height + ((height - width) >> 1),
                width,
                width,
            );
            let mut sprite = imageops::resize(&*cell, size, size, FilterType::Triangle);
            key_black(&mut sprite);
            sprites.push(sprite);
        }
    }
    Ok(sprites)
}

/// Remove the dark backdrop before compositing onto a moving belt.
fn key_black(sprite: &mut RgbaImage) {
    for Rgba([r, g, b, a]) in sprite.pixels_mut() {
        if (*r).max(*g).max(*b) < 18 {
            *a = 0;
        }
    }
}

impl Art {
    /// Decode embedded PNGs once at boot. For example, icons[0] is the bell.
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let source = image::load_from_memory(include_bytes!("../../assets/office.png"))?;
        let icons = sheet(include_bytes!("../../assets/tiles.png"), 4, 32)?;
        let heart = icons.get(12).ok_or("missing heart sprite")?;
        let mut logo = image::load_from_memory(include_bytes!("../../assets/logo.png"))?
            .resize_exact(360, 145, FilterType::Triangle)
            .into_rgba8();
        key_black(&mut logo);
        Ok(Self {
            logo,
            office: source
                .resize_exact(640, 360, FilterType::Nearest)
                .into_rgba8(),
            hearts: imageops::resize(heart, 21, 21, FilterType::Triangle),
            icons,
            bots: sheet(include_bytes!("../../assets/bots.png"), 1, 46)?,
        })
    }
}

pub(super) struct Canvas(pub RgbaImage);

impl Canvas {
    /// Fill clipped bounds. For example, [0,0,640,1] draws the top scanline.
    pub fn rect(&mut self, [x, y, w, h]: [i32; 4], [red, green, blue]: Colour) {
        for row in y.max(0)..(y + h).min(360) {
            for col in x.max(0)..(x + w).min(640) {
                self.0.put_pixel(
                    col.unsigned_abs(),
                    row.unsigned_abs(),
                    Rgba([red, green, blue, 255]),
                );
            }
        }
    }

    /// Overlay a sprite, e.g. a bot at (580,40).
    pub fn sprite(&mut self, (x, y): (i32, i32), sprite: &RgbaImage) {
        imageops::overlay(&mut self.0, sprite, i64::from(x), i64::from(y));
    }

    /// Draw a caption, e.g. (10,20,2) places double-size type at (10,20).
    pub fn text(&mut self, (x, y, s): (i32, i32, i32), label: &str, colour: Colour) {
        for (left, ch) in (0..).zip(label.bytes()) {
            self.letter((x + left * 6 * s, y, s), ch, colour);
        }
    }

    /// Expand the lit pixels in a glyph to native framebuffer coordinates.
    fn letter(&mut self, (x, y, s): (i32, i32, i32), ch: u8, colour: Colour) {
        for (col, bits) in (0..).zip(glyph(ch)) {
            for row in (0..7).filter(|row| bits & (1 << row) != 0) {
                self.rect([x + col * s, y + row * s, s, s], colour);
            }
        }
    }

    /// Centre text around a point, e.g. (320,8,1) centres the top caption.
    pub fn centre(&mut self, (x, y, s): (i32, i32, i32), label: &str, colour: Colour) {
        let width = i32::try_from(label.len()).unwrap_or_default() * 3 * s;
        self.text((x - width, y, s), label, colour);
    }
}

/// Each column starts at the least significant bit.
const fn glyph(c: u8) -> [u8; 5] {
    match c {
        b'A' => [126, 9, 9, 9, 126],
        b'B' => [127, 73, 73, 73, 54],
        b'C' => [62, 65, 65, 65, 34],
        b'D' => [127, 65, 65, 65, 62],
        b'E' => [127, 73, 73, 73, 65],
        b'F' => [127, 9, 9, 9, 1],
        b'G' => [62, 65, 73, 73, 122],
        b'H' => [127, 8, 8, 8, 127],
        b'I' => [65, 65, 127, 65, 65],
        b'J' => [32, 64, 65, 63, 1],
        b'K' => [127, 8, 20, 34, 65],
        b'L' => [127, 64, 64, 64, 64],
        b'M' => [127, 2, 12, 2, 127],
        b'N' => [127, 4, 8, 16, 127],
        b'O' => [62, 65, 65, 65, 62],
        b'P' => [127, 9, 9, 9, 6],
        b'Q' => [62, 65, 81, 33, 94],
        b'R' => [127, 9, 25, 41, 70],
        b'S' => [70, 73, 73, 73, 49],
        b'T' => [1, 1, 127, 1, 1],
        b'U' => [63, 64, 64, 64, 63],
        b'V' => [31, 32, 64, 32, 31],
        b'W' => [127, 32, 24, 32, 127],
        b'X' => [99, 20, 8, 20, 99],
        b'Y' => [3, 4, 120, 4, 3],
        b'Z' => [97, 81, 73, 69, 67],
        b'0' => [62, 81, 73, 69, 62],
        b'1' => [0, 66, 127, 64, 0],
        b'2' => [98, 81, 73, 73, 70],
        b'3' => [34, 65, 73, 73, 54],
        b'4' => [24, 20, 18, 127, 16],
        b'5' => [39, 69, 69, 69, 57],
        b'6' => [62, 73, 73, 73, 50],
        b'7' => [1, 113, 9, 5, 3],
        b'8' => [54, 73, 73, 73, 54],
        b'9' => [38, 73, 73, 73, 62],
        b'!' => [0, 0, 95, 0, 0],
        b'/' => [96, 16, 8, 4, 3],
        b'>' => [0, 65, 34, 20, 8],
        b'-' => [8; 5],
        b'+' => [8, 8, 62, 8, 8],
        b'.' => [0, 96, 96, 0, 0],
        _ => [0; 5],
    }
}
