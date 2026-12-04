//! A made-up identity for a stranger, the same every time for the same person.
//!
//! Formats follow the game's own licenses: DLN `GHY-023-11-346-0`, dates `05/01/1996`, height
//! `6'-3"`, DD `B4600437780013`, address as town and state on two lines.

use alloc::format;
use alloc::string::String;

use zrox::Date;

/// What the license says and whether it still holds.
pub struct Person {
    pub first: &'static str,
    pub last: &'static str,
    pub male: bool,
    pub town: &'static str,
    pub born: Date,
    pub issued: Date,
    pub expires: Date,
    pub height_in: u32,
    pub dln: String,
    pub dd: String,
    pub restriction: &'static str,
    pub status: Status,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Valid,
    Expired,
    Suspended,
}

const MEN: &[&str] = &[
    "MARCUS", "DEREK", "ANTHONY", "CARLOS", "BRANDON", "TYLER", "KEVIN", "LUIS", "JAMAL", "RICKY", "DANIEL", "TRAVIS",
    "OSCAR", "BRIAN", "DWAYNE", "EDDIE", "MANNY", "COREY", "VICTOR", "GREG", "JORGE", "SHAWN", "TERRELL", "KYLE",
    "HECTOR", "RAY", "MALIK", "CODY", "FRANK", "ANDRE",
];
const WOMEN: &[&str] = &[
    "MARIA", "JESSICA", "TANYA", "ASHLEY", "CARMEN", "BRITTANY", "KEISHA", "DIANA", "SOPHIA", "AMBER", "YOLANDA",
    "CRYSTAL", "VANESSA", "NICOLE", "ROSA", "TIFFANY", "MONICA", "LATOYA", "DESTINY", "GINA", "ELENA", "SHANNON",
    "ALEXIS", "TASHA", "JADE", "LUCY", "RENEE", "DANA", "MELISSA", "IVY",
];
const LAST: &[&str] = &[
    "RAMIREZ", "JOHNSON", "WALKER", "ALVAREZ", "THOMPSON", "BROOKS", "DELGADO", "MILLER", "HAYES", "PRICE", "MORALES",
    "COLEMAN", "REYES", "BAKER", "WASHINGTON", "CRUZ", "FLETCHER", "SANTOS", "GRAVES", "WATKINS", "MENDOZA", "PARKER",
    "VEGA", "DIXON", "HOLLOWAY", "ORTIZ", "BENNETT", "JENKINS", "PADILLA", "MCCOY", "TURNER", "RIVERA", "COLLINS",
    "NAVARRO", "GARRETT", "SIMMONS", "FUENTES", "BOYD", "HARMON", "CASTILLO",
];
/// Towns of Leonida, as the license prints them.
const TOWNS: &[&str] = &["VICE CITY", "VICE CITY", "VICE CITY", "PORT GELLHORN", "KEY LENTO", "AMBROSIA", "GRASSRIVERS", "MOUNT KALAGA"];

/// A small seeded generator (xorshift).
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn upto(&mut self, n: u64) -> u64 {
        self.roll() % n
    }
    fn pick<T: Copy>(&mut self, list: &[T]) -> T {
        list[self.upto(list.len() as u64) as usize]
    }
    fn letter(&mut self) -> char {
        (b'A' + self.upto(26) as u8) as char
    }
    fn digit(&mut self) -> char {
        (b'0' + self.upto(10) as u8) as char
    }
    fn chance(&mut self, percent: u64) -> bool {
        self.upto(100) < percent
    }
}

fn day_in(d: &mut Dice, month: u32) -> u32 {
    1 + d.upto(if month == 2 { 28 } else { 30 }) as u32
}

/// The identity for `seed` (the same seed always gives the same person). `today` decides expiry;
/// `suspended` is the chance in percent that the license is suspended.
pub fn make(seed: u64, today: Date, suspended: u64) -> Person {
    let mut d = Dice(seed | 1);
    for _ in 0..4 {
        d.roll();
    }
    let male = d.chance(55);
    let first = if male { d.pick(MEN) } else { d.pick(WOMEN) };
    let last = d.pick(LAST);
    let town = d.pick(TOWNS);

    let age = 18 + d.upto(55) as u32;
    let bm = 1 + d.upto(12) as u32;
    let born = Date { month: bm, day: day_in(&mut d, bm), year: today.year.saturating_sub(age) };
    // Licenses run eight years here; issued up to ten years back, so some have run out.
    let back = d.upto(10) as u32;
    let im = 1 + d.upto(12) as u32;
    let issued = Date { month: im, day: day_in(&mut d, im), year: today.year.saturating_sub(back).max(born.year + 16) };
    let expires = Date { month: born.month, day: born.day, year: issued.year + 8 };

    let height_in = if male { 64 + d.upto(12) as u32 } else { 59 + d.upto(11) as u32 };
    let dln = format!(
        "{}{}{}-{}{}{}-{}{}-{}{}{}-{}",
        d.letter(), d.letter(), d.letter(), d.digit(), d.digit(), d.digit(), d.digit(), d.digit(),
        d.digit(), d.digit(), d.digit(), d.digit()
    );
    let mut dd = String::new();
    dd.push(d.letter());
    for _ in 0..13 {
        dd.push(d.digit());
    }
    let restriction = if d.chance(12) { "B" } else { "NONE" };

    let expired = (expires.year, expires.month, expires.day) < (today.year, today.month, today.day);
    let status = if d.chance(suspended) {
        Status::Suspended
    } else if expired {
        Status::Expired
    } else {
        Status::Valid
    };
    Person { first, last, male, town, born, issued, expires, height_in, dln, dd, restriction, status }
}

pub fn date(d: &Date) -> String {
    format!("{:02}/{:02}/{}", d.month, d.day, d.year)
}

pub fn height(inches: u32) -> String {
    format!("{}'-{}\"", inches / 12, inches % 12)
}

/// How a person signs: "M Ramirez".
pub fn signature(p: &Person) -> String {
    let mut last = String::new();
    for (i, c) in p.last.chars().enumerate() {
        last.push(if i == 0 { c } else { c.to_ascii_lowercase() });
    }
    format!("{} {}", p.first.chars().next().unwrap_or('X'), last)
}
