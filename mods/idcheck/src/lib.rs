//! TenEight.IdCheck: ask for ID, and show your own.
//!
//! On duty, press I (rebind as `keys.ask_for_id`) next to someone: their driver license comes up
//! on the right of the screen, held a little crooked the way people hand them over, with the
//! record check from the car's computer under it. Hold I and the card turns over to its back;
//! let go and it turns back. Tap I to put it away. Most people carry a Leonida license; now and
//! then someone is visiting from Liberty State and has theirs instead.
//!
//! Shift+I (`keys.show_badge`) shows your own VCPD ID card in the same spot, and turns over the
//! same way.
//!
//! The cards are pictures in the ten_eight folder (`ids\*.bmp`), each with a layout file next to it
//! (`ids\*.toml`) that says where each value is printed, and a back (`*_back.bmp`, `.toml`).
//! Make-IdCard.ps1 makes them from the game's own textures. Any 24/32-bit BMP works with a layout
//! of your own; see `[mod]` in TenEight.IdCheck.toml.
//!
//! Who they are is made up from the person, so asking the same person twice gives the same card.
//! Other mods hear `teneight.id_checked` (name, status, warrant) after each check.

#![no_std]

extern crate alloc;

mod card;
#[path = "../../shared/today.rs"]
mod today;
#[path = "../../shared/game_commands.rs"]
mod game_commands;
mod citation;
mod font;
mod math;
mod panel;
mod person;
mod present;
mod sign;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::textures::{hash, ImageRect, RuntimeTexture};
use zrox::{Args, Chord, Flow, Game, Key, Mod, Result, TaskId};

use card::{Image, Slot, Style};
use person::Status;

zrox::register!(register);

/// Screen ids of the card and the record panel (Z-ROX's UI, 1920 x 1080 units).
const CARD_ID: u32 = 0xB3_051D;
const PANEL_ID: u32 = 0xB3_051E;

/// Room between the card and the panel, and from the card to the right edge (screen units).
const GAP: f32 = 24.0;
const EDGE: f32 = 60.0;

/// A press shorter than this puts the card away; holding longer turns it over (ms).
const HOLD_MS: u64 = 280;
/// Holding the key that brought the card up this long turns it over too (ms).
const OPEN_HOLD_MS: u64 = 650;
/// How long turning the card over takes (ms), and how often the card is looked after.
const FLIP_MS: u64 = 300;
const TICK_MS: u64 = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Leonida = 0,
    Liberty = 1,
    Officer = 2,
}

struct Config {
    /// Card picture and layout file for each kind, in `Kind` order.
    files: [(String, String); 3],
    ink: [u8; 3],
    pen: [u8; 3],
    seconds: u64,
    reach: f32,
    width: f32,
    rates: person::Rates,
    need_duty: bool,
    record_check: bool,
    tilt: f32,
    shadow: bool,
    officer_name: Option<String>,
    officer_rank: String,
    badge_number: Option<String>,
    /// The key held to turn the card over (Windows key code).
    flip_key: u8,
}

type Template = (Image, Vec<(String, Slot)>);

/// A card picture: not looked for yet, not there, or read.
enum Loaded {
    NotYet,
    Missing,
    Ready(Template),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Showing {
    Id,
    Badge,
    /// A citation or written warning (TenEight.Traffic asks for one).
    Citation,
}

/// One side of the card on screen: its texture and where it goes.
#[derive(Clone, Copy)]
struct Face {
    tex: RuntimeTexture,
    hash: u32,
    at: ImageRect,
}

/// What's on screen, if anything.
#[derive(Default)]
struct Shown {
    what: Option<Showing>,
    textures: Vec<RuntimeTexture>,
    front: Option<Face>,
    back: Option<Face>,
    /// The pictures are ready and on screen.
    up: bool,
    on_back: bool,
    /// Turning over: when it started and whether to the back.
    flip: Option<(u64, bool)>,
    /// The key went down again while the card was up: a tap puts it away, a hold turns it over.
    tap_at: Option<u64>,
    /// The key that brought the card up, still down since then.
    held_since: Option<u64>,
    /// Turned over and held there.
    holding: bool,
    hide_at: u64,
    watch: Option<TaskId>,
    /// Goes up every time something is shown or put away, so late callbacks know they're stale.
    serial: u32,
}

struct State {
    templates: [Loaded; 3],
    backs: [Loaded; 3],
    shown: Shown,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Ask for ID: shows the person's driver license and record");

    let text = |m: &Mod, key: &str| m.setting(key).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let file = |m: &Mod, key: &str, default: &str| text(m, key).unwrap_or_else(|| default.to_string());
    let flip_key = m.setting("flip_key").and_then(|k| k.trim().parse::<Chord>().ok()).map_or(Key::I, |c| c.key);
    let cfg = Rc::new(Config {
        files: [
            (file(m, "card", "ids/leonida_license.bmp"), file(m, "layout", "ids/leonida_license.toml")),
            (file(m, "liberty_card", "ids/liberty_license.bmp"), file(m, "liberty_layout", "ids/liberty_license.toml")),
            (file(m, "officer_card", "ids/vcpd_id.bmp"), file(m, "officer_layout", "ids/vcpd_id.toml")),
        ],
        ink: m.setting("ink").and_then(card::parse_rgb).unwrap_or([42, 42, 46]),
        pen: m.setting("pen").and_then(card::parse_rgb).unwrap_or([31, 37, 56]),
        seconds: m.setting_u64("show_seconds").map_or(10, |s| s.clamp(2, 60)),
        reach: m.setting_u64("reach_m").map_or(4.0, |r| r.clamp(1, 15) as f32),
        width: m.setting_u64("card_width").map_or(640.0, |w| w.clamp(200, 1600) as f32),
        rates: person::Rates {
            suspended: m.setting_u64("suspended_percent").map_or(6, |p| p.min(100)),
            out_of_state: m.setting_u64("out_of_state_percent").map_or(12, |p| p.min(100)),
            warrant: m.setting_u64("warrant_percent").map_or(6, |p| p.min(100)),
        },
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        record_check: m.setting_bool("record_check").unwrap_or(true),
        tilt: m
            .setting("tilt")
            .and_then(|v| v.trim().parse::<f32>().ok())
            .filter(|t| t.is_finite())
            .map_or(2.0, |t| t.clamp(-15.0, 15.0)),
        shadow: m.setting_bool("shadow").unwrap_or(true),
        officer_name: text(m, "officer_name"),
        officer_rank: text(m, "officer_rank").unwrap_or_else(|| "Police Officer".to_string()),
        badge_number: text(m, "badge_number"),
        flip_key: flip_key.vk(),
    });
    let state = Rc::new(RefCell::new(State {
        templates: [Loaded::NotYet, Loaded::NotYet, Loaded::NotYet],
        backs: [Loaded::NotYet, Loaded::NotYet, Loaded::NotYet],
        shown: Shown::default(),
    }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("ask_for_id", Key::I, move |g| ask(g, &c, &s));
    let (c, s) = (cfg.clone(), state.clone());
    m.action("show_badge", Chord::new(Key::I).shift(), move |g| badge(g, &c, &s));

    let (c, s) = (cfg.clone(), state.clone());
    m.export(
        "write_citation",
        "(model, slot, offense, posted mph, clocked mph, make, model name, location, warning) -> citation number, amount, statute",
        move |g, a| write_citation(g, &c, &s, a),
    );

    let c = cfg.clone();
    m.export("officer", "-> your name and badge number (TenEight.exe's, or made up and kept)", move |g, _| {
        let (name, badge) = officer(g, &c);
        Ok(Args::new().with(name.as_str()).with(badge.as_str()))
    });

    let s = state.clone();
    m.on_unload(move |g| {
        hide(g, &mut s.borrow_mut().shown);
        Ok(())
    });
}

/// The key pressed again while a card is up. True when it was `what`: the press is dealt with
/// (a tap puts it away, a hold turns it over; see `tick`). Anything else on screen goes.
fn pressed_again(g: &Game<'_>, state: &Rc<RefCell<State>>, what: Showing) -> bool {
    let mut st = state.borrow_mut();
    match st.shown.what {
        Some(w) if w == what => {
            if st.shown.up {
                st.shown.tap_at = Some(g.now_ms());
            } else {
                hide(g, &mut st.shown);
            }
            true
        }
        Some(_) => {
            hide(g, &mut st.shown);
            false
        }
        None => false,
    }
}

fn ask(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if pressed_again(g, state, Showing::Id) {
        return Ok(());
    }
    let pressed = g.now_ms();
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;
    let here = me.position()?;
    let Some(them) = g
        .peds_near(here, cfg.reach)
        .into_iter()
        .find(|p| p.is_alive() && p.health().map_or(false, |h| h > 0) && game_commands::is_human(g, p))
    else {
        return g.notify("Nobody close enough to ask.");
    };

    let model = them.model().map_or(0, |m| m.hash());
    let seed = seed_of(model, them.slot());
    let today = today::today(g);
    let mut who = person::make(seed, today, &cfg.rates);

    let (card, back) = {
        let mut st = state.borrow_mut();
        // Without the Liberty State card they're a local after all.
        if who.out_of_state && template(g, cfg, &mut st, Kind::Liberty, false).is_none() {
            who.out_of_state = false;
        }
        let kind = if who.out_of_state { Kind::Liberty } else { Kind::Leonida };
        let card = match template(g, cfg, &mut st, kind, false) {
            Some(t) => fill(t, cfg, |key| person::field(&who, key)),
            None => return g.notify("No ID card picture: see README.txt in mods\\ten_eight (ids folder)."),
        };
        let back = template(g, cfg, &mut st, kind, true).map(|t| fill(t, cfg, |key| person::field(&who, key)));
        (card, back)
    };
    let record = cfg.record_check.then(|| panel::record(&who, today, g.clock()));
    let turns = back.is_some();
    show(g, cfg, state, Showing::Id, &card, back.as_ref(), record, pressed)?;

    let status = match who.status {
        Status::Valid => "valid",
        Status::Expired => "EXPIRED",
        Status::Suspended => "SUSPENDED",
    };
    let full = format!("{} {}", person::title_case(who.first), person::title_case(who.last));
    let from = if who.out_of_state { "Liberty State license" } else { "License" };
    let mut help = format!("{full}. {from} {status}.");
    if let Some((what, _)) = who.warrant {
        help.push_str(&format!(" Active warrant: {}.", what.to_ascii_lowercase()));
    }
    if turns {
        help.push_str(" Hold I to turn it over.");
    }
    g.help_text(&help, (cfg.seconds * 1000) as u32)?;
    let warrant = who.warrant.map_or("", |w| w.0);
    zrox::log!("ID: {full}, born {}, DLN {}, {status} {warrant}", person::date(&who.born), who.dln);
    g.emit("teneight.id_checked", Args::new().with(full.as_str()).with(status).with(warrant))?;
    Ok(())
}

/// Who someone is, from their model and pool slot: the same person every time they're asked.
fn seed_of(model: u64, slot: u32) -> u64 {
    model ^ (u64::from(slot) << 17) ^ 0x9E37_79B9_7F4A_7C15
}

/// A citation (or written warning) for the driver TenEight.Traffic stopped: shown like the ID
/// card, and saved as an eSummons ticket in `citations\`.
fn write_citation(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>, a: &Args) -> Result<Args> {
    let model = a.int(0).unwrap_or(0) as u64;
    let slot = a.int(1).unwrap_or(0) as u32;
    let statute = citation::statute(a.str(2).unwrap_or("speeding"));
    let speeds = match (a.int(3), a.int(4)) {
        (Some(p), Some(c)) if p > 0 && c > 0 => Some((p as u32, c as u32)),
        _ => None,
    };
    let (make, model_name) = (a.str(5).unwrap_or(""), a.str(6).unwrap_or(""));
    let location = a.str(7).unwrap_or("VICE CITY").to_string();
    let warning = a.bool(8).unwrap_or(false);

    let today = today::today(g);
    let who = person::make(seed_of(model, slot), today, &cfg.rates);
    let (officer, badge) = officer(g, cfg);
    let strokes = g.read_mod_text("signature.txt").map(|t| sign::parse(&t)).unwrap_or_default();
    let store = g.store();
    let seq = store.get_i64("citation_seq").unwrap_or(0) as u32 + 1;
    let _ = store.set("citation_seq", seq);
    let ticket = citation::Ticket {
        statute,
        speeds,
        warning,
        reference: citation::reference(&today, seq),
        today,
        clock: g.clock(),
        officer: &officer,
        badge: &badge,
        officer_strokes: &strokes,
        vehicle: (make, model_name),
        location: &location,
    };
    let img = citation::draw(&ticket, &who);
    let file = format!("citations/{}.ticket", ticket.reference);
    if let Err(e) = g.write_mod_file(&file, citation::ticket_file(&ticket, &who).as_bytes()) {
        zrox::log!("citation: couldn't save {file}: {e:?}");
    }
    zrox::log!("citation {}: F.S. {} {}, ${}", ticket.reference, statute.code, statute.title, ticket.amount());
    if state.borrow().shown.what.is_some() {
        hide(g, &mut state.borrow_mut().shown);
    }
    show(g, cfg, state, Showing::Citation, &img, None, None, g.now_ms())?;
    Ok(Args::new()
        .with(ticket.reference.as_str())
        .with(i64::from(ticket.amount()))
        .with(format!("F.S. {}", statute.code).as_str())
        .with(statute.title))
}

/// Your own VCPD ID card.
fn badge(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if pressed_again(g, state, Showing::Badge) {
        return Ok(());
    }
    let pressed = g.now_ms();
    let (name, badge) = officer(g, cfg);
    // The signature drawn in TenEight.exe, if there is one; else it's written from the name.
    let drawn = g.read_mod_text("signature.txt").map(|t| sign::parse(&t)).unwrap_or_default();
    let value = |key: &str| {
        Some(match key {
            "badge" => badge.clone(),
            "sign" if !drawn.is_empty() => return None,
            "name" | "sign" | "sign_name" | "back_name" => name.clone(),
            "rank" => cfg.officer_rank.clone(),
            _ => return None,
        })
    };
    let (card, back) = {
        let mut st = state.borrow_mut();
        let card = match template(g, cfg, &mut st, Kind::Officer, false) {
            Some(t) => {
                let mut img = fill(t, cfg, value);
                if !drawn.is_empty() {
                    for (_, slot) in t.1.iter().filter(|(k, _)| k == "sign") {
                        sign::drawn(&mut img, slot, &drawn, cfg.pen);
                    }
                }
                img
            }
            None => return g.notify("No VCPD ID picture: see README.txt in mods\\ten_eight (ids folder)."),
        };
        let back = template(g, cfg, &mut st, Kind::Officer, true).map(|t| fill(t, cfg, value));
        (card, back)
    };
    show(g, cfg, state, Showing::Badge, &card, back.as_ref(), None, pressed)
}

/// Your name and badge number: the settings if given, else made up once and kept in the store.
fn officer(g: &Game<'_>, cfg: &Config) -> (String, String) {
    let store = g.store();
    // Something different for every player, from when and where this first runs.
    let mut seed = g.now_ms() ^ 0x5851_F42D_4C95_7F2D;
    if let Ok(pos) = g.player().and_then(|p| p.position()) {
        seed ^= (u64::from(pos.x.to_bits()) << 32) ^ u64::from(pos.y.to_bits());
    }
    let (h, m) = g.clock();
    seed = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) ^ u64::from(h * 60 + m);

    let name = cfg.officer_name.clone().or_else(|| store.get("officer_name")).unwrap_or_else(|| {
        let p = person::make(seed, today::today(g), &person::Rates { suspended: 0, out_of_state: 0, warrant: 0 });
        let n = format!("{} {}", person::title_case(p.first), person::title_case(p.last));
        let _ = store.set("officer_name", &n);
        n
    });
    let badge = cfg.badge_number.clone().or_else(|| store.get("badge_number")).unwrap_or_else(|| {
        let mut x = seed.rotate_left(29) | 1;
        let mut digit = || {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (b'0' + (x % 10) as u8) as char
        };
        let mut b = String::new();
        for i in 0..9 {
            if i == 6 {
                b.push('-');
            }
            b.push(digit());
        }
        let _ = store.set("badge_number", &b);
        b
    });
    (name, badge)
}

/// Whether TenEight.Duty says the shift has started (yes if it isn't loaded, so the check still
/// works on its own).
fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}

/// `ids/vcpd_id.bmp` -> `ids/vcpd_id_back.bmp`.
fn back_of(path: &str) -> String {
    match path.rsplit_once('.') {
        Some((stem, ext)) => format!("{stem}_back.{ext}"),
        None => format!("{path}_back"),
    }
}

/// The card of `kind` (or its back), read from the ten_eight folder the first time it's wanted.
fn template<'s>(g: &Game<'_>, cfg: &Config, st: &'s mut State, kind: Kind, back: bool) -> Option<&'s Template> {
    let i = kind as usize;
    let slot = if back { &mut st.backs[i] } else { &mut st.templates[i] };
    if let Loaded::NotYet = slot {
        let (card, layout) = &cfg.files[i];
        let files = if back { (back_of(card), back_of(layout)) } else { (card.clone(), layout.clone()) };
        *slot = match load_template(g, &files, back) {
            Ok(t) => Loaded::Ready(t),
            Err(why) => {
                zrox::log!("card: {why}");
                Loaded::Missing
            }
        };
    }
    match slot {
        Loaded::Ready(t) => Some(t),
        _ => None,
    }
}

/// A card picture and its layout. A back may have nothing printed on it.
fn load_template(g: &Game<'_>, (card, layout): &(String, String), back: bool) -> core::result::Result<Template, String> {
    let bytes = g.read_mod_file(card).map_err(|_| format!("{card} not found in mods\\ten_eight"))?;
    let img = card::read_bmp(&bytes).ok_or_else(|| format!("{card} is not a 24- or 32-bit uncompressed BMP"))?;
    let slots = match g.read_mod_text(layout) {
        Ok(text) => card::read_layout(&text),
        Err(_) if back => Vec::new(),
        Err(_) => return Err(format!("{layout} not found in mods\\ten_eight")),
    };
    if slots.is_empty() && !back {
        return Err(format!("{layout} has no fields"));
    }
    zrox::log!("card: {card} ({} x {}), {} fields", img.width, img.height, slots.len());
    Ok((img, slots))
}

/// The template with each slot's value (from `value`, by key) printed on it. Signatures are in
/// the pen colour, the rest in the card's ink.
fn fill(t: &Template, cfg: &Config, value: impl Fn(&str) -> Option<String>) -> Image {
    let (template, layout) = t;
    let mut img = template.clone();
    for (key, slot) in layout {
        let Some(text) = value(key) else { continue };
        let ink = if slot.style == Style::Sign { cfg.pen } else { cfg.ink };
        card::print(&mut img, slot, &text, ink);
    }
    img
}

/// Puts `card` (and the record panel under it) up on the right of the screen, with its back
/// ready to turn to. `pressed` is when the key went down.
#[allow(clippy::too_many_arguments)]
fn show(
    g: &Game<'_>,
    cfg: &Rc<Config>,
    state: &Rc<RefCell<State>>,
    what: Showing,
    card: &Image,
    back: Option<&Image>,
    panel: Option<Image>,
    pressed: u64,
) -> Result<()> {
    let held = present::hold(card, cfg.tilt, cfg.shadow);
    // Turned over, it leans the other way.
    let held_back = back.map(|b| present::hold(b, -cfg.tilt, cfg.shadow));

    // Sizes on screen. The card itself (not the shadow around it) is card_width wide, the panel
    // just as wide under it; if the two don't fit the screen's height, both get smaller.
    let card_h = |w: f32| card.height as f32 * w / card.width as f32;
    let panel_h = |w: f32| panel.as_ref().map_or(0.0, |p| p.height as f32 * w / p.width as f32 + GAP);
    let full = card_h(cfg.width) + panel_h(cfg.width);
    let width = cfg.width * (1000.0 / full).min(1.0);
    let k = width / card.width as f32;
    let total = card_h(width) + panel_h(width);
    let (left, top) = (1920.0 - EDGE - width, 540.0 - total * 0.5);
    let (cx, cy) = (left + width * 0.5, top + card_h(width) * 0.5);
    let rect = |img: &Image| {
        let (w, h) = (img.width as f32 * k, img.height as f32 * k);
        ImageRect { x: cx - w * 0.5, y: cy - h * 0.5, width: w, height: h }
    };

    let serial = {
        let mut st = state.borrow_mut();
        st.shown.serial = st.shown.serial.wrapping_add(1);
        st.shown.what = Some(what);
        st.shown.serial
    };
    let make = |tag: &str, img: &Image| -> Result<(RuntimeTexture, u32)> {
        let name = format!("teneight_{tag}_{serial}_{:x}", g.now_ms());
        let t = g.create_texture(&name, img.width, img.height, &img.rgba)?;
        state.borrow_mut().shown.textures.push(t);
        Ok((t, hash(&name)))
    };
    let (tex, h) = make("id", &held)?;
    let front = Face { tex, hash: h, at: rect(&held) };
    let back_face = match &held_back {
        Some(b) => match make("idb", b) {
            Ok((tex, h)) => Some(Face { tex, hash: h, at: rect(b) }),
            Err(e) => {
                zrox::log!("card back: {e:?}");
                None
            }
        },
        None => None,
    };
    let panel_face = match &panel {
        Some(p) => match make("rec", p) {
            Ok((tex, h)) => {
                let at = ImageRect { x: left, y: top + card_h(width) + GAP, width, height: panel_h(width) - GAP };
                Some(Face { tex, hash: h, at })
            }
            Err(e) => {
                zrox::log!("record panel: {e:?}");
                None
            }
        },
        None => None,
    };

    let (s, c) = (state.clone(), cfg.clone());
    let done = |g: &Game<'_>, f: &Option<Face>| f.as_ref().map_or(true, |f| f.tex.is_ready(g) || f.tex.failed(g));
    g.when(
        3000,
        move |g| done(g, &Some(front)) && done(g, &back_face) && done(g, &panel_face),
        move |g, _| {
            // Put away (or something else shown) while the game was making the pictures.
            if s.borrow().shown.serial != serial {
                return Ok(());
            }
            let Some(dict) = front.tex.dict(g) else {
                zrox::log!("card: the game didn't take the picture");
                hide(g, &mut s.borrow_mut().shown);
                return Ok(());
            };
            if let Some(p) = panel_face {
                match p.tex.dict(g) {
                    Some(d) => g.show_image(PANEL_ID, d, p.hash, p.at)?,
                    None => zrox::log!("record panel: the game didn't take the picture"),
                }
            }
            g.show_image(CARD_ID, dict, front.hash, front.at)?;
            // A citation stays up twice as long: there is more to read.
            let long = if what == Showing::Citation { 2 } else { 1 };
            let (s2, show_ms) = (s.clone(), c.seconds * 1000 * long);
            let task = g.every(TICK_MS, move |g| tick(g, &c, &s2, serial));
            let mut st = s.borrow_mut();
            let sh = &mut st.shown;
            sh.front = Some(front);
            sh.back = back_face.filter(|b| b.tex.dict(g).is_some());
            sh.up = true;
            sh.held_since = Some(pressed);
            sh.hide_at = g.now_ms() + show_ms;
            sh.watch = Some(task);
            Ok(())
        },
    );
    Ok(())
}

/// Looks after the card while it's up: taps and holds of the key, turning over, and putting it
/// away when its time is up.
fn tick(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, serial: u32) -> Result<Flow> {
    let mut st = state.borrow_mut();
    let sh = &mut st.shown;
    if sh.serial != serial || !sh.up {
        return Ok(Flow::Stop);
    }
    let now = g.now_ms();
    let down = zrox::host::async_key_down(i32::from(cfg.flip_key));

    if let Some(t) = sh.tap_at {
        let long = now.saturating_sub(t) >= HOLD_MS;
        if !down && !long {
            // A tap: put it away.
            sh.watch = None;
            hide(g, sh);
            return Ok(Flow::Stop);
        }
        if long {
            sh.tap_at = None;
            if down {
                sh.holding = true;
                turn(sh, true, now);
            }
        }
    }
    if let Some(t) = sh.held_since {
        if !down {
            sh.held_since = None;
        } else if now.saturating_sub(t) >= OPEN_HOLD_MS {
            sh.held_since = None;
            sh.holding = true;
            turn(sh, true, now);
        }
    }
    if sh.holding && !down {
        sh.holding = false;
        turn(sh, false, now);
    }
    if sh.holding {
        sh.hide_at = sh.hide_at.max(now + 2000);
    }
    animate(g, sh, now)?;
    if now >= sh.hide_at && !sh.holding && sh.flip.is_none() && sh.tap_at.is_none() {
        sh.watch = None;
        hide(g, sh);
        return Ok(Flow::Stop);
    }
    Ok(Flow::Continue)
}

/// Starts turning the card to its back (or front). Halfway through the other way, it turns back
/// from where it is.
fn turn(sh: &mut Shown, to_back: bool, now: u64) {
    if sh.back.is_none() {
        return;
    }
    match sh.flip {
        Some((_, to)) if to == to_back => {}
        Some((start, _)) => {
            let done = now.saturating_sub(start).min(FLIP_MS);
            sh.flip = Some((now - (FLIP_MS - done), to_back));
        }
        None if sh.on_back != to_back => sh.flip = Some((now, to_back)),
        None => {}
    }
}

/// Draws the card part way through turning over: squeezed sideways, the front until halfway and
/// the back after (or the other way round).
fn animate(g: &Game<'_>, sh: &mut Shown, now: u64) -> Result<()> {
    let Some((start, to_back)) = sh.flip else { return Ok(()) };
    let t = now.saturating_sub(start) as f32 / FLIP_MS as f32;
    let (face, squeeze) = if t >= 1.0 {
        sh.flip = None;
        sh.on_back = to_back;
        (if to_back { sh.back } else { sh.front }, 1.0)
    } else {
        let side = if t < 0.5 { !to_back } else { to_back };
        (if side { sh.back } else { sh.front }, math::cos(math::PI * t).abs().max(0.02))
    };
    let Some(f) = face else { return Ok(()) };
    let Some(dict) = f.tex.dict(g) else { return Ok(()) };
    let w = f.at.width * squeeze;
    let at = ImageRect { x: f.at.x + (f.at.width - w) * 0.5, width: w, ..f.at };
    g.show_image(CARD_ID, dict, f.hash, at)
}

fn hide(g: &Game<'_>, shown: &mut Shown) {
    g.hide_image(CARD_ID);
    g.hide_image(PANEL_ID);
    if let Some(t) = shown.watch.take() {
        g.cancel(t);
    }
    for tex in shown.textures.drain(..) {
        tex.release(g);
    }
    let serial = shown.serial.wrapping_add(1);
    *shown = Shown { serial, ..Shown::default() };
}
