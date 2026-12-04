//! The record check that comes back with a license: who it is, whether the license holds,
//! warrants and priors, on a mobile data terminal screen under the card.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use zrox::Date;

use crate::card::{self, Image, Slot, Style};
use crate::math::{clamp01, sqrt};
use crate::person::{self, Person, Status};

pub const WIDTH: u32 = 880;
const HEADER: u32 = 66;
const ROW: u32 = 46;
const PAD: f32 = 30.0;
const VALUE_X: f32 = 236.0;

const BG: [u8; 3] = [12, 17, 28];
const BLUE: [u8; 3] = [36, 92, 196];
const WHITE: [u8; 3] = [236, 241, 248];
const LABEL: [u8; 3] = [128, 143, 168];
const GREEN: [u8; 3] = [72, 204, 124];
const AMBER: [u8; 3] = [242, 182, 60];
const RED: [u8; 3] = [238, 84, 72];

/// The panel for `p`, checked at `clock` (hours, minutes) on `today`.
pub fn record(p: &Person, today: Date, clock: (u32, u32)) -> Image {
    let name = format!("{} {}", p.first, p.last);
    let age = age(&p.born, &today);
    let license = if p.out_of_state {
        "LIBERTY STATE (OUT OF STATE)".to_string()
    } else {
        format!("LEONIDA {}  CLASS D", p.dln)
    };
    let status = match p.status {
        Status::Suspended if p.out_of_state => ("SUSPENDED IN LIBERTY STATE".to_string(), RED),
        Status::Suspended => ("SUSPENDED".to_string(), RED),
        Status::Expired => (format!("EXPIRED {}", person::date(&p.expires)), AMBER),
        Status::Valid => (format!("VALID UNTIL {}", person::date(&p.expires)), GREEN),
    };
    let (warrant, warrant_ink) = match p.warrant {
        Some((what, court)) => (format!("ACTIVE: {what} ({court})"), RED),
        None => ("NONE".to_string(), WHITE),
    };
    let priors = if p.priors.is_empty() {
        "NONE".to_string()
    } else {
        p.priors.iter().map(|(what, year)| format!("{what} {year}")).collect::<Vec<_>>().join(", ")
    };
    let rows: [(&str, String, [u8; 3]); 6] = [
        ("NAME", name, WHITE),
        ("DOB", format!("{}  ({age})", person::date(&p.born)), WHITE),
        ("LICENSE", license, WHITE),
        ("STATUS", status.0, status.1),
        ("WARRANTS", warrant, warrant_ink),
        ("PRIORS", priors, if p.priors.is_empty() { WHITE } else { AMBER }),
    ];
    // The stripe down the side says it at a glance.
    let flag = if p.warrant.is_some() || p.status == Status::Suspended {
        RED
    } else if p.status == Status::Expired || !p.priors.is_empty() {
        AMBER
    } else {
        GREEN
    };

    let height = HEADER + 20 + ROW * rows.len() as u32 + 16;
    let mut img = Image::new(WIDTH, height);
    let (w, h) = (WIDTH as f32, height as f32);
    for y in 0..height {
        for x in 0..WIDTH {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let a = rounded(fx, fy, w, h, 20.0);
            if a <= 0.0 {
                continue;
            }
            let rgb = if fy < HEADER as f32 {
                BLUE
            } else if fx < 8.0 {
                flag
            } else {
                BG
            };
            let o = ((y * WIDTH + x) * 4) as usize;
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = (a * if fy < HEADER as f32 { 250.0 } else { 236.0 }) as u8;
        }
    }

    card::print(&mut img, &Slot::text(PAD, 22.0, 22.0, Style::Bold), "RECORD CHECK", WHITE);
    let stamp = format!("VCPD MOBILE DATA  {:02}:{:02}  {}", clock.0, clock.1, person::date(&today));
    let mut right = Slot::text(w - PAD, 26.0, 14.0, Style::Semibold);
    right.right = true;
    right.spacing = 0.05;
    card::print(&mut img, &right, &stamp, [196, 214, 242]);

    let mut y = (HEADER + 20) as f32;
    for (label, value, ink) in rows.iter() {
        let mut l = Slot::text(PAD, y + 15.0, 15.0, Style::Semibold);
        l.spacing = 0.08;
        card::print(&mut img, &l, label, LABEL);
        let mut v = Slot::text(VALUE_X, y + 13.0, 19.0, Style::Semibold);
        v.w = w - VALUE_X - PAD;
        card::print(&mut img, &v, value, *ink);
        y += ROW as f32;
        // A hairline between rows.
        if (y as u32) < height - 20 {
            for x in PAD as u32..WIDTH - PAD as u32 {
                let o = ((y as u32 * WIDTH + x) * 4) as usize;
                for k in 0..3 {
                    img.rgba[o + k] = img.rgba[o + k].saturating_add(14);
                }
            }
        }
    }
    img
}

/// Whole years from `born` to `today`.
fn age(born: &Date, today: &Date) -> u32 {
    let had_birthday = (today.month, today.day) >= (born.month, born.day);
    today.year.saturating_sub(born.year).saturating_sub(if had_birthday { 0 } else { 1 })
}

/// How much of the pixel at (x, y) is inside a w x h rectangle with corners of radius r.
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = x.clamp(r, w - r);
    let cy = y.clamp(r, h - r);
    let (dx, dy) = (x - cx, y - cy);
    clamp01(r + 0.5 - sqrt(dx * dx + dy * dy))
}
