//! Handwritten signatures.
//!
//! Nobody signs in a font, so a signature is written with a pen: the name becomes a line of
//! cursive strokes (a big first letter per word, loops for the tall and hanging letters, humps for
//! the rest, trailing off into a scribble the way most people's do), slanted, on a wandering
//! baseline, often with a stroke underneath. The pen is thicker on the down strokes and thin where
//! it touches down and lifts off. The same name always signs the same way.

use alloc::vec::Vec;

use crate::card::{ink, Image, Slot};
use crate::math::{ceil, clamp01, cos, floor, sin, sqrt, PI};

/// One pen stroke, in pen units: x to the right, y up, x-height 1.
type Stroke = Vec<(f32, f32)>;

/// Samples per loop or hump.
const N: usize = 18;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next() % 10_000) as f32 / 10_000.0 * (hi - lo)
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.next() % 100 < percent
    }
}

/// Signs `name` in the box of slot `s` (x, y, w, h) in pen colour `rgb`.
pub fn draw(img: &mut Image, s: &Slot, name: &str, rgb: [u8; 3]) {
    let mut seed = 0xCBF2_9CE4_8422_2325u64;
    for b in name.bytes() {
        seed = (seed ^ u64::from(b.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01B3);
    }
    let mut r = Rng(seed | 1);
    for _ in 0..3 {
        r.next();
    }
    let strokes = write(name, &mut r);
    render(img, s, &strokes, rgb);
}

fn write(name: &str, r: &mut Rng) -> Vec<Stroke> {
    let slant = r.f(0.2, 0.48);
    let slope = r.f(-0.04, 0.07);
    let phase = r.f(0.0, 2.0 * PI);
    let legible = 3 + (r.next() % 4) as usize;
    let mut strokes: Vec<Stroke> = Vec::new();
    let mut dots: Vec<(f32, f32)> = Vec::new();
    let mut x = 0.0f32;
    let words: Vec<&str> = name.split_whitespace().collect();
    for (wi, word) in words.iter().enumerate() {
        let mut st: Stroke = Vec::new();
        st.push((x - 0.2, -0.1));
        let letters: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
        for (i, &c) in letters.iter().enumerate() {
            let adv = if i == 0 {
                capital(&mut st, x, c.to_ascii_uppercase(), r)
            } else if i > legible && letters.len() > legible + 1 {
                // Trailing off: smaller and flatter humps.
                let fade = 1.0 - (i - legible) as f32 / (letters.len() - legible + 1) as f32;
                let adv = r.f(0.35, 0.5);
                hump(&mut st, x, adv, (0.35 + 0.5 * fade) * r.f(0.8, 1.2), r.f(0.0, 0.12));
                adv
            } else {
                lower(&mut st, &mut dots, x, c.to_ascii_lowercase(), r)
            };
            x += adv;
        }
        // Lift off a little past the last letter.
        let (lx, ly) = *st.last().unwrap_or(&(x, 0.0));
        st.push((lx + 0.25, ly + 0.15));
        strokes.push(st);
        if wi + 1 < words.len() {
            x += r.f(0.45, 0.8);
        }
    }
    let end = x;
    let start = -0.2;
    match r.next() % 10 {
        // A line underneath, sagging a little.
        0..=3 => {
            let (y0, y1, sag) = (r.f(-0.7, -0.45), r.f(-0.5, -0.2), r.f(0.05, 0.25));
            let mut st = Stroke::new();
            for i in 0..=N * 2 {
                let t = i as f32 / (N * 2) as f32;
                st.push((start - 0.2 + (end + 0.6 - start) * t, y0 + (y1 - y0) * t - sag * sin(PI * t)));
            }
            strokes.push(st);
        }
        // The last stroke swings back under the name.
        4..=6 => {
            if let Some(last) = strokes.last_mut() {
                let p0 = *last.last().unwrap_or(&(end, 0.0));
                let p1 = (p0.0 + r.f(0.8, 1.4), p0.1 - r.f(0.6, 1.0));
                let p2 = (start + (end - start) * 0.4, r.f(-1.5, -1.0));
                let p3 = (start - r.f(0.0, 0.4), r.f(-0.8, -0.5));
                for i in 1..=N * 2 {
                    last.push(bezier(p0, p1, p2, p3, i as f32 / (N * 2) as f32));
                }
            }
        }
        _ => {}
    }
    // Not everyone dots their i's.
    if r.chance(55) {
        for d in dots {
            strokes.push(alloc::vec![d, (d.0 + 0.06, d.1 + 0.02)]);
        }
    }
    // Slant, baseline slope and a slow wander.
    for st in &mut strokes {
        for p in st.iter_mut() {
            let y = p.1 + slope * p.0 + 0.08 * sin(p.0 * 1.1 + phase);
            *p = (p.0 + slant * y, y);
        }
    }
    strokes
}

/// The first letter of a word, big; returns how far the pen moved on.
fn capital(st: &mut Stroke, x: f32, c: char, r: &mut Rng) -> f32 {
    let h = r.f(2.1, 2.7);
    let kind = if r.chance(20) { 'a' } else {
        match c {
            'M' | 'N' | 'W' | 'V' | 'A' | 'H' | 'K' | 'Y' | 'X' => 'p',
            'O' | 'C' | 'G' | 'Q' | 'S' | 'E' | 'U' => 'o',
            'B' | 'D' | 'P' | 'R' | 'F' | 'T' | 'I' | 'J' | 'L' => 's',
            _ => 'a',
        }
    };
    match kind {
        // Peaks: up, down, up, down.
        'p' => {
            let w = r.f(0.9, 1.3);
            let pts = [(0.0, 0.0), (0.22, h), (0.45, 0.05), (0.7, h * r.f(0.75, 0.95)), (0.95, 0.1)];
            for k in 1..pts.len() {
                let (a, b) = (pts[k - 1], pts[k]);
                for i in 1..=N / 2 {
                    let t = i as f32 / (N / 2) as f32;
                    // Eased, so the turns round off.
                    let e = t * t * (3.0 - 2.0 * t);
                    st.push((x + (a.0 + (b.0 - a.0) * t) * w, a.1 + (b.1 - a.1) * e));
                }
            }
            w * 0.95 + 0.1
        }
        // An oval, round once and a bit, then out along the baseline.
        'o' => {
            let (rx, ry) = (r.f(0.45, 0.65), h * 0.5);
            let (cx, cy) = (x + rx, ry);
            let turns = r.f(1.05, 1.3);
            for i in 0..=N * 2 {
                let a = PI * 0.3 + 2.0 * PI * turns * i as f32 / (N * 2) as f32;
                st.push((cx + rx * cos(a), cy + ry * sin(a)));
            }
            st.push((cx + rx * 0.9, 0.05));
            rx * 2.0 + 0.15
        }
        // A stem and a bowl, kicking out at the foot.
        's' => {
            for i in 1..=N / 2 {
                let t = i as f32 / (N / 2) as f32;
                st.push((x + 0.12 * t, h * t));
            }
            let (bx, by, br) = (x + 0.12, h * 0.72, h * 0.27);
            for i in 0..=N {
                let a = PI * 0.5 - PI * 1.1 * i as f32 / N as f32;
                st.push((bx + br * 1.2 * cos(a).max(-0.1) + br * 0.1, by + br * sin(a)));
            }
            st.push((x + 0.6, h * 0.25));
            st.push((x + 0.9, 0.0));
            0.95
        }
        // A tall loop.
        _ => {
            let adv = r.f(0.7, 1.0);
            loop_up(st, x, adv, h, r.f(0.3, 0.5));
            adv
        }
    }
}

/// A small letter; returns how far the pen moved on.
fn lower(st: &mut Stroke, dots: &mut Vec<(f32, f32)>, x: f32, c: char, r: &mut Rng) -> f32 {
    let k = r.f(0.85, 1.15);
    match c {
        'b' | 'd' | 'f' | 'h' | 'k' | 'l' | 't' => {
            let adv = r.f(0.5, 0.65);
            let h = if c == 't' { r.f(1.5, 1.8) } else { r.f(1.8, 2.2) };
            loop_up(st, x, adv, h, if c == 't' { 0.0 } else { r.f(0.22, 0.32) });
            adv
        }
        'g' | 'j' | 'p' | 'q' | 'y' | 'z' => {
            hump(st, x, 0.32, k, 0.14);
            let adv = r.f(0.28, 0.38);
            loop_down(st, x + 0.32, adv, r.f(0.9, 1.25), r.f(0.18, 0.28));
            if c == 'j' {
                dots.push((x + 0.35, 1.6));
            }
            0.32 + adv
        }
        'm' | 'w' => {
            for i in 0..3 {
                hump(st, x + i as f32 * 0.36, 0.36, k * if c == 'w' { 0.85 } else { 1.0 }, 0.0);
            }
            1.08
        }
        'n' | 'u' | 'v' => {
            for i in 0..2 {
                hump(st, x + i as f32 * 0.36, 0.36, k * if c == 'n' { 1.0 } else { 0.85 }, 0.0);
            }
            0.72
        }
        'i' => {
            hump(st, x, 0.3, k * 0.95, 0.0);
            dots.push((x + 0.3, 1.65));
            0.3
        }
        _ => {
            let adv = r.f(0.45, 0.6);
            hump(st, x, adv, k, r.f(0.1, 0.22));
            adv
        }
    }
}

/// Up and over: a hump of height `h`, `adv` wide, that loops back on itself by `r`.
fn hump(st: &mut Stroke, x: f32, adv: f32, h: f32, r: f32) {
    loop_up(st, x, adv, h, r);
}

fn loop_up(st: &mut Stroke, x: f32, adv: f32, h: f32, r: f32) {
    for i in 1..=N {
        let t = i as f32 / N as f32;
        st.push((x + adv * t - r * sin(2.0 * PI * t), h * (1.0 - cos(2.0 * PI * t)) * 0.5));
    }
}

/// Down below the line and back up: the tail of a g or a y.
fn loop_down(st: &mut Stroke, x: f32, adv: f32, d: f32, r: f32) {
    for i in 1..=N {
        let t = i as f32 / N as f32;
        st.push((x + adv * t + r * sin(2.0 * PI * t), -d * (1.0 - cos(2.0 * PI * t)) * 0.5));
    }
}

fn bezier(a: (f32, f32), b: (f32, f32), c: (f32, f32), d: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let (k0, k1, k2, k3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a.0 * k0 + b.0 * k1 + c.0 * k2 + d.0 * k3, a.1 * k0 + b.1 * k1 + c.1 * k2 + d.1 * k3)
}

/// Fits the strokes into the slot's box and inks them.
fn render(img: &mut Image, s: &Slot, strokes: &[Stroke], rgb: [u8; 3]) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in strokes.iter().flatten() {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let scale = (s.w / (x1 - x0)).min(s.h / (y1 - y0)) * 0.96;
    let left = s.x + (s.w - (x1 - x0) * scale) * 0.08;
    let mid = s.y + s.h * 0.5;
    let cy = (y0 + y1) * 0.5;
    let to_px = |p: &(f32, f32)| (left + (p.0 - x0) * scale, mid - (p.1 - cy) * scale);

    let pen = (s.h * 0.055).clamp(1.1, 3.4);
    // Coverage over the box (and a margin), kept at its highest so crossings don't get darker.
    let (bx, by) = (floor(s.x) as i32 - 6, floor(s.y) as i32 - 6);
    let (bw, bh) = (ceil(s.w) as i32 + 12, ceil(s.h) as i32 + 12);
    let mut cov = alloc::vec![0f32; (bw * bh) as usize];
    for st in strokes {
        let pts: Vec<(f32, f32)> = st.iter().map(to_px).collect();
        let n = pts.len();
        for k in 1..n {
            let (a, b) = (pts[k - 1], pts[k]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = sqrt(dx * dx + dy * dy);
            if len < 0.01 && n > 2 {
                continue;
            }
            // Heavier going down the page, light going up; thin where the pen lands and lifts.
            let down = if len > 0.0 { clamp01(dy / len * 1.2 + 0.3) } else { 0.5 };
            let ends = clamp01((k.min(n - k) as f32) / 5.0);
            let rad = pen * 0.5 * (0.6 + 0.4 * down) * (0.45 + 0.55 * ends);
            let steps = (ceil(len / 0.35) as i32).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                stamp(&mut cov, bx, by, bw, bh, a.0 + dx * t, a.1 + dy * t, rad);
            }
        }
    }
    for yy in 0..bh {
        for xx in 0..bw {
            let c = cov[(yy * bw + xx) as usize];
            if c > 0.01 {
                ink(img, bx + xx, by + yy, c, rgb);
            }
        }
    }
}

fn stamp(cov: &mut [f32], bx: i32, by: i32, bw: i32, bh: i32, cx: f32, cy: f32, rad: f32) {
    let (xa, xb) = (floor(cx - rad - 1.0) as i32, ceil(cx + rad + 1.0) as i32);
    let (ya, yb) = (floor(cy - rad - 1.0) as i32, ceil(cy + rad + 1.0) as i32);
    for py in ya..=yb {
        let ly = py - by;
        if ly < 0 || ly >= bh {
            continue;
        }
        for px in xa..=xb {
            let lx = px - bx;
            if lx < 0 || lx >= bw {
                continue;
            }
            let (dx, dy) = (px as f32 + 0.5 - cx, py as f32 + 0.5 - cy);
            let c = clamp01(rad + 0.5 - sqrt(dx * dx + dy * dy));
            let o = (ly * bw + lx) as usize;
            if c > cov[o] {
                cov[o] = c;
            }
        }
    }
}
