//! card-preview <card.bmp> <layout.toml> <out.bmp>
//!
//! Prints a sample identity on a card template with the mod's own drawing code and writes the
//! result as a BMP, so a template and its layout can be checked without the game.

extern crate alloc;

#[path = "../../../mods/idcheck/src/card.rs"]
mod card;
#[path = "../../../mods/idcheck/src/font.rs"]
mod font;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 4 {
        eprintln!("card-preview <card.bmp> <layout.toml> <out.bmp>");
        std::process::exit(2);
    }
    let mut img = card::read_bmp(&std::fs::read(&a[1]).expect("card")).expect("not a 24/32-bit BMP");
    let layout = card::read_layout(&std::fs::read_to_string(&a[2]).expect("layout"));
    let sample = [
        ("dln", "RMZ-482-07-915-3"), ("surname", "RAMIREZ"), ("forename", "MARCUS"),
        ("address1", "PORT GELLHORN,"), ("address2", "LEONIDA"), ("dob", "08/14/1991"),
        ("exp", "08/14/2031"), ("iss", "03/02/2023"), ("rest", "NONE"), ("end", "NONE"),
        ("sex", "M"), ("hgt", "5'-11\""), ("dd", "R2290418836571"), ("class", "D"), ("sign", "M Ramirez"),
    ];
    for (key, slot) in &layout {
        if let Some((_, v)) = sample.iter().find(|(k, _)| k == key) {
            card::print(&mut img, slot, v, [58, 58, 62]);
        }
    }
    let (w, h) = (img.width as usize, img.height as usize);
    let mut out = Vec::with_capacity(54 + w * h * 4);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&((54 + w * h * 4) as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&54u32.to_le_bytes());
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(w as i32).to_le_bytes());
    out.extend_from_slice(&(h as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    for y in (0..h).rev() {
        for x in 0..w {
            let p = &img.rgba[(y * w + x) * 4..(y * w + x) * 4 + 4];
            out.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
        }
    }
    std::fs::write(&a[3], out).expect("write");
}
