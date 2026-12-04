//! Handwritten signatures.
//!
//! Nobody signs in a font, so a signature is written with a pen. Each letter of the name is a
//! cursive pen path (below: a big capital to start each word, joined-up small letters after it),
//! the letters are run together into one stroke per word and smoothed into curves, and then the
//! hand comes in: the slant, how wide and how big the capitals are, a wobble, a baseline that
//! drifts, the end of a long name trailing off, maybe a line underneath. The pen is heavier on
//! the down strokes and thin where it lands and lifts. The same name always signs the same way.

use alloc::vec::Vec;

use crate::card::{ink, Image, Slot};
use crate::math::{ceil, clamp01, floor, sin, sqrt, PI};

/// One pen stroke, in pen units: x to the right, y up, baseline 0, x-height 1.
type Stroke = Vec<(f32, f32)>;

/// A letter: the path joined to the letters either side, strokes made with the pen lifted (dots,
/// crossings), and how far the pen moves on.
struct Glyph {
    path: &'static [(f32, f32)],
    lifted: &'static [&'static [(f32, f32)]],
    adv: f32,
}

const fn g(path: &'static [(f32, f32)], adv: f32) -> Glyph {
    Glyph { path, lifted: &[], adv }
}

const fn gl(path: &'static [(f32, f32)], lifted: &'static [&'static [(f32, f32)]], adv: f32) -> Glyph {
    Glyph { path, lifted, adv }
}

// Small letters. Ascenders reach about 2.1, descenders -1.05. Most end on the baseline going up,
// ready for the next; b, o, v and w end up at the x-height, as they do in school cursive.
const A_BOWL: [(f32, f32); 6] = [(0.55, 0.95), (0.3, 1.0), (0.06, 0.7), (0.06, 0.28), (0.25, 0.02), (0.5, 0.22)];
#[rustfmt::skip]
const LOWER: [Glyph; 26] = [
    g(&[A_BOWL[0], A_BOWL[1], A_BOWL[2], A_BOWL[3], A_BOWL[4], A_BOWL[5], (0.62, 0.92), (0.6, 0.35), (0.7, 0.03), (0.9, 0.22)], 0.9),
    g(&[(0.1, 0.4), (0.4, 1.5), (0.45, 2.1), (0.28, 2.15), (0.15, 1.6), (0.12, 0.5), (0.2, 0.05), (0.45, 0.1), (0.6, 0.55), (0.45, 0.9), (0.35, 0.72), (0.6, 0.78), (0.82, 0.82)], 0.82),
    g(&[(0.38, 0.78), (0.62, 0.95), (0.5, 1.0), (0.2, 0.85), (0.05, 0.4), (0.25, 0.02), (0.52, 0.05), (0.75, 0.22)], 0.75),
    g(&[A_BOWL[0], A_BOWL[1], A_BOWL[2], A_BOWL[3], A_BOWL[4], A_BOWL[5], (0.66, 1.0), (0.74, 2.1), (0.67, 1.0), (0.68, 0.15), (0.78, 0.0), (0.95, 0.2)], 0.95),
    g(&[(0.08, 0.3), (0.45, 0.58), (0.55, 0.85), (0.38, 0.98), (0.14, 0.62), (0.15, 0.15), (0.4, 0.0), (0.7, 0.2)], 0.7),
    g(&[(0.08, 0.3), (0.38, 1.3), (0.55, 2.0), (0.45, 2.2), (0.3, 1.8), (0.25, 0.5), (0.2, -0.5), (0.13, -1.0), (0.05, -0.75), (0.22, -0.2), (0.45, 0.1), (0.65, 0.25)], 0.65),
    g(&[A_BOWL[0], A_BOWL[1], A_BOWL[2], A_BOWL[3], A_BOWL[4], A_BOWL[5], (0.62, 0.92), (0.58, 0.0), (0.46, -0.82), (0.25, -1.05), (0.1, -0.85), (0.3, -0.4), (0.6, -0.05), (0.85, 0.2)], 0.85),
    g(&[(0.08, 0.3), (0.38, 1.4), (0.45, 2.1), (0.3, 2.2), (0.15, 1.8), (0.1, 0.0), (0.2, 0.68), (0.4, 0.95), (0.55, 0.8), (0.57, 0.2), (0.65, 0.0), (0.85, 0.2)], 0.85),
    gl(&[(0.12, 0.55), (0.25, 0.95), (0.2, 0.3), (0.28, 0.02), (0.5, 0.2)], &[&[(0.31, 1.5), (0.35, 1.53)]], 0.5),
    gl(&[(0.12, 0.55), (0.3, 0.95), (0.28, 0.0), (0.2, -0.8), (0.05, -1.05), (-0.05, -0.85), (0.15, -0.4), (0.45, -0.05), (0.6, 0.2)], &[&[(0.36, 1.5), (0.4, 1.53)]], 0.6),
    g(&[(0.08, 0.3), (0.38, 1.4), (0.45, 2.1), (0.3, 2.2), (0.15, 1.8), (0.1, 0.0), (0.2, 0.6), (0.45, 0.95), (0.55, 0.75), (0.25, 0.5), (0.45, 0.3), (0.6, 0.02), (0.8, 0.2)], 0.8),
    g(&[(0.08, 0.3), (0.38, 1.4), (0.45, 2.1), (0.3, 2.2), (0.15, 1.8), (0.15, 0.4), (0.25, 0.02), (0.5, 0.2)], 0.5),
    g(&[(0.04, 0.55), (0.15, 0.95), (0.12, 0.0), (0.2, 0.7), (0.35, 0.95), (0.45, 0.7), (0.45, 0.0), (0.55, 0.7), (0.7, 0.95), (0.8, 0.7), (0.8, 0.15), (0.88, 0.0), (1.05, 0.2)], 1.05),
    g(&[(0.04, 0.55), (0.15, 0.95), (0.12, 0.0), (0.2, 0.7), (0.38, 0.95), (0.5, 0.7), (0.5, 0.15), (0.58, 0.0), (0.75, 0.2)], 0.75),
    g(&[(0.45, 0.95), (0.2, 0.9), (0.05, 0.5), (0.15, 0.05), (0.4, 0.05), (0.55, 0.5), (0.45, 0.95), (0.6, 0.8), (0.8, 0.85)], 0.8),
    g(&[(0.04, 0.5), (0.2, 0.95), (0.18, 0.0), (0.15, -1.05), (0.17, -0.2), (0.22, 0.6), (0.45, 0.95), (0.62, 0.6), (0.5, 0.1), (0.25, 0.05), (0.5, 0.0), (0.75, 0.2)], 0.75),
    g(&[A_BOWL[0], A_BOWL[1], A_BOWL[2], A_BOWL[3], A_BOWL[4], A_BOWL[5], (0.62, 0.92), (0.58, 0.0), (0.55, -1.05), (0.65, -0.6), (0.7, -0.1), (0.9, 0.2)], 0.9),
    g(&[(0.04, 0.5), (0.2, 1.0), (0.33, 0.88), (0.42, 0.95), (0.38, 0.4), (0.45, 0.02), (0.65, 0.2)], 0.65),
    g(&[(0.08, 0.4), (0.3, 1.0), (0.42, 0.6), (0.45, 0.25), (0.3, 0.0), (0.1, 0.1), (0.4, 0.05), (0.65, 0.2)], 0.65),
    gl(&[(0.08, 0.3), (0.3, 1.0), (0.38, 1.7), (0.3, 1.0), (0.25, 0.3), (0.35, 0.02), (0.6, 0.2)], &[&[(0.08, 1.02), (0.62, 1.12)]], 0.6),
    g(&[(0.04, 0.5), (0.15, 0.95), (0.12, 0.25), (0.25, 0.0), (0.45, 0.25), (0.55, 0.95), (0.5, 0.2), (0.6, 0.0), (0.8, 0.2)], 0.8),
    g(&[(0.04, 0.5), (0.15, 0.95), (0.25, 0.4), (0.35, 0.0), (0.5, 0.6), (0.6, 0.95), (0.55, 0.8), (0.8, 0.85)], 0.8),
    g(&[(0.04, 0.5), (0.15, 0.95), (0.15, 0.25), (0.27, 0.0), (0.42, 0.4), (0.5, 0.9), (0.52, 0.2), (0.65, 0.0), (0.8, 0.6), (0.85, 0.95), (0.8, 0.8), (1.05, 0.85)], 1.05),
    gl(&[(0.04, 0.6), (0.2, 0.95), (0.35, 0.5), (0.5, 0.05), (0.7, 0.2)], &[&[(0.55, 0.95), (0.15, 0.05)]], 0.7),
    g(&[(0.04, 0.5), (0.15, 0.95), (0.12, 0.25), (0.25, 0.0), (0.45, 0.25), (0.55, 0.95), (0.5, 0.0), (0.4, -0.85), (0.22, -1.05), (0.08, -0.85), (0.3, -0.4), (0.6, -0.05), (0.85, 0.2)], 0.85),
    g(&[(0.05, 0.8), (0.3, 1.0), (0.55, 0.9), (0.15, 0.05), (0.35, 0.15), (0.5, -0.3), (0.35, -0.9), (0.2, -0.7), (0.45, -0.1), (0.7, 0.2)], 0.7),
];

// Capitals, about 2.4 tall.
#[rustfmt::skip]
const UPPER: [Glyph; 26] = [
    gl(&[(0.0, 0.0), (0.45, 1.3), (0.8, 2.4), (0.92, 1.2), (1.0, 0.1), (1.2, 0.2)], &[&[(0.3, 0.85), (1.2, 1.1)]], 1.2),
    g(&[(0.3, 2.2), (0.25, 1.2), (0.2, 0.0), (0.25, 1.5), (0.6, 2.4), (1.0, 2.1), (0.8, 1.4), (0.4, 1.25), (1.0, 1.0), (1.05, 0.4), (0.6, 0.02), (0.2, 0.15), (0.6, 0.1), (1.2, 0.2)], 1.2),
    g(&[(1.1, 2.0), (0.9, 2.4), (0.45, 2.2), (0.1, 1.4), (0.1, 0.5), (0.4, 0.0), (0.85, 0.1), (1.1, 0.3)], 1.1),
    g(&[(0.35, 2.3), (0.3, 1.2), (0.25, 0.05), (0.05, 0.1), (0.3, 0.0), (0.9, 0.3), (1.2, 1.2), (0.9, 2.2), (0.4, 2.4), (0.05, 2.1), (0.5, 1.9), (1.3, 1.8)], 1.3),
    g(&[(1.0, 2.2), (0.6, 2.4), (0.3, 2.1), (0.55, 1.4), (0.75, 1.35), (0.2, 1.2), (0.05, 0.5), (0.35, 0.0), (0.8, 0.05), (1.1, 0.3)], 1.1),
    gl(&[(0.75, 2.35), (0.55, 1.2), (0.35, 0.1), (0.1, 0.0), (0.05, 0.3), (0.6, 0.3), (1.0, 0.25)], &[&[(0.05, 2.15), (0.5, 2.4), (1.35, 2.35)], &[(0.3, 1.2), (0.95, 1.3)]], 1.0),
    g(&[(1.1, 2.0), (0.85, 2.4), (0.4, 2.2), (0.1, 1.4), (0.15, 0.4), (0.5, 0.0), (0.95, 0.3), (1.05, 1.0), (0.95, 0.0), (0.85, -0.9), (0.6, -1.0), (0.7, -0.4), (1.1, 0.0), (1.3, 0.2)], 1.3),
    g(&[(0.15, 2.2), (0.2, 1.0), (0.1, 0.0), (0.3, 1.0), (0.7, 1.25), (1.0, 1.2), (1.1, 2.4), (0.95, 1.0), (0.95, 0.1), (1.2, 0.2)], 1.2),
    g(&[(0.9, 2.2), (0.6, 2.4), (0.45, 1.6), (0.35, 0.4), (0.15, 0.0), (0.0, 0.3), (0.4, 0.3), (0.8, 0.2)], 0.8),
    g(&[(0.4, 2.0), (0.8, 2.4), (0.7, 1.2), (0.55, -0.4), (0.3, -1.0), (0.05, -0.8), (0.2, -0.2), (0.7, 0.1), (1.0, 0.2)], 1.0),
    g(&[(0.25, 2.3), (0.2, 1.1), (0.1, 0.0), (0.25, 0.9), (1.0, 2.3), (0.55, 1.4), (0.3, 1.0), (0.6, 0.9), (0.85, 0.15), (1.05, 0.05), (1.25, 0.2)], 1.25),
    g(&[(0.7, 2.0), (0.9, 2.4), (0.6, 2.3), (0.4, 1.3), (0.25, 0.3), (0.05, 0.0), (0.25, -0.1), (0.6, 0.05), (1.0, 0.0), (1.2, 0.2)], 1.2),
    g(&[(0.0, 0.0), (0.15, 1.5), (0.3, 2.3), (0.45, 1.2), (0.55, 0.1), (0.7, 1.3), (0.95, 2.3), (1.05, 1.2), (1.05, 0.2), (1.15, 0.0), (1.35, 0.2)], 1.35),
    g(&[(0.0, 0.0), (0.2, 1.5), (0.35, 2.3), (0.55, 1.1), (0.8, 0.0), (0.95, 1.2), (1.1, 2.4), (1.1, 1.6), (1.3, 1.9)], 1.3),
    g(&[(0.7, 2.3), (0.3, 2.1), (0.05, 1.2), (0.25, 0.1), (0.7, 0.05), (1.0, 1.0), (0.85, 2.1), (0.55, 2.4), (0.4, 2.0), (0.9, 1.9), (1.2, 2.0)], 1.2),
    g(&[(0.25, 2.2), (0.2, 1.1), (0.1, 0.0), (0.2, 1.2), (0.5, 2.3), (1.0, 2.2), (1.05, 1.6), (0.6, 1.2), (0.25, 1.25), (0.9, 1.2), (1.2, 1.25)], 1.2),
    g(&[(0.7, 2.3), (0.3, 2.1), (0.05, 1.2), (0.25, 0.1), (0.7, 0.05), (1.0, 1.0), (0.85, 2.1), (0.55, 2.4), (0.4, 2.0), (0.5, 0.6), (0.7, 0.15), (1.2, 0.0), (1.3, 0.2)], 1.3),
    g(&[(0.25, 2.2), (0.2, 1.1), (0.1, 0.0), (0.2, 1.2), (0.5, 2.3), (1.0, 2.2), (1.05, 1.6), (0.6, 1.2), (0.35, 1.25), (0.7, 0.9), (0.95, 0.1), (1.25, 0.2)], 1.25),
    g(&[(0.0, 0.2), (0.5, 1.2), (1.0, 2.2), (0.8, 2.4), (0.45, 2.1), (0.6, 1.4), (0.9, 0.8), (0.75, 0.1), (0.3, 0.0), (0.15, 0.25), (0.6, 0.15), (1.1, 0.2)], 1.1),
    gl(&[(0.75, 2.3), (0.55, 1.2), (0.4, 0.2), (0.15, 0.0), (0.05, 0.3), (0.5, 0.25), (0.9, 0.2)], &[&[(0.0, 2.0), (0.4, 2.35), (1.3, 2.3)]], 0.9),
    g(&[(0.05, 2.0), (0.2, 2.3), (0.15, 1.0), (0.3, 0.05), (0.7, 0.1), (0.95, 1.2), (1.05, 2.3), (0.95, 0.8), (1.0, 0.0), (1.25, 0.2)], 1.25),
    g(&[(0.0, 2.1), (0.2, 2.4), (0.4, 1.2), (0.55, 0.0), (0.8, 1.2), (1.15, 2.4), (1.0, 2.1), (1.3, 2.1)], 1.3),
    g(&[(0.0, 2.1), (0.15, 2.4), (0.3, 1.0), (0.4, 0.0), (0.6, 1.2), (0.7, 1.8), (0.85, 0.6), (0.95, 0.0), (1.2, 1.4), (1.45, 2.4), (1.3, 2.1), (1.6, 2.1)], 1.6),
    gl(&[(0.0, 2.2), (0.3, 2.3), (0.6, 1.2), (0.9, 0.1), (1.2, 0.2)], &[&[(1.1, 2.3), (0.6, 1.2), (0.1, 0.0)]], 1.2),
    g(&[(0.0, 2.0), (0.2, 2.3), (0.2, 1.4), (0.45, 1.0), (0.8, 1.4), (1.0, 2.3), (0.85, 0.5), (0.6, -0.6), (0.35, -1.0), (0.25, -0.6), (0.7, -0.1), (1.1, 0.2)], 1.1),
    g(&[(0.1, 2.1), (0.5, 2.4), (1.1, 2.3), (0.6, 1.3), (0.1, 0.1), (0.6, 0.3), (1.0, 0.0), (1.25, 0.2)], 1.25),
];

/// Curve points between two path points.
const STEPS: usize = 8;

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
    render(img, s, &written(name), rgb);
}

/// The pen strokes `name` is signed with, in pen units (y up), before they're fitted to a box.
pub fn written(name: &str) -> Vec<Vec<(f32, f32)>> {
    let mut seed = 0xCBF2_9CE4_8422_2325u64;
    for b in name.bytes() {
        seed = (seed ^ u64::from(b.to_ascii_lowercase())).wrapping_mul(0x0100_0000_01B3);
    }
    let mut r = Rng(seed | 1);
    for _ in 0..3 {
        r.next();
    }
    write(name, &mut r)
}

/// The hand: how this person writes.
struct Hand {
    /// How far letters lean (x per unit of height).
    slant: f32,
    /// How wide the small letters are.
    wide: f32,
    /// How big the capitals are next to the small letters.
    cap: f32,
    /// How much each point strays.
    wobble: f32,
    /// Whether long words trail off after the first few letters, and after how many.
    trails: bool,
    legible: usize,
    /// Dots the i's and crosses the t's.
    dots: bool,
}

fn write(name: &str, r: &mut Rng) -> Vec<Stroke> {
    let hand = Hand {
        slant: r.f(0.12, 0.42),
        wide: r.f(0.85, 1.3),
        cap: r.f(1.0, 1.35),
        wobble: r.f(0.025, 0.06),
        trails: r.chance(50),
        legible: 2 + (r.next() % 4) as usize,
        dots: r.chance(60),
    };
    let slope = r.f(-0.04, 0.06);
    let phase = r.f(0.0, 2.0 * PI);

    let mut strokes: Vec<Stroke> = Vec::new();
    let mut lifted: Vec<Stroke> = Vec::new();
    let mut x = 0.0f32;
    let words: Vec<&str> = name.split_whitespace().collect();
    for (wi, word) in words.iter().enumerate() {
        let letters: Vec<char> = word.chars().filter(|c| c.is_ascii_alphabetic()).collect();
        let n = letters.len();
        let mut path: Vec<(f32, f32)> = Vec::new();
        for (i, &c) in letters.iter().enumerate() {
            let upper = i == 0;
            let glyph = if upper {
                &UPPER[(c.to_ascii_uppercase() as u8 - b'A') as usize]
            } else {
                &LOWER[(c.to_ascii_lowercase() as u8 - b'a') as usize]
            };
            // Past the legible part of a long word the letters shrink and flatten into a line.
            let fade = if hand.trails && !upper && n > hand.legible + 2 && i > hand.legible {
                1.0 - 0.6 * (i - hand.legible) as f32 / (n - hand.legible) as f32
            } else {
                1.0
            };
            let (sx, sy) = if upper { (hand.cap * r.f(0.9, 1.1), hand.cap) } else { (hand.wide * (0.6 + 0.4 * fade), fade * r.f(0.9, 1.1)) };
            let w = hand.wobble * if fade < 1.0 { 1.6 } else { 1.0 };
            for &(px, py) in glyph.path {
                path.push((x + px * sx + r.f(-w, w), py * sy + r.f(-w, w)));
            }
            if (upper || (hand.dots && fade > 0.8)) && !glyph.lifted.is_empty() {
                for st in glyph.lifted {
                    let (jx, jy) = (r.f(-0.08, 0.12), r.f(-0.05, 0.1));
                    lifted.push(st.iter().map(|&(px, py)| (x + px * sx + jx, py * sy + jy)).collect());
                }
            }
            x += glyph.adv * sx + r.f(-0.02, 0.06);
        }
        if path.is_empty() {
            continue;
        }
        // Lift off a little past the last letter.
        let (lx, ly) = path[path.len() - 1];
        path.push((lx + 0.3, ly + 0.12));
        strokes.push(curve(&path));
        if wi + 1 < words.len() {
            x += r.f(0.45, 0.9);
        }
    }
    let end = x;
    let start = -0.2;
    match r.next() % 10 {
        // A line underneath, sagging a little.
        0..=2 => {
            let (y0, y1, sag) = (r.f(-0.55, -0.3), r.f(-0.4, -0.1), r.f(0.05, 0.2));
            let mut st = Stroke::new();
            for i in 0..=40 {
                let t = i as f32 / 40.0;
                st.push((start + (end + 0.4 - start) * t, y0 + (y1 - y0) * t - sag * sin(PI * t)));
            }
            strokes.push(st);
        }
        // The last stroke swings back under the name.
        3..=4 => {
            if let Some(last) = strokes.last_mut() {
                let p0 = *last.last().unwrap_or(&(end, 0.0));
                let p1 = (p0.0 + r.f(0.6, 1.1), p0.1 - r.f(0.4, 0.8));
                let p2 = (start + (end - start) * 0.5, r.f(-1.3, -0.9));
                let p3 = (start + (end - start) * r.f(0.05, 0.25), r.f(-0.7, -0.4));
                for i in 1..=40 {
                    last.push(bezier(p0, p1, p2, p3, i as f32 / 40.0));
                }
            }
        }
        _ => {}
    }
    strokes.extend(lifted);
    // Slant, baseline slope and a slow wander.
    for st in &mut strokes {
        for p in st.iter_mut() {
            let y = p.1 + slope * p.0 + 0.06 * sin(p.0 * 0.9 + phase);
            *p = (p.0 + hand.slant * y, y);
        }
    }
    strokes
}

/// A smooth curve through the path's points (Catmull-Rom).
fn curve(pts: &[(f32, f32)]) -> Stroke {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut out = Vec::with_capacity(n * STEPS + 1);
    for i in 0..n - 1 {
        let (p0, p1, p2, p3) = (pts[i.saturating_sub(1)], pts[i], pts[i + 1], pts[(i + 2).min(n - 1)]);
        for k in 0..STEPS {
            let t = k as f32 / STEPS as f32;
            let (t2, t3) = (t * t, t * t * t);
            let f = |a: f32, b: f32, c: f32, d: f32| {
                0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t2 + (3.0 * b - a - 3.0 * c + d) * t3)
            };
            out.push((f(p0.0, p1.0, p2.0, p3.0), f(p0.1, p1.1, p2.1, p3.1)));
        }
    }
    out.push(pts[n - 1]);
    out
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
    let px: Vec<Stroke> =
        strokes.iter().map(|st| st.iter().map(|p| (left + (p.0 - x0) * scale, mid - (p.1 - cy) * scale)).collect()).collect();
    // A fine pen: about a tenth of the x-height, never under a pixel and a half.
    pen_strokes(img, &px, (scale * 0.11).clamp(1.4, 3.2), rgb);
}

/// Inks strokes given in pixels with a pen `pen` pixels wide: heavier going down the page, light
/// going up, thin where it lands and lifts.
pub fn pen_strokes(img: &mut Image, strokes: &[Vec<(f32, f32)>], pen: f32, rgb: [u8; 3]) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in strokes.iter().flatten() {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    if x1 < x0 {
        return;
    }
    // Coverage over the strokes (and a margin), kept at its highest so crossings don't get darker.
    let m = pen + 3.0;
    let (bx, by) = ((floor(x0 - m) as i32).max(0), (floor(y0 - m) as i32).max(0));
    let bw = (ceil(x1 + m) as i32).min(img.width as i32) - bx;
    let bh = (ceil(y1 + m) as i32).min(img.height as i32) - by;
    if bw <= 0 || bh <= 0 {
        return;
    }
    let mut cov = alloc::vec![0f32; (bw * bh) as usize];
    for pts in strokes {
        let n = pts.len();
        for k in 1..n {
            let (a, b) = (pts[k - 1], pts[k]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let len = sqrt(dx * dx + dy * dy);
            if len < 0.01 && n > 2 {
                continue;
            }
            let down = if len > 0.0 { clamp01(dy / len * 1.2 + 0.3) } else { 0.5 };
            let ends = clamp01((k.min(n - k) as f32) / 6.0);
            let rad = pen * 0.5 * (0.55 + 0.45 * down) * (0.5 + 0.5 * ends);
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

/// A signature someone drew (strokes of points, y down the page, any size), smoothed and put in
/// the box of slot `s` like a written one.
pub fn drawn(img: &mut Image, s: &Slot, strokes: &[Vec<(f32, f32)>], rgb: [u8; 3]) {
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in strokes.iter().flatten() {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    if x1 < x0 {
        return;
    }
    // Into pen units about as tall as a written signature, the right way up.
    let k = 3.4 / (y1 - y0).max((x1 - x0) * 0.15).max(0.001);
    let st: Vec<Stroke> = strokes
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| {
            let pts: Vec<(f32, f32)> = s.iter().map(|&(x, y)| (x * k, -y * k)).collect();
            if pts.len() == 1 {
                alloc::vec![pts[0], (pts[0].0 + 0.06, pts[0].1 + 0.02)]
            } else {
                curve(&pts)
            }
        })
        .collect();
    render(img, s, &st, rgb);
}

/// A drawn signature as TenEight.exe saves it (signature.txt): a stroke per line, its points as
/// `x,y` with spaces between.
pub fn parse(text: &str) -> Vec<Vec<(f32, f32)>> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| {
            l.split_whitespace()
                .filter_map(|p| {
                    let (x, y) = p.split_once(',')?;
                    Some((x.parse().ok()?, y.parse().ok()?))
                })
                .collect::<Vec<(f32, f32)>>()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

#[allow(clippy::too_many_arguments)]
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
