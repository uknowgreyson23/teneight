//! A made-up identity for a stranger, the same every time for the same person.
//!
//! Formats follow the game's own licenses: DLN `GHY-023-11-346-0`, dates `05/01/1996`, height
//! `6'-3"`, DD `B4600437780013`, address as town and state on two lines.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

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
    /// Visiting from Liberty State: carries that license instead.
    pub out_of_state: bool,
    /// Liberty State address: "133 MOOREHEAD" and "LC 89A88".
    pub street: String,
    pub postcode: String,
    pub eyes: &'static str,
    pub weight: u32,
    /// What the warrant is for, and which court issued it.
    pub warrant: Option<(&'static str, &'static str)>,
    /// Past convictions and their year, oldest first.
    pub priors: Vec<(&'static str, u32)>,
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
/// `rates` how often a license is suspended, from out of state, or there's a warrant.
pub fn make(seed: u64, today: Date, rates: &Rates) -> Person {
    let suspended = rates.suspended;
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

    // Rolled after the rest, so everyone keeps the name and license they had before these.
    let out_of_state = d.chance(rates.out_of_state);
    let street = format!("{} {}", 2 + d.upto(980), d.pick(LIBERTY_STREETS));
    let postcode = format!("LC {}{}{}{}{}", d.digit(), d.digit(), d.letter(), d.digit(), d.digit());
    let eyes = d.pick(EYES);
    let weight = if male { 140 + d.upto(90) as u32 } else { 105 + d.upto(75) as u32 };
    let warrant = d.chance(rates.warrant).then(|| (d.pick(WARRANTS), d.pick(COURTS)));
    let mut priors = Vec::new();
    let n = match d.upto(100) {
        0..=64 => 0,
        65..=84 => 1,
        85..=94 => 2,
        _ => 3,
    };
    for _ in 0..n {
        let year = today.year.saturating_sub(1 + d.upto(12) as u32).max(born.year + 18);
        priors.push((d.pick(PRIORS), year));
    }
    priors.sort_by_key(|p| p.1);
    Person {
        first,
        last,
        male,
        town,
        born,
        issued,
        expires,
        height_in,
        dln,
        dd,
        restriction,
        status,
        out_of_state,
        street,
        postcode,
        eyes,
        weight,
        warrant,
        priors,
    }
}

/// How often the rarer things come up, in percent.
pub struct Rates {
    pub suspended: u64,
    pub out_of_state: u64,
    pub warrant: u64,
}

const LIBERTY_STREETS: &[&str] = &[
    "MOOREHEAD", "SCHOTTLER AVE", "BOHAN AVE", "ALGONQUIN BLVD", "DUKES BAY RD", "HOVE BEACH ST", "FRANKFORT AVE",
    "ASPDIN AVE", "OAK ST", "MAPLE AVE", "UNION DR", "COLUMBUS AVE", "WALNUT WAY", "SILICON ST", "HUNTINGTON ST",
];
const EYES: &[&str] = &["BROWN", "BROWN", "BROWN", "HAZEL", "BLUE", "GREEN", "BLACK", "GRAY"];
const WARRANTS: &[&str] = &[
    "FAILURE TO APPEAR", "FAILURE TO APPEAR", "PROBATION VIOLATION", "UNPAID CITATIONS", "PETTY THEFT", "BATTERY",
    "DUI", "POSSESSION", "TRESPASSING", "GRAND THEFT AUTO",
];
const COURTS: &[&str] = &["VICE CITY MUNICIPAL", "LEONIDA CIRCUIT", "GRASSRIVERS COUNTY", "PORT GELLHORN COUNTY"];
const PRIORS: &[&str] = &[
    "SPEEDING", "SPEEDING", "RECKLESS DRIVING", "DUI", "PETTY THEFT", "DISORDERLY CONDUCT", "POSSESSION",
    "SHOPLIFTING", "TRESPASSING", "VANDALISM", "BATTERY", "NO INSURANCE",
];

/// Liberty State prints the birthday month first and the other dates day first (as on Lucia's).
pub fn liberty_date(d: &Date, day_first: bool) -> String {
    if day_first {
        format!("{:02}-{:02}-{}", d.day, d.month, d.year)
    } else {
        format!("{:02}-{:02}-{}", d.month, d.day, d.year)
    }
}

pub fn date(d: &Date) -> String {
    format!("{:02}/{:02}/{}", d.month, d.day, d.year)
}

pub fn height(inches: u32) -> String {
    format!("{}'-{}\"", inches / 12, inches % 12)
}

/// "RAMIREZ" as "Ramirez".
pub fn title_case(s: &str) -> String {
    s.chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() }).collect()
}

/// How a person signs: some write the whole name ("Marcus Ramirez"), some only the initial and
/// surname ("M Ramirez").
pub fn signature(p: &Person) -> String {
    let last = title_case(p.last);
    if p.dd.bytes().last().is_some_and(|b| b % 3 == 0) {
        format!("{} {last}", title_case(p.first))
    } else {
        format!("{} {last}", p.first.chars().next().unwrap_or('X'))
    }
}

/// What goes in `key` on a license (Leonida and Liberty State layouts both: their keys differ).
pub fn field(p: &Person, key: &str) -> Option<String> {
    let sex = if p.male { "M" } else { "F" };
    Some(match key {
        "dln" => p.dln.clone(),
        "surname" => p.last.to_string(),
        "forename" => p.first.to_string(),
        "address1" => format!("{},", p.town),
        "address2" => "LEONIDA".to_string(),
        "dob" => date(&p.born),
        "exp" => date(&p.expires),
        "iss" => date(&p.issued),
        "rest" => p.restriction.to_string(),
        "end" => "NONE".to_string(),
        "sex" => sex.to_string(),
        "hgt" => height(p.height_in),
        "dd" => p.dd.clone(),
        "class" => "D".to_string(),
        "sign" => signature(p),
        "lib_class" => "CLASS: D".to_string(),
        "lib_name" => format!("{} {}", p.first, p.last),
        "lib_street" => p.street.clone(),
        "lib_city" => p.postcode.clone(),
        "lib_dob" => format!("DOB: {}", liberty_date(&p.born, false)),
        "lib_sex" => format!("SEX: {sex}"),
        "lib_eyes" => format!("EYES:{}", p.eyes),
        "lib_hgt" => format!("HT: {}", height(p.height_in)),
        "lib_wgt" => format!("WT:   {}", p.weight),
        "lib_issued" => format!(
            "ISSUE: {}  EXPIRES: {}",
            liberty_date(&p.issued, true),
            liberty_date(&p.expires, true)
        ),
        // The back of the Liberty State card: its two machine-readable lines and two numbers.
        "back_mrz1" => mrz(&liberty_number(p)),
        "back_mrz2" => mrz(&format!("DMV<<{}<<{}", p.first, p.last)),
        "back_no1" => p.dd.chars().filter(char::is_ascii_digit).collect(),
        "back_no2" => liberty_number(p),
        _ => return None,
    })
}

/// The Liberty State license number: "LS" and the letters and digits of their number.
pub fn liberty_number(p: &Person) -> String {
    let mut s = String::from("LS");
    s.extend(p.dln.chars().filter(char::is_ascii_alphanumeric));
    s
}

/// A machine-readable line: `s` (spaces as `<`) filled out with `<` to 37 characters.
fn mrz(s: &str) -> String {
    let mut line: String = s.chars().map(|c| if c == ' ' { '<' } else { c }).take(37).collect();
    while line.len() < 37 {
        line.push('<');
    }
    line
}
