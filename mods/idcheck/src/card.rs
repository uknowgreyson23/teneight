//! The card picture: the template read from the mod's folder, values printed onto it.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::font::{Font, BOLD, REGULAR};
use crate::math::{ceil, floor};

/// An RGBA image, rows top to bottom.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Image {
        Image { width, height, rgba: alloc::vec![0; (width * height * 4) as usize] }
    }
}

/// Reads an uncompressed 24- or 32-bit BMP (what Paint saves, and Make-IdCard.ps1 writes).
pub fn read_bmp(data: &[u8]) -> Option<Image> {
    let u16_at = |o: usize| data.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |o: usize| data.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if data.get(0..2)? != b"BM" {
        return None;
    }
    let offset = u32_at(10)? as usize;
    let width = u32_at(18)? as i32;
    let raw_height = u32_at(22)? as i32;
    let bpp = u16_at(28)?;
    let compression = u32_at(30)?;
    // 0 = plain; 3 = bit fields, which 32-bit files use for plain BGRA.
    if width <= 0 || raw_height == 0 || !(bpp == 24 || bpp == 32) || !(compression == 0 || compression == 3) {
        return None;
    }
    let (w, h) = (width as usize, raw_height.unsigned_abs() as usize);
    if w > 4096 || h > 4096 {
        return None;
    }
    let step = (bpp / 8) as usize;
    let stride = (w * step + 3) & !3;
    let mut rgba = alloc::vec![0u8; w * h * 4];
    for y in 0..h {
        // Bottom-up unless the height is negative.
        let src_row = if raw_height > 0 { h - 1 - y } else { y };
        let row = data.get(offset + src_row * stride..offset + src_row * stride + w * step)?;
        for x in 0..w {
            let p = &row[x * step..x * step + step];
            let o = (y * w + x) * 4;
            rgba[o] = p[2];
            rgba[o + 1] = p[1];
            rgba[o + 2] = p[0];
            rgba[o + 3] = if step == 4 { p[3] } else { 255 };
        }
    }
    // A 32-bit file saved with no alpha at all reads as fully see-through: treat it as opaque.
    if step == 4 && rgba.chunks_exact(4).all(|p| p[3] == 0) {
        rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
    }
    Some(Image { width: w as u32, height: h as u32, rgba })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Bold,
    /// The regular face thickened a little: the weight the game's cards are printed in.
    Semibold,
    Regular,
    /// The regular face slanted (older layouts).
    Script,
    /// A handwritten signature, drawn in the slot's box (see `sign.rs`).
    Sign,
}

/// Where one value goes: top-left of its capitals, their height, the width it may take (for a
/// signature, the box it's written in).
#[derive(Clone, Debug)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub w: f32,
    pub style: Style,
    /// How much narrower than the font the lettering runs (1 = as drawn).
    pub squeeze: f32,
    /// Extra space between letters, in capital heights.
    pub spacing: f32,
    /// This value's own ink, instead of the card's.
    pub ink: Option<[u8; 3]>,
    /// `x` is where the text ends rather than starts.
    pub right: bool,
    /// `x` is the middle of the text.
    pub center: bool,
    /// Every letter takes the same room, like the machine-readable lines on the back of a card.
    pub mono: bool,
}

impl Slot {
    /// A slot for plain text drawn by code (the record panel).
    pub fn text(x: f32, y: f32, h: f32, style: Style) -> Slot {
        Slot { x, y, h, w: 0.0, style, squeeze: 1.0, spacing: 0.0, ink: None, right: false, center: false, mono: false }
    }
}

/// `name = "x,y,h,w,style,width,spacing,ink,align"` lines (the layout file); anything else is
/// ignored. Only the first four are needed: style is bold (the default), semibold, regular,
/// script or sign; width 1 = as drawn; spacing 0; ink empty = the card's; align left, right, center
/// or mono (left, every letter the same width).
pub fn read_layout(text: &str) -> Vec<(String, Slot)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        let value = value.trim().trim_matches('"');
        let parts: Vec<&str> = value.split(',').map(str::trim).collect();
        if parts.len() < 4 {
            continue;
        }
        let num = |i: usize| parts[i].parse::<f32>().ok();
        let (Some(x), Some(y), Some(h), Some(w)) = (num(0), num(1), num(2), num(3)) else { continue };
        let style = match parts.get(4).map(|s| s.to_ascii_lowercase()).as_deref() {
            Some("regular") => Style::Regular,
            Some("semibold") => Style::Semibold,
            Some("script") => Style::Script,
            Some("sign") => Style::Sign,
            _ => Style::Bold,
        };
        let squeeze = parts.get(5).and_then(|v| v.parse::<f32>().ok()).filter(|v| *v > 0.2 && *v <= 2.0).unwrap_or(1.0);
        let spacing = parts.get(6).and_then(|v| v.parse::<f32>().ok()).filter(|v| *v >= -0.5 && *v <= 2.0).unwrap_or(0.0);
        let ink = parts.get(7).and_then(|v| parse_rgb(v));
        let align = parts.get(8).map(|v| v.to_ascii_lowercase()).unwrap_or_default();
        let (right, center, mono) = (align == "right", align == "center", align == "mono");
        out.push((key.trim().to_string(), Slot { x, y, h, w, style, squeeze, spacing, ink, right, center, mono }));
    }
    out
}

/// How wide `text` comes out in slot `s` before any squeezing to fit.
pub fn measure(s: &Slot, text: &str) -> f32 {
    let font = face(s.style);
    let scale = s.h / font.cap_height as f32;
    let n = text.chars().count() as f32;
    let letters: f32 = if s.mono {
        n * cell(font) as f32
    } else {
        text.chars().map(|c| advance(font, c) as f32).sum()
    };
    letters * scale * s.squeeze + s.spacing * s.h * (n - 1.0).max(0.0)
}

/// The room every letter takes in a mono slot: the widest capital's.
fn cell(font: &Font) -> u32 {
    advance(font, 'M').max(advance(font, 'W'))
}

fn face(style: Style) -> &'static Font {
    if style == Style::Bold { &BOLD } else { &REGULAR }
}

/// Prints `text` on `img` in slot `s`, in `rgb` (or the slot's own ink). Squeezes it sideways if
/// it doesn't fit.
pub fn print(img: &mut Image, s: &Slot, text: &str, rgb: [u8; 3]) {
    let ink = s.ink.unwrap_or(rgb);
    if s.style == Style::Sign {
        crate::sign::draw(img, s, text, ink);
        return;
    }
    let font = face(s.style);
    let scale = s.h / font.cap_height as f32;
    let natural = measure(s, text);
    let fit = if s.w > 0.0 && natural > s.w { s.w / natural } else { 1.0 };
    let squeeze = s.squeeze * fit;
    let gap = s.spacing * s.h * fit;
    let top = s.y - font.cap_top as f32 * scale;
    let slant = if s.style == Style::Script { 0.24 } else { 0.0 };
    // Semibold: each glyph also covers itself shifted this far right (glyph pixels).
    let bolden = if s.style == Style::Semibold { 0.09 * font.cap_height as f32 } else { 0.0 };
    let baseline = s.y + s.h;
    let mut pen = if s.right {
        s.x - natural * fit
    } else if s.center {
        s.x - natural * fit * 0.5
    } else {
        s.x
    };
    for c in text.chars() {
        let adv = if s.mono { cell(font) } else { advance(font, c) };
        if let Some((gw, data)) = glyph(font, c) {
            // In a mono slot each letter sits in the middle of its room.
            let inset = if s.mono { (adv as f32 - advance(font, c) as f32) * 0.5 * scale * squeeze } else { 0.0 };
            let g = Glyph { cell_h: font.height, cell_w: gw, data };
            draw_glyph(img, &g, pen + inset, top, scale * squeeze, scale, slant, bolden, baseline, ink);
        }
        pen += adv as f32 * scale * squeeze + gap;
    }
}

fn index(c: char) -> Option<usize> {
    let c = c as u32;
    (32..=126).contains(&c).then(|| (c - 32) as usize)
}

fn advance(font: &Font, c: char) -> u32 {
    index(c).map_or(font.glyphs[0].0 as u32, |i| font.glyphs[i].0 as u32)
}

fn glyph(font: &Font, c: char) -> Option<(u32, &'static [u8])> {
    let i = index(c)?;
    let (w, at) = font.glyphs[i];
    let len = w as usize * font.height as usize;
    Some((w as u32, &font.data[at as usize..at as usize + len]))
}

struct Glyph<'a> {
    cell_h: u32,
    cell_w: u32,
    data: &'a [u8],
}

impl Glyph<'_> {
    fn at(&self, gx: i32, gy: i32) -> f32 {
        if gx < 0 || gy < 0 || gx >= self.cell_w as i32 || gy >= self.cell_h as i32 {
            0.0
        } else {
            self.data[(gy as u32 * self.cell_w + gx as u32) as usize] as f32
        }
    }

    /// Bilinear coverage (0..255) at a point in glyph space.
    fn sample(&self, gx: f32, gy: f32) -> f32 {
        let (ix, iy) = (floor(gx), floor(gy));
        let (fx, fy) = (gx - ix, gy - iy);
        let (ix, iy) = (ix as i32, iy as i32);
        self.at(ix, iy) * (1.0 - fx) * (1.0 - fy)
            + self.at(ix + 1, iy) * fx * (1.0 - fy)
            + self.at(ix, iy + 1) * (1.0 - fx) * fy
            + self.at(ix + 1, iy + 1) * fx * fy
    }
}

/// Draws one glyph cell scaled by (sx, sy) with its top-left at (x, y); rows above `baseline`
/// lean right by `slant` per pixel of height; `bolden` thickens it by that many glyph pixels.
#[allow(clippy::too_many_arguments)]
fn draw_glyph(img: &mut Image, g: &Glyph<'_>, x: f32, y: f32, sx: f32, sy: f32, slant: f32, bolden: f32, baseline: f32, rgb: [u8; 3]) {
    let lean = slant * g.cell_h as f32 * sy;
    let out_w = ceil((g.cell_w as f32 + bolden) * sx + lean) as i32 + 1;
    let out_h = ceil(g.cell_h as f32 * sy) as i32 + 1;
    let (x0, y0) = (floor(x - lean) as i32, floor(y) as i32);
    for oy in 0..out_h {
        let py = y0 + oy;
        if py < 0 || py >= img.height as i32 {
            continue;
        }
        // Sample at the destination pixel's centre, in glyph space.
        let gy = (py as f32 + 0.5 - y) / sy - 0.5;
        for ox in 0..out_w {
            let px = x0 + ox;
            if px < 0 || px >= img.width as i32 {
                continue;
            }
            let gx = (px as f32 + 0.5 - x - slant * (baseline - (py as f32 + 0.5))) / sx - 0.5;
            let mut cov = g.sample(gx, gy);
            if bolden > 0.0 {
                cov = cov.max(g.sample(gx - bolden * 0.5, gy)).max(g.sample(gx - bolden, gy));
            }
            if cov < 1.0 {
                continue;
            }
            ink(img, px, py, (cov / 255.0).min(1.0), rgb);
        }
    }
}

/// Puts ink of `rgb` on one pixel with coverage `a` (0..1). Dark ink multiplies with the card, as
/// printing does, so the card's pattern still shows a little through it; light ink is laid on.
pub fn ink(img: &mut Image, px: i32, py: i32, a: f32, rgb: [u8; 3]) {
    if px < 0 || py < 0 || px >= img.width as i32 || py >= img.height as i32 {
        return;
    }
    let o = ((py as u32 * img.width + px as u32) * 4) as usize;
    let dark = (rgb[0] as u32 * 3 + rgb[1] as u32 * 6 + rgb[2] as u32) < 1280;
    for k in 0..3 {
        let under = img.rgba[o + k] as f32;
        let target = if dark {
            // Mostly multiplied, a little laid on top so it stays as dark as the ink.
            let mul = under * rgb[k] as f32 / 255.0;
            mul * 0.7 + rgb[k] as f32 * 0.3
        } else {
            rgb[k] as f32
        };
        img.rgba[o + k] = (under + (target - under) * a * 0.96) as u8;
    }
}

/// `#rrggbb` or `rrggbb`.
pub fn parse_rgb(s: &str) -> Option<[u8; 3]> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}
