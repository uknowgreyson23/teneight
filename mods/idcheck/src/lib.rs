//! Badge305.IdCheck: ask for ID.
//!
//! On duty, press I (rebind as `keys.ask_for_id`) next to someone: their driver license comes up
//! on the right of the screen for a few seconds. Press I again to put it away.
//!
//! The card is a picture in the Badge305 folder (`ids\leonida_license.bmp`) with a layout file
//! next to it (`ids\leonida_license.toml`) that says where each value is printed. Make-IdCard.ps1
//! makes both from the game's own blank license texture. Any 24/32-bit BMP works with a layout of
//! your own; see `[mod]` in Badge305.IdCheck.toml.
//!
//! Who they are is made up from the person, so asking the same person twice gives the same card.
//! Other mods hear `badge305.id_checked` (name, status) after each check.

#![no_std]

extern crate alloc;

mod card;
mod font;
mod person;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::textures::{hash, ImageRect};
use zrox::{Args, Game, Key, Mod, Result};

use card::{Image, Slot};
use person::{Person, Status};

zrox::register!(register);

/// Screen id of the card image (Z-ROX's UI, 1920 x 1080 units).
const IMAGE_ID: u32 = 0xB305_1D;

struct Config {
    card: String,
    layout: String,
    ink: [u8; 3],
    seconds: u64,
    reach: f32,
    width: f32,
    suspended: u64,
    need_duty: bool,
}

/// The card on screen, if any.
#[derive(Default)]
struct Shown {
    texture: Option<zrox::textures::RuntimeTexture>,
    hide_task: Option<zrox::TaskId>,
    serial: u32,
}

#[derive(Default)]
struct State {
    template: Option<(Image, Vec<(String, Slot)>)>,
    shown: Shown,
}

fn register(m: &mut Mod) {
    m.author("Badge305").description("Ask for ID: shows the person's driver license");

    let cfg = Rc::new(Config {
        card: m.setting("card").unwrap_or("ids/leonida_license.bmp").to_string(),
        layout: m.setting("layout").unwrap_or("ids/leonida_license.toml").to_string(),
        ink: m.setting("ink").and_then(card::parse_rgb).unwrap_or([58, 58, 62]),
        seconds: m.setting_u64("show_seconds").map_or(8, |s| s.clamp(2, 60)),
        reach: m.setting_u64("reach_m").map_or(4.0, |r| r.clamp(1, 15) as f32),
        width: m.setting_u64("card_width").map_or(700.0, |w| w.clamp(200, 1600) as f32),
        suspended: m.setting_u64("suspended_percent").map_or(6, |p| p.min(100)),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State::default()));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("ask_for_id", Key::I, move |g| ask(g, &c, &s));

    let s = state.clone();
    m.on_unload(move |g| {
        hide(g, &mut s.borrow_mut().shown);
        Ok(())
    });
}

fn ask(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    // Second press: put the card away.
    if state.borrow().shown.texture.is_some() {
        hide(g, &mut state.borrow_mut().shown);
        return Ok(());
    }
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (Badge305.exe).");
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

    if state.borrow().template.is_none() {
        let loaded = load_template(g, cfg);
        match loaded {
            Ok(t) => state.borrow_mut().template = Some(t),
            Err(why) => {
                zrox::log!("card: {why}");
                return g.notify("No ID card picture: see Badge305\\README.txt (ids folder).");
            }
        }
    }

    let model = them.model().map_or(0, |m| m.hash());
    let seed = model ^ (u64::from(them.slot()) << 17) ^ 0x9E37_79B9_7F4A_7C15;
    let who = person::make(seed, g.date(), cfg.suspended);

    let img = {
        let st = state.borrow();
        let (template, layout) = st.template.as_ref().unwrap();
        fill(template.clone(), layout, &who, cfg.ink)
    };

    let serial = {
        let mut st = state.borrow_mut();
        st.shown.serial = st.shown.serial.wrapping_add(1);
        st.shown.serial
    };
    let name = format!("badge305_id_{serial}");
    let tex = g.create_texture(&name, img.width, img.height, &img.rgba)?;
    state.borrow_mut().shown.texture = Some(tex);

    let height = cfg.width * img.height as f32 / img.width as f32;
    let at = ImageRect { x: 1920.0 - cfg.width - 60.0, y: 1080.0 * 0.5 - height * 0.5, width: cfg.width, height };
    let (s, seconds, tex_hash) = (state.clone(), cfg.seconds, hash(&name));
    g.when(3000, move |g| tex.is_ready(g) || tex.failed(g), move |g, _| {
        let Some(dict) = tex.dict(g) else {
            zrox::log!("card: the game didn't take the picture");
            hide(g, &mut s.borrow_mut().shown);
            return Ok(());
        };
        g.show_image(IMAGE_ID, dict, tex_hash, at)?;
        let s2 = s.clone();
        let task = g.after(seconds * 1000, move |g| {
            let mut st = s2.borrow_mut();
            if st.shown.serial == serial {
                hide(g, &mut st.shown);
            }
            Ok(())
        });
        s.borrow_mut().shown.hide_task = Some(task);
        Ok(())
    });

    let status = match who.status {
        Status::Valid => "valid",
        Status::Expired => "EXPIRED",
        Status::Suspended => "SUSPENDED",
    };
    let full = format!("{} {}", title_case(who.first), title_case(who.last));
    g.help_text(&format!("{full}. License {status}."), (cfg.seconds * 1000) as u32)?;
    zrox::log!("ID: {full}, born {}, DLN {}, {status}", person::date(&who.born), who.dln);
    g.emit("badge305.id_checked", Args::new().with(full.as_str()).with(status))?;
    Ok(())
}

/// Whether Badge305.Duty says the shift has started (yes if it isn't loaded, so the check still
/// works on its own).
fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("badge305-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}

fn load_template(g: &Game<'_>, cfg: &Config) -> core::result::Result<(Image, Vec<(String, Slot)>), String> {
    let bytes = g.read_mod_file(&cfg.card).map_err(|_| format!("{} not found in the Badge305 folder", cfg.card))?;
    let img = card::read_bmp(&bytes).ok_or_else(|| format!("{} is not a 24- or 32-bit uncompressed BMP", cfg.card))?;
    let text = g.read_mod_text(&cfg.layout).map_err(|_| format!("{} not found in the Badge305 folder", cfg.layout))?;
    let layout = card::read_layout(&text);
    if layout.is_empty() {
        return Err(format!("{} has no fields", cfg.layout));
    }
    zrox::log!("card: {} ({} x {}), {} fields", cfg.card, img.width, img.height, layout.len());
    Ok((img, layout))
}

fn fill(mut img: Image, layout: &[(String, Slot)], p: &Person, ink: [u8; 3]) -> Image {
    for (key, slot) in layout {
        let text: String = match key.as_str() {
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
            "sex" => (if p.male { "M" } else { "F" }).to_string(),
            "hgt" => person::height(p.height_in),
            "dd" => p.dd.clone(),
            "class" => "D".to_string(),
            "sign" => person::signature(p),
            _ => continue,
        };
        card::print(&mut img, slot, &text, ink);
    }
    img
}

fn hide(g: &Game<'_>, shown: &mut Shown) {
    g.hide_image(IMAGE_ID);
    if let Some(t) = shown.hide_task.take() {
        g.cancel(t);
    }
    if let Some(tex) = shown.texture.take() {
        tex.release(g);
    }
}

fn title_case(s: &str) -> String {
    s.chars().enumerate().map(|(i, c)| if i == 0 { c } else { c.to_ascii_lowercase() }).collect()
}
