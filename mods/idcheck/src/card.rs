//! The card picture: the template read from the mod's folder, values printed onto it.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::font::{Font, BOLD, REGULAR};

/// An RGBA image, rows top to bottom.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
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

/// Where one value goes: top-left of its capitals, their height, the width it may take.
#[derive(Clone, Debug)]
pub struct Slot {
    pub x: f32,
    pub y: f32,
    pub h: f32,
    pub w: f32,
    pub bold: bool,
    /// Slanted, for signatures.
    pub script: bool,
    /// How much narrower than the font the lettering runs (1 = as drawn).
    pub squeeze: f32,
}

/// `name = "x,y,h,w,style,width"` lines (the layout file); anything else is ignored. Style is
/// bold (the default), regular or script; width is optional (1 = as drawn).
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
        let style = parts.get(4).copied().unwrap_or("bold");
        let bold = !(style.eq_ignore_ascii_case("regular") || style.eq_ignore_ascii_case("script"));
        let script = style.eq_ignore_ascii_case("script");
        let squeeze = parts.get(5).and_then(|v| v.parse::<f32>().ok()).filter(|v| *v > 0.2 && *v <= 2.0).unwrap_or(1.0);
        out.push((key.trim().to_string(), Slot { x, y, h, w, bold, script, squeeze }));
    }
    out
}

/// Prints `text` on `img` in slot `s`, in `rgb`. Squeezes it sideways if it doesn't fit.
pub fn print(img: &mut Image, s: &Slot, text: &str, rgb: [u8; 3]) {
    let font: &Font = if s.bold { &BOLD } else { &REGULAR };
    let scale = s.h / font.cap_height as f32;
    let natural: f32 = text.chars().map(|c| advance(font, c) as f32 * scale * s.squeeze).sum();
    let squeeze = s.squeeze * if s.w > 0.0 && natural > s.w { s.w / natural } else { 1.0 };
    let top = s.y - font.cap_top as f32 * scale;
    let slant = if s.script { 0.24 } else { 0.0 };
    let baseline = s.y + s.h;
    let mut pen = s.x;
    for c in text.chars() {
        let adv = advance(font, c);
        if let Some((gw, data)) = glyph(font, c) {
            draw_glyph(img, font.height, gw, data, pen, top, scale * squeeze, scale, slant, baseline, rgb);
        }
        pen += adv as f32 * scale * squeeze;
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

/// Draws one glyph cell scaled by (sx, sy) with its top-left at (x, y), bilinear coverage; rows
/// above `baseline` lean right by `slant` per pixel of height.
#[allow(clippy::too_many_arguments)]
fn draw_glyph(img: &mut Image, cell_h: u32, cell_w: u32, data: &[u8], x: f32, y: f32, sx: f32, sy: f32, slant: f32, baseline: f32, rgb: [u8; 3]) {
    let lean = slant * cell_h as f32 * sy;
    let out_w = ceil(cell_w as f32 * sx + lean) as i32 + 1;
    let out_h = ceil(cell_h as f32 * sy) as i32 + 1;
    let (x0, y0) = (floor(x - lean) as i32, floor(y) as i32);
    let at = |gx: i32, gy: i32| -> f32 {
        if gx < 0 || gy < 0 || gx >= cell_w as i32 || gy >= cell_h as i32 {
            0.0
        } else {
            data[(gy as u32 * cell_w + gx as u32) as usize] as f32
        }
    };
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
            let (ix, iy) = (floor(gx), floor(gy));
            let (fx, fy) = (gx - ix, gy - iy);
            let (ix, iy) = (ix as i32, iy as i32);
            let cov = at(ix, iy) * (1.0 - fx) * (1.0 - fy)
                + at(ix + 1, iy) * fx * (1.0 - fy)
                + at(ix, iy + 1) * (1.0 - fx) * fy
                + at(ix + 1, iy + 1) * fx * fy;
            if cov < 1.0 {
                continue;
            }
            let a = (cov / 255.0).min(1.0);
            let o = ((py as u32 * img.width + px as u32) * 4) as usize;
            for k in 0..3 {
                let under = img.rgba[o + k] as f32;
                img.rgba[o + k] = (under + (rgb[k] as f32 - under) * a) as u8;
            }
        }
    }
}

// No libm in the game: the two roundings this needs.
fn floor(v: f32) -> f32 {
    let t = v as i32 as f32;
    if t > v { t - 1.0 } else { t }
}

fn ceil(v: f32) -> f32 {
    let t = v as i32 as f32;
    if t < v { t + 1.0 } else { t }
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
