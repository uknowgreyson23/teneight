//! Traffic citations and written warnings, the way eSummons writes them.
//!
//! eSummons is the electronic citation app this follows (https://esummons.web.app, v0.4.6.1):
//! the same document (agency header, citation number, driver, vehicle, offense, court, both
//! signatures, barcode, copy line) drawn for the screen, and the same `.ticket` file, which
//! eSummons opens. The offenses cite the Florida Statutes (Leonida is Florida): the section
//! numbers are the real ones; the amounts are typical Florida county totals for a civil
//! infraction, rounded, and differ from county to county.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use zrox::Date;

use crate::card::{self, Image, Slot, Style};
use crate::person::{self, Person};

/// One offense: what TenEight.Traffic calls it, the statute, how the citation words it, the
/// amount due (0: speeding works it out), and whether it needs a court date instead.
pub struct Statute {
    pub key: &'static str,
    pub code: &'static str,
    pub title: &'static str,
    pub fine: u32,
    pub court: bool,
}

const fn st(key: &'static str, code: &'static str, title: &'static str, fine: u32, court: bool) -> Statute {
    Statute { key, code, title, fine, court }
}

/// Florida Statutes, chapters 316 (State Uniform Traffic Control), 320 (registration) and 322
/// (driver licenses).
pub const STATUTES: &[Statute] = &[
    st("speeding", "316.183(2)", "UNLAWFUL SPEED", 0, false),
    st("red_light", "316.075(1)(c)1", "FAILED TO STOP AT A STEADY RED SIGNAL", 262, false),
    st("stop_sign", "316.123(2)(a)", "FAILED TO STOP AT A STOP SIGN", 166, false),
    st("tail_light", "316.221(1)", "TAIL LAMP INOPERATIVE", 116, false),
    st("seatbelt", "316.614(5)", "DRIVER NOT RESTRAINED BY A SAFETY BELT", 116, false),
    st("expired_tag", "320.07(3)(a)", "EXPIRED REGISTRATION, 6 MONTHS OR LESS", 116, false),
    st("following", "316.0895(1)", "FOLLOWING TOO CLOSELY", 166, false),
    st("phone", "316.305(3)(a)", "WIRELESS COMMUNICATIONS DEVICE WHILE DRIVING", 116, false),
    st("turn_signal", "316.155(1)", "FAILED TO SIGNAL A TURN OR LANE CHANGE", 166, false),
    st("headlights", "316.217(1)(a)", "NO HEADLAMPS BETWEEN SUNSET AND SUNRISE", 116, false),
    st("lane", "316.089(1)", "FAILED TO MAINTAIN A SINGLE LANE", 166, false),
    st("careless", "316.1925(1)", "CARELESS DRIVING", 166, false),
    st("no_insurance", "316.646(1)", "NO PROOF OF INSURANCE", 116, false),
    st("reckless", "316.192(1)(a)", "RECKLESS DRIVING", 0, true),
    st("no_license", "322.03(1)", "NO VALID DRIVER LICENSE", 0, true),
    st("suspended", "322.34(2)", "DRIVING WHILE LICENSE SUSPENDED", 0, true),
    st("fleeing", "316.1935(1)", "FLEEING OR ATTEMPTING TO ELUDE AN OFFICER", 0, true),
];

pub fn statute(key: &str) -> &'static Statute {
    STATUTES.iter().find(|s| s.key == key).unwrap_or(&STATUTES[0])
}

/// What's on the citation besides the person.
pub struct Ticket<'a> {
    pub statute: &'static Statute,
    /// Posted and clocked speed, for speeding.
    pub speeds: Option<(u32, u32)>,
    pub warning: bool,
    pub reference: String,
    pub today: Date,
    pub clock: (u32, u32),
    pub officer: &'a str,
    pub badge: &'a str,
    /// The officer's drawn signature (TenEight.exe), if there is one.
    pub officer_strokes: &'a [Vec<(f32, f32)>],
    pub vehicle: (&'a str, &'a str),
    pub location: &'a str,
}

impl Ticket<'_> {
    /// The amount due (0 for a court date or a warning).
    pub fn amount(&self) -> u32 {
        if self.warning || self.statute.court {
            return 0;
        }
        match self.speeds {
            Some((posted, clocked)) if self.statute.key == "speeding" => match clocked.saturating_sub(posted) {
                0..=9 => 129,
                10..=14 => 204,
                15..=19 => 254,
                20..=29 => 279,
                _ => 379,
            },
            _ => self.statute.fine,
        }
    }

    fn form(&self) -> (&'static str, &'static str, &'static str) {
        if self.warning {
            ("WRITTEN WARNING", "WW", "RECIPIENT COPY")
        } else {
            ("UNIFORM TRAFFIC CITATION", "TC", "VIOLATOR / DRIVER COPY")
        }
    }
}

// Colours: eSummons navy, ink, labels, box lines, paper.
const NAVY: [u8; 3] = [31, 58, 95];
const INK: [u8; 3] = [24, 26, 30];
const LABEL: [u8; 3] = [92, 98, 108];
const BOX: [u8; 3] = [150, 158, 168];
const PAPER: [u8; 3] = [251, 251, 248];
const WHITE: [u8; 3] = [255, 255, 255];
const PEN: [u8; 3] = [31, 37, 56];

const W: u32 = 660;
const M: f32 = 22.0;

/// The document, drawn.
pub fn draw(t: &Ticket<'_>, p: &Person) -> Image {
    let mut img = Image::new(W, 1500);
    rect(&mut img, 0.0, 0.0, W as f32, 1500.0, PAPER);
    let (title, code, copy) = t.form();
    let w = W as f32;
    let right = w - M;

    // The agency header.
    let mut s = Slot::text(w * 0.5, 26.0, 12.0, Style::Semibold);
    s.center = true;
    s.spacing = 0.3;
    card::print(&mut img, &s, "STATE OF LEONIDA", LABEL);
    let mut s = Slot::text(w * 0.5, 50.0, 22.0, Style::Bold);
    s.center = true;
    card::print(&mut img, &s, "VICE CITY POLICE DEPARTMENT", INK);
    let mut s = Slot::text(w * 0.5, 86.0, 28.0, Style::Bold);
    s.center = true;
    s.w = w - 2.0 * M;
    card::print(&mut img, &s, title, NAVY);
    let mut s = Slot::text(w * 0.5, 126.0, 11.0, Style::Regular);
    s.center = true;
    s.spacing = 0.15;
    card::print(&mut img, &s, &format!("FORM {code}  /  AGENCY VCPD  /  ESUMMONS"), LABEL);
    rect(&mut img, M, 150.0, w - 2.0 * M, 3.0, NAVY);
    rect(&mut img, M, 156.0, w - 2.0 * M, 1.0, NAVY);

    // Number, when, who wrote it.
    label(&mut img, M, 170.0, if t.warning { "WARNING NO." } else { "CITATION / COMPLAINT NO." });
    let mut s = Slot::text(M, 188.0, 22.0, Style::Bold);
    s.mono = true;
    s.w = 380.0;
    card::print(&mut img, &s, &t.reference, INK);
    label(&mut img, 420.0, 170.0, "ISSUED");
    value(&mut img, 420.0, 190.0, right - 420.0, 17.0, &issued(&t.today, t.clock));
    let y = 232.0;
    for (x, wd, l, v) in [
        (M, 300.0, "OFFICER", t.officer.to_ascii_uppercase()),
        (M + 300.0, 150.0, "BADGE", t.badge.to_string()),
        (M + 450.0, w - 2.0 * M - 450.0, "UNIT", "VCPD PATROL".to_string()),
    ] {
        label(&mut img, x, y, l);
        value(&mut img, x, y + 18.0, wd - 10.0, 15.0, &v);
    }

    // The driver.
    let mut y = bar(&mut img, 276.0, "DEFENDANT / DRIVER INFORMATION");
    let (street, city, state) = address(p);
    let sex = if p.male { "M" } else { "F" };
    y = row(&mut img, y, &[(0.40, "LAST NAME", p.last.to_string()), (0.34, "FIRST NAME", p.first.to_string()), (0.26, "DATE OF BIRTH", person::date(&p.born))]);
    y = row(&mut img, y, &[(0.50, "ADDRESS", street), (0.32, "CITY", city), (0.18, "STATE", state.to_string())]);
    let license_state = if p.out_of_state { "LS" } else { "LE" };
    let number = if p.out_of_state { person::liberty_number(p) } else { p.dln.clone() };
    y = row(&mut img, y, &[(0.42, "DRIVER LICENSE NO.", number), (0.13, "STATE", license_state.to_string()), (0.13, "CLASS", "D".to_string()), (0.12, "SEX", sex.to_string()), (0.20, "HEIGHT", person::height(p.height_in))]);

    // The vehicle.
    y = bar(&mut img, y + 10.0, "VEHICLE INFORMATION");
    let (make, model) = t.vehicle;
    let (year, plate) = plate(p);
    y = row(&mut img, y, &[(0.14, "YEAR", year.to_string()), (0.28, "MAKE", upper_or(make, "UNKNOWN")), (0.30, "MODEL", upper_or(model, "UNKNOWN")), (0.28, "PLATE / STATE", format!("{plate}  {license_state}"))]);

    // The offense.
    y = bar(&mut img, y + 10.0, "OFFENSE / COMPLAINT");
    let what = if t.warning { "WARNED FOR VIOLATING F.S." } else { "DID UNLAWFULLY VIOLATE F.S." };
    label(&mut img, M, y + 12.0, what);
    let mut s = Slot::text(M, y + 30.0, 24.0, Style::Bold);
    s.w = w - 2.0 * M;
    card::print(&mut img, &s, t.statute.code, NAVY);
    let mut s = Slot::text(M, y + 64.0, 16.0, Style::Bold);
    s.w = w - 2.0 * M;
    card::print(&mut img, &s, t.statute.title, INK);
    y += 94.0;
    if let Some((posted, clocked)) = t.speeds.filter(|_| t.statute.key == "speeding") {
        y = row(&mut img, y, &[(0.25, "POSTED LIMIT", format!("{posted} MPH")), (0.25, "CLOCKED SPEED", format!("{clocked} MPH")), (0.25, "MPH OVER", clocked.saturating_sub(posted).to_string()), (0.25, "MEASURED BY", "RADAR".to_string())]);
    }
    y = row(&mut img, y, &[(0.62, "LOCATION", t.location.to_string()), (0.38, "DATE / TIME", issued(&t.today, t.clock))]);

    // What happens now.
    y = bar(&mut img, y + 10.0, "COURT / DISPOSITION");
    let due = add_days(t.today, 30);
    let (headline, cells): (String, Vec<(f32, &str, String)>) = if t.warning {
        ("WRITTEN WARNING. NO FINE IS DUE.".to_string(), alloc::vec![(1.0, "DISPOSITION", "WARNING ISSUED".to_string())])
    } else if t.statute.court {
        (
            "CRIMINAL VIOLATION: MANDATORY COURT APPEARANCE.".to_string(),
            alloc::vec![(0.36, "APPEAR ON", format!("{} 9:00 AM", person::date(&due))), (0.64, "COURT", "VICE CITY COUNTY COURT".to_string())],
        )
    } else {
        (
            "CIVIL INFRACTION. PAY THE AMOUNT DUE OR ELECT A HEARING.".to_string(),
            alloc::vec![(0.30, "AMOUNT DUE", format!("${}.00", t.amount())), (0.30, "PAY / ELECT BY", person::date(&due)), (0.40, "COURT", "VICE CITY COUNTY COURT".to_string())],
        )
    };
    let mut s = Slot::text(M, y + 14.0, 14.0, Style::Bold);
    s.w = w - 2.0 * M;
    card::print(&mut img, &s, &headline, INK);
    y = row(&mut img, y + 38.0, &cells);

    // Both signatures.
    y = bar(&mut img, y + 10.0, "SIGNATURES");
    let half = (w - 2.0 * M) * 0.5;
    for (i, (l, who)) in [("OFFICER", t.officer), ("DEFENDANT / DRIVER", "")].iter().enumerate() {
        let x = M + half * i as f32;
        frame(&mut img, x, y, half - 8.0, 104.0, BOX);
        label(&mut img, x + 8.0, y + 8.0, l);
        let mut box_ = Slot::text(x + 14.0, y + 26.0, 60.0, Style::Sign);
        box_.w = half - 40.0;
        if i == 0 {
            if t.officer_strokes.is_empty() {
                card::print(&mut img, &box_, who, PEN);
            } else {
                crate::sign::drawn(&mut img, &box_, t.officer_strokes, PEN);
            }
        } else {
            card::print(&mut img, &box_, &person::signature(p), PEN);
        }
        rect(&mut img, x + 10.0, y + 88.0, half - 28.0, 1.0, BOX);
    }
    y += 116.0;
    let mut s = Slot::text(M, y + 4.0, 10.0, Style::Regular);
    s.w = w - 2.0 * M;
    let sworn = "I CERTIFY THE FACTS ABOVE ARE TRUE. SIGNING IS NOT AN ADMISSION OF GUILT.";
    card::print(&mut img, &s, sworn, LABEL);
    y += 24.0;

    // Barcode and the copy line.
    barcode(&mut img, M + 60.0, y + 6.0, w - 2.0 * M - 120.0, 54.0, &t.reference);
    let mut s = Slot::text(w * 0.5, y + 68.0, 11.0, Style::Regular);
    s.center = true;
    s.mono = true;
    card::print(&mut img, &s, &t.reference, INK);
    y += 92.0;
    rect(&mut img, M, y, w - 2.0 * M, 2.0, NAVY);
    let mut s = Slot::text(w * 0.5, y + 14.0, 16.0, Style::Bold);
    s.center = true;
    s.spacing = 0.1;
    card::print(&mut img, &s, copy, NAVY);
    let mut s = Slot::text(w * 0.5, y + 40.0, 10.0, Style::Regular);
    s.center = true;
    card::print(&mut img, &s, "ESUMMONS V0.4.6.1  /  WRITTEN WITH TENEIGHT", LABEL);
    let height = (y + 64.0) as u32;
    crop(&img, height)
}

/// "VCPD-2026-1204-0381".
pub fn reference(today: &Date, seq: u32) -> String {
    format!("VCPD-{}-{:02}{:02}-{:04}", today.year, today.month, today.day, seq % 10_000)
}

/// The eSummons `.ticket` file for it.
pub fn ticket_file(t: &Ticket<'_>, p: &Person) -> String {
    let (title, code, _) = t.form();
    let document = if t.warning { "Written Warning" } else { "Traffic Citation" };
    let stamp = format!("{}-{:02}-{:02}T{:02}:{:02}:00.000Z", t.today.year, t.today.month, t.today.day, t.clock.0, t.clock.1);
    let (street, city, state) = address(p);
    let (year, plate) = plate(p);
    let license_state = if p.out_of_state { "LS" } else { "LE" };
    let due = person::date(&add_days(t.today, 30));
    let mut data: Vec<(&str, String)> = alloc::vec![
        ("reference", t.reference.clone()),
        ("formCode", code.to_string()),
        ("dateTime", issued_long(&t.today, t.clock)),
        ("agency", "Vice City Police Department".to_string()),
        ("agencyCode", "VCPD".to_string()),
        ("agencyCity", "Vice City".to_string()),
        ("officer", t.officer.to_string()),
        ("badge", t.badge.to_string()),
        ("unit", "VCPD Patrol".to_string()),
        ("lastName", p.last.to_string()),
        ("firstName", p.first.to_string()),
        ("dob", person::date(&p.born)),
        ("address", street),
        ("addressCity", city),
        ("addressState", state.to_string()),
        ("licenseNo", if p.out_of_state { person::liberty_number(p) } else { p.dln.clone() }),
        ("licenseState", license_state.to_string()),
        ("heightFt", (p.height_in / 12).to_string()),
        ("heightIn", (p.height_in % 12).to_string()),
        ("vehicleYear", year.to_string()),
        ("vehicleMake", upper_or(t.vehicle.0, "")),
        ("vehicleModel", upper_or(t.vehicle.1, "")),
        ("plate", plate),
        ("plateState", license_state.to_string()),
        ("lawCode", format!("F.S. {}", t.statute.code)),
        ("lawDescription", t.statute.title.to_string()),
        ("violationType", if t.warning { "Warning".to_string() } else if t.statute.court { "Criminal".to_string() } else { "Civil Infraction".to_string() }),
        ("location", t.location.to_string()),
        ("disposition", if t.warning { "Written Warning".to_string() } else if t.statute.court { "Court Required".to_string() } else { "Payable".to_string() }),
        ("amount", if t.amount() > 0 { format!("{}.00", t.amount()) } else { String::new() }),
        ("appearanceDate", if t.warning { String::new() } else { due }),
        ("courtReference", "Vice City County Court".to_string()),
        ("speedApplicable", if t.speeds.is_some() && t.statute.key == "speeding" { "true".to_string() } else { "false".to_string() }),
    ];
    if let Some((posted, clocked)) = t.speeds.filter(|_| t.statute.key == "speeding") {
        data.push(("postedSpeed", posted.to_string()));
        data.push(("observedSpeed", clocked.to_string()));
        data.push(("speedOver", clocked.saturating_sub(posted).to_string()));
        data.push(("speedDevice", "Radar".to_string()));
    }
    let data_json = {
        let mut o = String::from("{");
        for (i, (k, v)) in data.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            o.push_str(&format!("\n      {}: {}", json(k), json(v)));
        }
        o.push_str("\n    }");
        o
    };
    let violation = format!(
        "[{{ \"id\": \"V1\", \"code\": {}, \"description\": {}, \"type\": {}, \"status\": \"Added\" }}]",
        json(&format!("F.S. {}", t.statute.code)),
        json(t.statute.title),
        json(if t.warning { "Warning" } else { "Citation" })
    );
    let payload = format!(
        "{{\n  \"format\": \"ESUMMONS-TICKET\",\n  \"schemaVersion\": 2,\n  \"formatVersion\": 2,\n  \"application\": \"eSummons\",\n  \
         \"appVersion\": \"0.4.6.1\",\n  \"applicationVersion\": \"v0.4.6.1\",\n  \"writtenBy\": \"TenEight\",\n  \"title\": {},\n  \
         \"citationNumber\": {},\n  \"created\": {stamp:?},\n  \"modified\": {stamp:?},\n  \"exportedAt\": {stamp:?},\n  \
         \"agency\": {{ \"name\": \"Vice City Police Department\", \"code\": \"VCPD\" }},\n  \"ticketData\": {data_json},\n  \
         \"violations\": {violation},\n  \"signatures\": [],\n  \"evidenceReferences\": [],\n  \"simulation\": true,\n  \
         \"notice\": \"Fictional training simulation written in GTA VI by TenEight. Not an official citation, summons or court record.\",\n  \
         \"document\": {{\n    \"documentType\": {},\n    \"status\": \"Submitted\",\n    \"id\": {},\n    \"reference\": {},\n    \"data\": {data_json}\n  }}\n}}",
        json(title),
        json(&t.reference),
        json(document),
        json(&t.reference),
        json(&t.reference),
    );
    format!("ESUMMONS-TICKET\nVERSION=1\nCONTENT-TYPE=application/json\nENCODING=utf-8\n\n{payload}\n")
}

/// A JSON string.
fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Street, city and state as the citation prints them.
fn address(p: &Person) -> (String, String, &'static str) {
    if p.out_of_state {
        (p.street.clone(), p.postcode.clone(), "LIBERTY STATE")
    } else {
        (p.street.clone(), p.town.to_string(), "LEONIDA")
    }
}

/// The year of their car and its plate, made up from who they are.
fn plate(p: &Person) -> (u32, String) {
    let mut h = 0xCBF2_9CE4_8422_2325u64;
    for b in p.dln.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3);
    }
    let year = 2008 + (h % 19) as u32;
    let l = |n: u64| (b'A' + (n % 26) as u8) as char;
    let d = |n: u64| (b'0' + (n % 10) as u8) as char;
    let plate = format!("{}{}{} {}{}{}", l(h >> 8), l(h >> 16), l(h >> 24), d(h >> 32), d(h >> 40), l(h >> 48));
    (year, plate)
}

fn upper_or(s: &str, or: &str) -> String {
    if s.trim().is_empty() { or.to_string() } else { s.trim().to_ascii_uppercase() }
}

/// "12/04/2026 10:47 PM".
fn issued(d: &Date, (h, m): (u32, u32)) -> String {
    let (h12, ampm) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{} {h12}:{m:02} {ampm}", person::date(d))
}

/// eSummons' own way: "12/04/2026, 10:47:00 PM".
fn issued_long(d: &Date, (h, m): (u32, u32)) -> String {
    let short = issued(d, (h, m));
    let (date, time) = short.split_once(' ').unwrap_or((&short, ""));
    let (hm, ampm) = time.split_once(' ').unwrap_or((time, ""));
    format!("{date}, {hm}:00 {ampm}")
}

/// `d` plus `n` days.
pub fn add_days(mut d: Date, mut n: u32) -> Date {
    let len = |m: u32, y: u32| match m {
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    while n > 0 {
        let left = len(d.month, d.year) - d.day;
        if n <= left {
            d.day += n;
            break;
        }
        n -= left + 1;
        d.day = 1;
        d.month += 1;
        if d.month > 12 {
            d.month = 1;
            d.year += 1;
        }
    }
    d
}

// --- Drawing --------------------------------------------------------------------------------

fn rect(img: &mut Image, x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3]) {
    let (x0, y0) = (x.max(0.0) as u32, y.max(0.0) as u32);
    let (x1, y1) = (((x + w) as u32).min(img.width), ((y + h) as u32).min(img.height));
    for py in y0..y1 {
        for px in x0..x1 {
            let o = ((py * img.width + px) * 4) as usize;
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = 255;
        }
    }
}

fn frame(img: &mut Image, x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3]) {
    rect(img, x, y, w, 1.5, rgb);
    rect(img, x, y + h - 1.5, w, 1.5, rgb);
    rect(img, x, y, 1.5, h, rgb);
    rect(img, x + w - 1.5, y, 1.5, h, rgb);
}

fn label(img: &mut Image, x: f32, y: f32, text: &str) {
    let mut s = Slot::text(x, y, 9.5, Style::Semibold);
    s.spacing = 0.12;
    card::print(img, &s, text, LABEL);
}

fn value(img: &mut Image, x: f32, y: f32, w: f32, h: f32, text: &str) {
    let mut s = Slot::text(x, y, h, Style::Bold);
    s.w = w;
    card::print(img, &s, text, INK);
}

/// A navy section bar across the page; returns where the section's first row goes.
fn bar(img: &mut Image, y: f32, title: &str) -> f32 {
    rect(img, M, y, W as f32 - 2.0 * M, 28.0, NAVY);
    let mut s = Slot::text(M + 12.0, y + 9.0, 11.0, Style::Bold);
    s.spacing = 0.14;
    card::print(img, &s, title, WHITE);
    y + 34.0
}

/// A row of boxed fields, `(share of the width, label, value)`; returns the next row's top.
fn row(img: &mut Image, y: f32, cells: &[(f32, &str, String)]) -> f32 {
    let total = W as f32 - 2.0 * M;
    let mut x = M;
    for (share, l, v) in cells {
        let w = total * share;
        frame(img, x, y, w - 4.0, 50.0, BOX);
        label(img, x + 8.0, y + 8.0, l);
        value(img, x + 8.0, y + 26.0, w - 20.0, 15.0, v);
        x += w;
    }
    y + 56.0
}

/// Bars for `text`: each character a run of wide and narrow bars and gaps, fitted to `w`.
fn barcode(img: &mut Image, x: f32, y: f32, w: f32, h: f32, text: &str) {
    let mut runs: Vec<u8> = Vec::new();
    let quiet = |runs: &mut Vec<u8>| runs.extend_from_slice(&[1, 2, 1, 1, 2, 1, 2, 1, 1]);
    quiet(&mut runs);
    for (i, b) in text.bytes().enumerate() {
        let mut v = u32::from(b).wrapping_mul(2_654_435_761) ^ (i as u32 * 40_503);
        for _ in 0..9 {
            runs.push(if v & 1 == 1 { 3 } else { 1 });
            v >>= 3;
        }
        runs.push(1);
    }
    quiet(&mut runs);
    let units: u32 = runs.iter().map(|&r| u32::from(r)).sum();
    let unit = w / units as f32;
    let mut at = x;
    for (i, &r) in runs.iter().enumerate() {
        let rw = r as f32 * unit;
        if i % 2 == 0 {
            rect(img, at, y, rw.max(1.0), h, INK);
        }
        at += rw;
    }
}

/// The top `height` rows of `img`.
fn crop(img: &Image, height: u32) -> Image {
    let height = height.min(img.height);
    let mut out = Image::new(img.width, height);
    let n = (img.width * height * 4) as usize;
    out.rgba.copy_from_slice(&img.rgba[..n]);
    out
}
