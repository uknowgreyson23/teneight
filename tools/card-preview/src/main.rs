//! card-preview: the ID cards drawn with the mod's own code, to check a card and its layout
//! without starting the game, and to make the pictures in the README.
//!
//!   card-preview <card.bmp> <layout.toml> <out.png>   one card, filled in with a sample person
//!   card-preview --signs <out.png>                    a sheet of sample signatures
//!   card-preview --signature <name> <out.txt>         a signature as TenEight.exe saves a drawn one
//!   card-preview <ids folder> <out folder>            every card in the folder filled in, flat
//!                                                     and as the game shows it (turned, with its
//!                                                     shadow and the record check under it)
//!
//! The PNGs come out uncompressed (there are no dependencies here); Make-Screenshots.ps1 shrinks
//! them for the README.

extern crate alloc;
// person.rs and panel.rs take their Date from zrox; here it's the one below.
extern crate self as zrox;

#[allow(dead_code)]
#[path = "../../../mods/idcheck/src/citation.rs"]
mod citation;
#[path = "../../../mods/idcheck/src/card.rs"]
mod card;
#[path = "../../../mods/idcheck/src/font.rs"]
mod font;
#[path = "../../../mods/idcheck/src/math.rs"]
mod math;
#[path = "../../../mods/idcheck/src/panel.rs"]
mod panel;
#[path = "../../../mods/idcheck/src/person.rs"]
mod person;
#[path = "../../../mods/idcheck/src/present.rs"]
mod present;
#[allow(dead_code)]
#[path = "../../../mods/idcheck/src/sign.rs"]
mod sign;

use std::path::Path;

use card::{Image, Slot, Style};
use person::{Person, Rates, Status};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Date {
    pub day: u32,
    pub month: u32,
    pub year: u32,
}

const TODAY: Date = Date { day: 3, month: 12, year: 2026 };
const CLOCK: (u32, u32) = (22, 47);
const INK: [u8; 3] = [42, 42, 46];
const PEN: [u8; 3] = [31, 37, 56];
const TILT: f32 = 2.0;
/// Card width on screen and the gap to the panel, in the game's screen units (as the mod's
/// defaults), and how wide the README pictures are.
const SCREEN_CARD: f32 = 640.0;
const SCREEN_GAP: f32 = 24.0;
const SHOT_WIDTH: u32 = 700;

/// The officer on the sample VCPD card.
const OFFICER: [(&str, &str); 6] = [
    ("badge", "482913-027"),
    ("name", "Dana Whitlock"),
    ("sign", "Dana Whitlock"),
    ("sign_name", "Dana Whitlock"),
    ("rank", "Police Officer"),
    ("back_name", "Dana Whitlock"),
];

type Layout = Vec<(String, Slot)>;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.len() {
        3 if a[1] == "--signs" => signs(Path::new(&a[2])),
        4 if a[1] == "--signature" => signature(&a[2], Path::new(&a[3])),
        4 => one(&a[1], &a[2], &a[3]),
        3 => all(Path::new(&a[1]), Path::new(&a[2])),
        _ => {
            eprintln!("see the top of tools/card-preview/src/main.rs for how to run it");
            std::process::exit(2);
        }
    }
}

fn one(card: &str, layout: &str, out: &str) {
    let (img, layout) = load(Path::new(card), Path::new(layout)).unwrap_or_else(|e| fail(&e));
    let p = find(|p| !p.out_of_state && p.status == Status::Valid);
    let filled = fill(&img, &layout, |k| person::field(&p, k).or_else(|| officer(k)));
    write_png(Path::new(out), &filled);
}

fn all(dir: &Path, out: &Path) {
    std::fs::create_dir_all(out).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));

    // Someone local with a warrant and a past, someone visiting from Liberty State with a clean
    // record (and one of them signing the whole name).
    let local = find(|p| {
        !p.out_of_state && p.status == Status::Valid && p.warrant.is_some() && p.priors.len() == 2 && p.male && grown(p)
    });
    let visitor = find(|p| {
        p.out_of_state && p.status == Status::Valid && p.warrant.is_none() && p.priors.is_empty() && !p.male && grown(p)
            && p.last != local.last
            && person::signature(p).split(' ').next().is_some_and(|w| w.len() > 1)
    });

    let cards: [(&str, &Person, bool); 3] = [("leonida_license", &local, true), ("liberty_license", &visitor, true), ("vcpd_id", &local, false)];
    let mut made = 0;
    for (name, p, with_record) in cards {
        let Ok((img, layout)) = load(&dir.join(format!("{name}.bmp")), &dir.join(format!("{name}.toml"))) else {
            eprintln!("{name}: not in {}", dir.display());
            continue;
        };
        let filled = if name == "vcpd_id" {
            fill(&img, &layout, officer)
        } else {
            fill(&img, &layout, |k| person::field(p, k))
        };
        write_png(&out.join(format!("{name}.png")), &filled);
        let record = with_record.then(|| panel::record(p, TODAY, CLOCK));
        if let Some(r) = &record {
            write_png(&out.join(format!("{name}_record.png")), r);
        }
        let shot = screen(&filled, record.as_ref());
        write_png(&out.join(format!("{name}_shot.png")), &resize(&shot, SHOT_WIDTH));
        // A citation and a written warning for the local driver, as TenEight.Traffic writes them.
        if name == "leonida_license" {
            for (file, key, speeds, warning) in [("citation", "speeding", Some((35, 54)), false), ("warning", "tail_light", None, true)] {
                let t = citation::Ticket {
                    statute: citation::statute(key),
                    speeds,
                    warning,
                    reference: citation::reference(&TODAY, if warning { 382 } else { 381 }),
                    today: TODAY,
                    clock: CLOCK,
                    officer: "Dana Whitlock",
                    badge: "482913-027",
                    officer_strokes: &[],
                    vehicle: ("Declasse", "Vigero"),
                    location: "OCEAN DR AND 9TH ST, VICE CITY",
                };
                let doc = citation::draw(&t, p);
                write_png(&out.join(format!("{file}.png")), &doc);
                write_png(&out.join(format!("{file}_shot.png")), &resize(&present::hold(&doc, TILT, true), 560));
                std::fs::write(out.join(format!("{file}.ticket")), citation::ticket_file(&t, p)).ok();
            }
        }
        // The back, if there is one, held up leaning the other way (as when it's turned over).
        if let Ok((bimg, blayout)) = load(&dir.join(format!("{name}_back.bmp")), &dir.join(format!("{name}_back.toml"))) {
            let back = if name == "vcpd_id" { fill(&bimg, &blayout, officer) } else { fill(&bimg, &blayout, |k| person::field(p, k)) };
            write_png(&out.join(format!("{name}_back.png")), &back);
            let held = present::hold(&back, -TILT, true);
            write_png(&out.join(format!("{name}_back_shot.png")), &resize(&held, SHOT_WIDTH));
        }
        println!("{name}: {} {}", p.first, p.last);
        made += 1;
    }
    if made == 0 {
        fail("no cards found");
    }
}

/// The first sample person (by seed) that `want` likes.
fn find(want: impl Fn(&Person) -> bool) -> Person {
    let rates = Rates { suspended: 6, out_of_state: 12, warrant: 6 };
    (1..200_000u64)
        .map(|i| person::make(i.wrapping_mul(0x9E37_79B9_7F4A_7C15), TODAY, &rates))
        .find(|p| want(p))
        .unwrap_or_else(|| fail("no sample person fits"))
}

fn officer(key: &str) -> Option<String> {
    OFFICER.iter().find(|(k, _)| *k == key).map(|(_, v)| v.to_string())
}

fn load(card: &Path, layout: &Path) -> Result<(Image, Layout), String> {
    let bytes = std::fs::read(card).map_err(|e| format!("{}: {e}", card.display()))?;
    let img = card::read_bmp(&bytes).ok_or_else(|| format!("{}: not a 24/32-bit BMP", card.display()))?;
    let text = std::fs::read_to_string(layout).map_err(|e| format!("{}: {e}", layout.display()))?;
    Ok((img, card::read_layout(&text)))
}

/// As the mod does it: values in the card's ink, signatures in the pen's.
fn fill(img: &Image, layout: &Layout, value: impl Fn(&str) -> Option<String>) -> Image {
    let mut img = img.clone();
    for (key, slot) in layout {
        if let Some(text) = value(key) {
            card::print(&mut img, slot, &text, if slot.style == Style::Sign { PEN } else { INK });
        }
    }
    img
}

/// The card turned and shadowed, with the record panel under it, laid out the way the mod puts
/// them on screen (at the card's own pixel size).
fn screen(card: &Image, record: Option<&Image>) -> Image {
    let held = present::hold(card, TILT, true);
    let Some(record) = record else { return held };
    let k = card.width as f32 / SCREEN_CARD;
    let panel = resize(record, card.width);
    let left = (held.width - card.width) / 2;
    let top = held.height / 2 + card.height / 2 + (SCREEN_GAP * k) as u32;
    let mut out = Image::new(held.width, (top + panel.height + present::MARGIN).max(held.height));
    over(&mut out, &panel, left, top);
    over(&mut out, &held, 0, 0);
    out
}

/// Lays `top` over `img` with its corner at (x, y).
fn over(img: &mut Image, top: &Image, x: u32, y: u32) {
    for ty in 0..top.height {
        for tx in 0..top.width {
            let (px, py) = (x + tx, y + ty);
            if px >= img.width || py >= img.height {
                continue;
            }
            let s = ((ty * top.width + tx) * 4) as usize;
            let d = ((py * img.width + px) * 4) as usize;
            let sa = top.rgba[s + 3] as f32 / 255.0;
            let da = img.rgba[d + 3] as f32 / 255.0;
            let a = sa + da * (1.0 - sa);
            if a <= 0.0 {
                continue;
            }
            for c in 0..3 {
                let v = (top.rgba[s + c] as f32 * sa + img.rgba[d + c] as f32 * da * (1.0 - sa)) / a;
                img.rgba[d + c] = v.round().min(255.0) as u8;
            }
            img.rgba[d + 3] = (a * 255.0).round() as u8;
        }
    }
}

/// `img` scaled to `width` (keeping its shape), each pixel the average of what it covers.
fn resize(img: &Image, width: u32) -> Image {
    let s = img.width as f32 / width as f32;
    let height = ((img.height as f32 / s).round() as u32).max(1);
    let mut out = Image::new(width, height);
    for oy in 0..height {
        let (y0, y1) = (oy as f32 * s, ((oy + 1) as f32 * s).min(img.height as f32));
        for ox in 0..width {
            let (x0, x1) = (ox as f32 * s, ((ox + 1) as f32 * s).min(img.width as f32));
            let mut acc = [0f32; 4];
            let mut total = 0.0;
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
            out.rgba[o + 3] = (acc[3] / total * 255.0).round().min(255.0) as u8;
        }
    }
    out
}

/// An RGBA PNG with the image data stored, not compressed.
fn write_png(path: &Path, img: &Image) {
    let row = img.width as usize * 4;
    let mut raw = Vec::with_capacity((row + 1) * img.height as usize);
    for y in 0..img.height as usize {
        raw.push(0);
        raw.extend_from_slice(&img.rgba[y * row..(y + 1) * row]);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    let (mut s1, mut s2) = (1u32, 0u32);
    for &v in &raw {
        s1 = (s1 + v as u32) % 65_521;
        s2 = (s2 + s1) % 65_521;
    }
    z.extend_from_slice(&((s2 << 16) | s1).to_be_bytes());

    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&img.width.to_be_bytes());
    ihdr.extend_from_slice(&img.height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in [(b"IHDR", &ihdr), (b"IDAT", &z), (b"IEND", &Vec::new())] {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[start..]);
        out.extend_from_slice(&crc.to_be_bytes());
    }
    std::fs::write(path, out).unwrap_or_else(|e| fail(&format!("{}: {e}", path.display())));
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(1);
}

/// A sheet of sample signatures, to judge the handwriting.
fn signs(out: &Path) {
    let names = [
        "J Duval", "Marcus Ramirez", "Renee Rivera", "K Castillo", "Dana Whitlock", "Lucia Caminos", "T Washington",
        "Brittany Holloway", "Hector Mendoza", "Q Fuentes", "Yolanda Garrett", "Oscar Navarro", "Ivy Bennett",
        "W Jenkins", "Gina Padilla", "Shawn McCoy", "Zane Ortiz", "Sophia Graves",
    ];
    let (cols, cw, ch) = (3u32, 300u32, 110u32);
    let rows = (names.len() as u32).div_ceil(cols);
    let mut img = Image::new(cols * cw, rows * ch);
    img.rgba.chunks_exact_mut(4).for_each(|p| p.copy_from_slice(&[247, 244, 236, 255]));
    for (i, n) in names.iter().enumerate() {
        let (cx, cy) = ((i as u32 % cols) * cw, (i as u32 / cols) * ch);
        let mut s = Slot::text(cx as f32 + 20.0, cy as f32 + 18.0, 64.0, Style::Sign);
        s.w = 250.0;
        card::print(&mut img, &s, n, PEN);
        let label = Slot::text(cx as f32 + 20.0, cy as f32 + 94.0, 8.0, Style::Regular);
        card::print(&mut img, &label, n, [150, 150, 150]);
    }
    write_png(out, &img);
}

/// Between 26 and 50, so the sample cards look like most people's.
fn grown(p: &Person) -> bool {
    (TODAY.year - 50..=TODAY.year - 26).contains(&p.born.year)
}

/// `name`'s written signature in the form of signature.txt, sized for the launcher's pad, as if
/// it had been drawn there.
fn signature(name: &str, out: &Path) {
    let strokes = sign::written(name);
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in strokes.iter().flatten() {
        x0 = x0.min(p.0);
        x1 = x1.max(p.0);
        y0 = y0.min(p.1);
        y1 = y1.max(p.1);
    }
    let k = (300.0 / (x1 - x0)).min(78.0 / (y1 - y0));
    let mut text = String::from("# Your signature, drawn in TenEight.exe.\r\n");
    for st in &strokes {
        let pts: Vec<String> = st.iter().map(|p| format!("{:.1},{:.1}", 40.0 + (p.0 - x0) * k, 16.0 + (y1 - p.1) * k)).collect();
        text.push_str(&pts.join(" "));
        text.push_str("\r\n");
    }
    std::fs::write(out, text).unwrap_or_else(|e| fail(&format!("{}: {e}", out.display())));
}
