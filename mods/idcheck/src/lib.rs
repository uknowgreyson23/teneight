//! TenEight.IdCheck: ask for ID, and show your own.
//!
//! On duty, press I (rebind as `keys.ask_for_id`) next to someone: their driver license comes up
//! on the right of the screen, held a little crooked the way people hand them over, with the
//! record check from the car's computer under it. Press I again to put it away. Most people carry
//! a Leonida license; now and then someone is visiting from Liberty State and has theirs instead.
//!
//! Shift+I (`keys.show_badge`) shows your own VCPD ID card in the same spot.
//!
//! The cards are pictures in the TenEight folder (`ids\*.bmp`), each with a layout file next to it
//! (`ids\*.toml`) that says where each value is printed. Make-IdCard.ps1 makes them from the
//! game's own textures. Any 24/32-bit BMP works with a layout of your own; see `[mod]` in
//! TenEight.IdCheck.toml.
//!
//! Who they are is made up from the person, so asking the same person twice gives the same card.
//! Other mods hear `teneight.id_checked` (name, status, warrant) after each check.

#![no_std]

extern crate alloc;

mod card;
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
use zrox::{Args, Chord, Game, Key, Mod, Result, TaskId};

use card::{Image, Slot, Style};
use person::{Person, Status};

zrox::register!(register);

/// Screen ids of the card and the record panel (Z-ROX's UI, 1920 x 1080 units).
const CARD_ID: u32 = 0xB3_051D;
const PANEL_ID: u32 = 0xB3_051E;

/// Room between the card and the panel, and from the card to the right edge (screen units).
const GAP: f32 = 24.0;
const EDGE: f32 = 60.0;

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
}

/// What's on screen, if anything.
#[derive(Default)]
struct Shown {
    what: Option<Showing>,
    textures: Vec<RuntimeTexture>,
    hide_task: Option<TaskId>,
    /// Goes up every time something is shown or put away, so late callbacks know they're stale.
    serial: u32,
}

struct State {
    templates: [Loaded; 3],
    shown: Shown,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Ask for ID: shows the person's driver license and record");

    let text = |m: &Mod, key: &str| m.setting(key).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
    let file = |m: &Mod, key: &str, default: &str| text(m, key).unwrap_or_else(|| default.to_string());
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
    });
    let state = Rc::new(RefCell::new(State {
        templates: [Loaded::NotYet, Loaded::NotYet, Loaded::NotYet],
        shown: Shown::default(),
    }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("ask_for_id", Key::I, move |g| ask(g, &c, &s));
    let (c, s) = (cfg.clone(), state.clone());
    m.action("show_badge", Chord::new(Key::I).shift(), move |g| badge(g, &c, &s));

    let s = state.clone();
    m.on_unload(move |g| {
        hide(g, &mut s.borrow_mut().shown);
        Ok(())
    });
}

/// Puts away whatever is up. True when that was `what`, so the key press is done.
fn put_away(g: &Game<'_>, state: &Rc<RefCell<State>>, what: Showing) -> bool {
    let was = state.borrow().shown.what;
    if was.is_some() {
        hide(g, &mut state.borrow_mut().shown);
    }
    was == Some(what)
}

fn ask(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if put_away(g, state, Showing::Id) {
        return Ok(());
    }
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;
    let here = me.position()?;
    let Some(them) = g
        .peds_near(here, cfg.reach)
        .into_iter()
        .find(|p| p.is_alive() && p.health().map_or(false, |h| h > 0))
    else {
        return g.notify("Nobody close enough to ask.");
    };

    let model = them.model().map_or(0, |m| m.hash());
    let seed = model ^ (u64::from(them.slot()) << 17) ^ 0x9E37_79B9_7F4A_7C15;
    let today = g.date();
    let mut who = person::make(seed, today, &cfg.rates);

    let card = {
        let mut st = state.borrow_mut();
        // Without the Liberty State card they're a local after all.
        if who.out_of_state && template(g, cfg, &mut st, Kind::Liberty).is_none() {
            who.out_of_state = false;
        }
        let kind = if who.out_of_state { Kind::Liberty } else { Kind::Leonida };
        match template(g, cfg, &mut st, kind) {
            Some(t) => fill(t, cfg, |key| person_value(key, &who)),
            None => return g.notify("No ID card picture: see TenEight\\README.txt (ids folder)."),
        }
    };
    let record = cfg.record_check.then(|| panel::record(&who, today, g.clock()));
    show(g, cfg, state, Showing::Id, &card, record)?;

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
    g.help_text(&help, (cfg.seconds * 1000) as u32)?;
    let warrant = who.warrant.map_or("", |w| w.0);
    zrox::log!("ID: {full}, born {}, DLN {}, {status} {warrant}", person::date(&who.born), who.dln);
    g.emit("teneight.id_checked", Args::new().with(full.as_str()).with(status).with(warrant))?;
    Ok(())
}

/// Your own VCPD ID card.
fn badge(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if put_away(g, state, Showing::Badge) {
        return Ok(());
    }
    let (name, badge) = officer(g, cfg);
    let card = {
        let mut st = state.borrow_mut();
        match template(g, cfg, &mut st, Kind::Officer) {
            Some(t) => fill(t, cfg, |key| {
                Some(match key {
                    "badge" => badge.clone(),
                    "name" | "sign" | "sign_name" => name.clone(),
                    "rank" => cfg.officer_rank.clone(),
                    _ => return None,
                })
            }),
            None => return g.notify("No VCPD ID picture: see TenEight\\README.txt (ids folder)."),
        }
    };
    show(g, cfg, state, Showing::Badge, &card, None)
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
        let p = person::make(seed, g.date(), &person::Rates { suspended: 0, out_of_state: 0, warrant: 0 });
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

/// The card of `kind`, read from the TenEight folder the first time it's wanted.
fn template<'s>(g: &Game<'_>, cfg: &Config, st: &'s mut State, kind: Kind) -> Option<&'s Template> {
    let i = kind as usize;
    if let Loaded::NotYet = st.templates[i] {
        st.templates[i] = match load_template(g, &cfg.files[i]) {
            Ok(t) => Loaded::Ready(t),
            Err(why) => {
                zrox::log!("card: {why}");
                Loaded::Missing
            }
        };
    }
    match &st.templates[i] {
        Loaded::Ready(t) => Some(t),
        _ => None,
    }
}

fn load_template(g: &Game<'_>, (card, layout): &(String, String)) -> core::result::Result<Template, String> {
    let bytes = g.read_mod_file(card).map_err(|_| format!("{card} not found in the TenEight folder"))?;
    let img = card::read_bmp(&bytes).ok_or_else(|| format!("{card} is not a 24- or 32-bit uncompressed BMP"))?;
    let text = g.read_mod_text(layout).map_err(|_| format!("{layout} not found in the TenEight folder"))?;
    let slots = card::read_layout(&text);
    if slots.is_empty() {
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

/// What goes in `key` on a license (Leonida and Liberty State keys don't overlap).
fn person_value(key: &str, p: &Person) -> Option<String> {
    let sex = if p.male { "M" } else { "F" };
    Some(match key {
        "dln" => p.dln.clone(),
        "surname" => p.last.to_string(),
        "forename" => p.first.to_string(),
        "address1" => format!("{},", p.town),
        "address2" => "LEONIDA".to_string(),
        "dob" => person::date(&p.born),
        "exp" => person::date(&p.expires),
        "iss" => person::date(&p.issued),
        "rest" => p.restriction.to_string(),
        "end" => "NONE".to_string(),
        "sex" => sex.to_string(),
        "hgt" => person::height(p.height_in),
        "dd" => p.dd.clone(),
        "class" => "D".to_string(),
        "sign" => person::signature(p),
        "lib_class" => "CLASS: D".to_string(),
        "lib_name" => format!("{} {}", p.first, p.last),
        "lib_street" => p.street.clone(),
        "lib_city" => p.postcode.clone(),
        "lib_dob" => format!("DOB: {}", person::liberty_date(&p.born, false)),
        "lib_sex" => format!("SEX: {sex}"),
        "lib_eyes" => format!("EYES:{}", p.eyes),
        "lib_hgt" => format!("HT: {}", person::height(p.height_in)),
        "lib_wgt" => format!("WT:   {}", p.weight),
        "lib_issued" => format!(
            "ISSUE: {}  EXPIRES: {}",
            person::liberty_date(&p.issued, true),
            person::liberty_date(&p.expires, true)
        ),
        _ => return None,
    })
}

/// Puts `card` (and the record panel under it) up on the right of the screen.
fn show(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, what: Showing, card: &Image, panel: Option<Image>) -> Result<()> {
    let held = present::hold(card, cfg.tilt, cfg.shadow);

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
    let (hw, hh) = (held.width as f32 * k, held.height as f32 * k);
    let card_at = ImageRect { x: cx - hw * 0.5, y: cy - hh * 0.5, width: hw, height: hh };

    let serial = {
        let mut st = state.borrow_mut();
        st.shown.serial = st.shown.serial.wrapping_add(1);
        st.shown.what = Some(what);
        st.shown.serial
    };
    let name = format!("teneight_id_{serial}");
    let card_tex = g.create_texture(&name, held.width, held.height, &held.rgba)?;
    state.borrow_mut().shown.textures.push(card_tex);
    let card_hash = hash(&name);

    let mut panel_tex = None;
    if let Some(p) = &panel {
        let name = format!("teneight_rec_{serial}");
        match g.create_texture(&name, p.width, p.height, &p.rgba) {
            Ok(t) => {
                state.borrow_mut().shown.textures.push(t);
                let at = ImageRect { x: left, y: top + card_h(width) + GAP, width, height: panel_h(width) - GAP };
                panel_tex = Some((t, hash(&name), at));
            }
            Err(e) => zrox::log!("record panel: {e:?}"),
        }
    }

    let (s, seconds) = (state.clone(), cfg.seconds);
    let done = |g: &Game<'_>, t: RuntimeTexture| t.is_ready(g) || t.failed(g);
    g.when(
        3000,
        move |g| done(g, card_tex) && panel_tex.map_or(true, |(t, _, _)| done(g, t)),
        move |g, _| {
            // Put away (or something else shown) while the game was making the pictures.
            if s.borrow().shown.serial != serial {
                return Ok(());
            }
            let Some(dict) = card_tex.dict(g) else {
                zrox::log!("card: the game didn't take the picture");
                hide(g, &mut s.borrow_mut().shown);
                return Ok(());
            };
            if let Some((t, h, at)) = panel_tex {
                match t.dict(g) {
                    Some(d) => g.show_image(PANEL_ID, d, h, at)?,
                    None => zrox::log!("record panel: the game didn't take the picture"),
                }
            }
            g.show_image(CARD_ID, dict, card_hash, card_at)?;
            let s2 = s.clone();
            let task = g.after(seconds * 1000, move |g| {
                let mut st = s2.borrow_mut();
                if st.shown.serial == serial {
                    st.shown.hide_task = None;
                    hide(g, &mut st.shown);
                }
                Ok(())
            });
            s.borrow_mut().shown.hide_task = Some(task);
            Ok(())
        },
    );
    Ok(())
}

fn hide(g: &Game<'_>, shown: &mut Shown) {
    g.hide_image(CARD_ID);
    g.hide_image(PANEL_ID);
    if let Some(t) = shown.hide_task.take() {
        g.cancel(t);
    }
    for tex in shown.textures.drain(..) {
        tex.release(g);
    }
    shown.what = None;
    shown.serial = shown.serial.wrapping_add(1);
}
