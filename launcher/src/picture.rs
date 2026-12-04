//! Pixels for the window: shrinking the card preview, and moving pictures in and out of the
//! window's drawing buffer (32-bit BGRA, rows top to bottom).

use crate::card::Image;

/// `img` scaled to `width` (keeping its shape), each pixel the average of what it covers.
pub fn resize(img: &Image, width: u32) -> Image {
    let width = width.max(1);
    let s = img.width as f32 / width as f32;
    let height = ((img.height as f32 / s).round() as u32).max(1);
    let mut out = Image::new(width, height);
    for oy in 0..height {
        let (y0, y1) = (oy as f32 * s, ((oy + 1) as f32 * s).min(img.height as f32));
        for ox in 0..width {
            let (x0, x1) = (ox as f32 * s, ((ox + 1) as f32 * s).min(img.width as f32));
            let (mut acc, mut total) = ([0f32; 4], 0.0);
            let mut y = y0.floor();
            while y < y1 {
                let wy = (y + 1.0).min(y1) - y.max(y0);
                let mut x = x0.floor();
                while x < x1 {
                    let w = ((x + 1.0).min(x1) - x.max(x0)) * wy;
                    let o = ((y as u32 * img.width + x as u32) * 4) as usize;
                    let a = img.rgba[o + 3] as f32 / 255.0;
                    for c in 0..3 {
                        acc[c] += img.rgba[o + c] as f32 * a * w;
                    }
                    acc[3] += a * w;
                    total += w;
                    x += 1.0;
                }
                y += 1.0;
            }
            let o = ((oy * width + ox) * 4) as usize;
            if acc[3] > 0.0 {
                for c in 0..3 {
                    out.rgba[o + c] = (acc[c] / acc[3]).round().min(255.0) as u8;
                }
            }
            out.rgba[o + 3] = (acc[3] / total.max(1e-6) * 255.0).round().min(255.0) as u8;
        }
    }
    out
}

/// The part of buffer `px` (`w` wide) at (x, y), `rw` x `rh`, as an opaque RGBA image.
pub fn grab(px: &[u8], w: i32, h: i32, x: i32, y: i32, rw: i32, rh: i32) -> Image {
    let mut img = Image::new(rw.max(0) as u32, rh.max(0) as u32);
    for iy in 0..rh {
        for ix in 0..rw {
            let (sx, sy) = (x + ix, y + iy);
            if sx < 0 || sy < 0 || sx >= w || sy >= h {
                continue;
            }
            let s = ((sy * w + sx) * 4) as usize;
            let d = ((iy * rw + ix) * 4) as usize;
            img.rgba[d..d + 4].copy_from_slice(&[px[s + 2], px[s + 1], px[s], 255]);
        }
    }
    img
}

/// Lays `img` over buffer `px` with its corner at (x, y), by its alpha.
pub fn over(px: &mut [u8], w: i32, h: i32, img: &Image, x: i32, y: i32) {
    for iy in 0..img.height as i32 {
        for ix in 0..img.width as i32 {
            let (dx, dy) = (x + ix, y + iy);
            if dx < 0 || dy < 0 || dx >= w || dy >= h {
                continue;
            }
            let s = ((iy * img.width as i32 + ix) * 4) as usize;
            let a = img.rgba[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let d = ((dy * w + dx) * 4) as usize;
            for (c, k) in [(2usize, 0usize), (1, 1), (0, 2)] {
                let v = (img.rgba[s + k] as u32 * a + px[d + c] as u32 * (255 - a)) / 255;
                px[d + c] = v as u8;
            }
        }
    }
}
