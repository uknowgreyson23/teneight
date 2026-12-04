//! How a card is held up to the screen: turned a touch off straight, with a soft shadow under it,
//! the way a card looks when someone hands it over.

use crate::card::Image;
use crate::math::{ceil, cos, floor, sin, PI};

/// Room around the card for the shadow and the turn.
pub const MARGIN: u32 = 28;

/// The card turned by `tilt` degrees (clockwise is positive) on a see-through canvas, with a
/// shadow if `shadow`. The card's centre stays at the canvas centre.
pub fn hold(card: &Image, tilt: f32, shadow: bool) -> Image {
    let a = tilt * PI / 180.0;
    let (c, s) = (cos(a), sin(a));
    let (cw, ch) = (card.width as f32, card.height as f32);
    // The turned card's bounding box, plus the margin.
    let bw = ceil(cw * c.abs() + ch * s.abs()) as u32 + MARGIN * 2;
    let bh = ceil(cw * s.abs() + ch * c.abs()) as u32 + MARGIN * 2;
    let mut out = Image::new(bw, bh);
    let (ox, oy) = (bw as f32 * 0.5, bh as f32 * 0.5);
    let (hx, hy) = (cw * 0.5, ch * 0.5);

    // The card, premultiplied, sampled backwards from each canvas pixel.
    let mut layer = alloc::vec![0f32; (bw * bh * 4) as usize];
    for y in 0..bh {
        for x in 0..bw {
            let (dx, dy) = (x as f32 + 0.5 - ox, y as f32 + 0.5 - oy);
            let u = dx * c + dy * s + hx - 0.5;
            let v = -dx * s + dy * c + hy - 0.5;
            if u < -1.0 || v < -1.0 || u > cw || v > ch {
                continue;
            }
            let p = sample(card, u, v);
            let o = ((y * bw + x) * 4) as usize;
            layer[o..o + 4].copy_from_slice(&p);
        }
    }

    if shadow {
        // The card's outline, moved down and right, blurred, faint.
        let (sx, sy) = (5i32, 9i32);
        let mut sh = alloc::vec![0f32; (bw * bh) as usize];
        for y in 0..bh as i32 {
            for x in 0..bw as i32 {
                let (fx, fy) = (x - sx, y - sy);
                if fx >= 0 && fy >= 0 && fx < bw as i32 && fy < bh as i32 {
                    sh[(y as u32 * bw + x as u32) as usize] = layer[((fy as u32 * bw + fx as u32) * 4 + 3) as usize];
                }
            }
        }
        for _ in 0..3 {
            blur(&mut sh, bw, bh, 5);
        }
        for i in 0..(bw * bh) as usize {
            let a = sh[i] * 0.5;
            out.rgba[i * 4 + 3] = (a * 255.0) as u8;
        }
    }

    // The card over the shadow (black, so only its alpha matters).
    for i in 0..(bw * bh) as usize {
        let (r, g, b, a) = (layer[i * 4], layer[i * 4 + 1], layer[i * 4 + 2], layer[i * 4 + 3]);
        let under = out.rgba[i * 4 + 3] as f32 / 255.0;
        let alpha = a + under * (1.0 - a);
        if alpha <= 0.0 {
            continue;
        }
        // Straight colour from premultiplied card over black shadow.
        out.rgba[i * 4] = (r / alpha * 255.0).min(255.0) as u8;
        out.rgba[i * 4 + 1] = (g / alpha * 255.0).min(255.0) as u8;
        out.rgba[i * 4 + 2] = (b / alpha * 255.0).min(255.0) as u8;
        out.rgba[i * 4 + 3] = (alpha * 255.0) as u8;
    }
    out
}

/// Bilinear, premultiplied RGBA (0..1) at (u, v); outside the card is clear.
fn sample(img: &Image, u: f32, v: f32) -> [f32; 4] {
    let (x0, y0) = (floor(u), floor(v));
    let (fx, fy) = (u - x0, v - y0);
    let (x0, y0) = (x0 as i32, y0 as i32);
    let mut acc = [0f32; 4];
    for (dx, dy, w) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let (x, y) = (x0 + dx, y0 + dy);
        if x < 0 || y < 0 || x >= img.width as i32 || y >= img.height as i32 || w == 0.0 {
            continue;
        }
        let o = ((y as u32 * img.width + x as u32) * 4) as usize;
        let a = img.rgba[o + 3] as f32 / 255.0;
        acc[0] += img.rgba[o] as f32 / 255.0 * a * w;
        acc[1] += img.rgba[o + 1] as f32 / 255.0 * a * w;
        acc[2] += img.rgba[o + 2] as f32 / 255.0 * a * w;
        acc[3] += a * w;
    }
    acc
}

/// A box blur of radius `r`, across then down.
fn blur(v: &mut [f32], w: u32, h: u32, r: i32) {
    let (w, h) = (w as i32, h as i32);
    let mut tmp = alloc::vec![0f32; v.len()];
    let k = 1.0 / (2 * r + 1) as f32;
    for y in 0..h {
        let mut sum = 0.0;
        for x in -r..=r {
            sum += v[(y * w + x.clamp(0, w - 1)) as usize];
        }
        for x in 0..w {
            tmp[(y * w + x) as usize] = sum * k;
            sum += v[(y * w + (x + r + 1).min(w - 1)) as usize] - v[(y * w + (x - r).max(0)) as usize];
        }
    }
    for x in 0..w {
        let mut sum = 0.0;
        for y in -r..=r {
            sum += tmp[(y.clamp(0, h - 1) * w + x) as usize];
        }
        for y in 0..h {
            v[(y * w + x) as usize] = sum * k;
            sum += tmp[((y + r + 1).min(h - 1) * w + x) as usize] - tmp[((y - r).max(0) * w + x) as usize];
        }
    }
}
