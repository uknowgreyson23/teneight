//! TenEight.ELS: emergency lights and sirens for your police car, in the spirit of ELS-V.
//!
//! In your car (your TenEight.Patrol car, or anything the game calls police):
//!
//! - **J** steps the lights through their stages: 1 the amber traffic advisor across the back,
//!   2 the red and blue on the light bar, 3 everything, flashing hard, with the headlights
//!   wig-wagging. J from stage 3 turns it all off.
//! - **G** turns the siren on or off (on stage 3), **1** to **4** pick the tone: wail, yelp,
//!   phaser, hi-lo. Hold **5** for the air horn.
//! - **N** changes the flash pattern. **Comma** cruise lights (steady), **Period** takedowns
//!   (white, ahead), **Minus** scene lights (white, both sides).
//! - **P** shows or hides the control panel at the bottom of the screen.
//!
//! With the siren on, the cars ahead of you pull over to the right and let you by.
//!
//! The lights are drawn into the world every frame and the tones are made here and played
//! through Windows (see `siren.rs`): the game's own siren isn't something a mod can switch yet.
//! Drawing the lights and wig-wagging the headlights use two game commands Z-ROX doesn't wrap
//! (from the GTA VI NativeDB, see `mods/shared/game_commands.rs`).

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

#[allow(dead_code)]
#[path = "../../idcheck/src/card.rs"]
mod card;
#[allow(dead_code)]
#[path = "../../idcheck/src/font.rs"]
mod font;
#[allow(dead_code)]
#[path = "../../idcheck/src/math.rs"]
mod math;
#[allow(dead_code)]
#[path = "../../idcheck/src/sign.rs"]
mod sign;
mod siren;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::textures::{hash, ImageRect, RuntimeTexture};
use zrox::{Args, Chord, DrivingStyle, Flow, Game, Key, Mod, Result, ScriptHandle, Vec3, Vehicle};

use card::{Image, Slot, Style};
use siren::Tone;

zrox::register!(register);

const PANEL_ID: u32 = 0xB3_0E15;

const RED: [u8; 3] = [255, 26, 22];
const BLUE: [u8; 3] = [32, 72, 255];
const AMBER: [u8; 3] = [255, 150, 0];
const WHITE: [u8; 3] = [255, 248, 232];

/// Where each light is on the car: right, forward, up from its middle (metres, the light bar's
/// height scaled by `bar_height`), and its colour.
const BAR: [(f32, f32, f32, [u8; 3]); 4] = [(-0.58, -0.15, 1.0, RED), (-0.2, -0.15, 1.0, RED), (0.2, -0.15, 1.0, BLUE), (0.58, -0.15, 1.0, BLUE)];
const GRILLE: [(f32, f32, f32, [u8; 3]); 2] = [(-0.45, 2.25, 0.15, RED), (0.45, 2.25, 0.15, BLUE)];
const REAR: [(f32, f32, f32, [u8; 3]); 2] = [(-0.62, -2.35, 0.35, RED), (0.62, -2.35, 0.35, BLUE)];
const ADVISOR: [f32; 4] = [-0.45, -0.15, 0.15, 0.45];

/// A flash pattern: how long each step lasts (ms) and, per step, which of the eight red and
/// blue lights are lit (bits 0 to 3 the bar left to right, 4 and 5 the grille, 6 and 7 the back).
struct Pattern {
    name: &'static str,
    step: u64,
    steps: &'static [u8],
}

const LEFT: u8 = 0b0101_0011;
const RIGHT: u8 = 0b1010_1100;

const PATTERNS: &[Pattern] = &[
    Pattern { name: "ALTERNATE", step: 85, steps: &[LEFT, 0, LEFT, 0, RIGHT, 0, RIGHT, 0] },
    Pattern { name: "QUAD FLASH", step: 48, steps: &[LEFT, 0, LEFT, 0, LEFT, 0, LEFT, 0, RIGHT, 0, RIGHT, 0, RIGHT, 0, RIGHT, 0] },
    Pattern { name: "SWEEP", step: 90, steps: &[0b0001_0001, 0b0000_0010, 0b0100_0100, 0b1010_1000, 0b0000_0100, 0b1000_0010] },
    Pattern { name: "STROBE", step: 40, steps: &[0b0101_1001, 0, 0b1010_0110, 0, 0b0101_1001, 0, 0b1010_0110, 0, 0xFF, 0] },
    Pattern { name: "WIG-WAG", step: 160, steps: &[LEFT, RIGHT] },
];

struct Config {
    range: f32,
    intensity: f32,
    bar_height: f32,
    volume: f32,
    need_duty: bool,
    any_vehicle: bool,
    traffic_yields: bool,
    as_script: bool,
    horn_vk: u8,
}

#[derive(Default)]
struct Els {
    /// The car the lights belong to.
    car: Option<ScriptHandle>,
    stage: u8,
    pattern: usize,
    siren: bool,
    tone: usize,
    horn: bool,
    cruise: bool,
    takedown: bool,
    scene: bool,
    hide_panel: bool,
    /// Turn signals: 0 off, 1 left, 2 right, 3 hazards; and what the car was last given.
    indicator: u8,
    indicator_set: u8,
    interior: bool,
    interior_set: bool,
    /// Whether the game was last told the car has its siren on (for its traffic), and high beams.
    traffic_siren: bool,
    beams: bool,
    /// The tones, made the first time they're wanted (kept: Windows plays them from here).
    sounds: Vec<(Tone, Vec<u8>)>,
    playing: Option<Tone>,
    wigwag: Option<i32>,
    /// Cars pulling over for you, and since when.
    yielding: Vec<(ScriptHandle, u64)>,
    last_yield: u64,
    /// Whether the last car checked is one ELS works in.
    checked: Option<(ScriptHandle, bool)>,
    panel: Option<(RuntimeTexture, u32)>,
    pending: Option<(RuntimeTexture, u32)>,
    panel_dirty: bool,
    panel_serial: u32,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Emergency lights and sirens for your police car");
    let num = |m: &Mod, key: &str, default: f32, lo: f32, hi: f32| {
        m.setting(key).and_then(|v| v.trim().parse::<f32>().ok()).filter(|v| v.is_finite()).map_or(default, |v| v.clamp(lo, hi))
    };
    let horn = m.setting("horn_key").and_then(|k| k.trim().parse::<zrox::Chord>().ok()).map_or(Key::D5, |c| c.key);
    let cfg = Rc::new(Config {
        range: num(m, "light_range", 14.0, 2.0, 60.0),
        intensity: num(m, "light_intensity", 7.0, 0.5, 40.0),
        bar_height: num(m, "bar_height", 1.0, 0.3, 3.0),
        volume: num(m, "siren_volume", 70.0, 0.0, 100.0) / 100.0,
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        any_vehicle: !m.setting_bool("police_cars_only").unwrap_or(false),
        traffic_yields: m.setting_bool("traffic_yields").unwrap_or(true),
        as_script: m.setting_bool("draw_as_script").unwrap_or(true),
        horn_vk: horn.vk(),
    });
    let st = Rc::new(RefCell::new(Els { tone: 0, ..Els::default() }));

    let act = |m: &mut Mod, name: &str, key: zrox::Chord, cfg: &Rc<Config>, st: &Rc<RefCell<Els>>, f: fn(&Game<'_>, &Config, &mut Els) -> Result<()>| {
        let (c, s) = (cfg.clone(), st.clone());
        m.action(name, key, move |g| {
            if c.need_duty && !on_duty(g) {
                return g.notify("Go on duty first (TenEight.exe).");
            }
            if !in_els_car(g, &c, &mut s.borrow_mut())? {
                return g.notify("Lights and sirens work in a police car.");
            }
            let r = f(g, &c, &mut s.borrow_mut());
            s.borrow_mut().panel_dirty = true;
            r
        });
    };
    act(m, "light_stage", Key::J.into(), &cfg, &st, |g, _, s| {
        s.stage = (s.stage + 1) % 4;
        if s.stage < 3 {
            s.siren = false;
        }
        let what = ["Lights off.", "Stage 1: traffic advisor.", "Stage 2: lights.", "Stage 3: lights, siren ready (G)."];
        g.help_text(what[s.stage as usize], 2000)
    });
    act(m, "siren", Key::G.into(), &cfg, &st, |_, _, s| {
        s.stage = 3;
        s.siren = !s.siren;
        Ok(())
    });
    for (i, key) in [Key::D1, Key::D2, Key::D3, Key::D4].into_iter().enumerate() {
        let name = ["tone_wail", "tone_yelp", "tone_phaser", "tone_hilo"][i];
        let (c, s) = (cfg.clone(), st.clone());
        m.action(name, key, move |g| {
            if (c.need_duty && !on_duty(g)) || !in_els_car(g, &c, &mut s.borrow_mut())? {
                return Ok(());
            }
            let mut s = s.borrow_mut();
            s.stage = 3;
            s.siren = true;
            s.tone = i;
            s.panel_dirty = true;
            Ok(())
        });
    }
    act(m, "horn", Key::D5.into(), &cfg, &st, |_, _, s| {
        s.horn = true;
        Ok(())
    });
    act(m, "pattern", Key::N.into(), &cfg, &st, |g, _, s| {
        s.pattern = (s.pattern + 1) % PATTERNS.len();
        g.help_text(&format!("Pattern: {}", PATTERNS[s.pattern].name), 1500)
    });
    act(m, "cruise_lights", Key::Comma.into(), &cfg, &st, |_, _, s| {
        s.cruise = !s.cruise;
        Ok(())
    });
    act(m, "takedowns", Key::Period.into(), &cfg, &st, |_, _, s| {
        s.takedown = !s.takedown;
        Ok(())
    });
    act(m, "scene_lights", Key::Minus.into(), &cfg, &st, |_, _, s| {
        s.scene = !s.scene;
        Ok(())
    });
    act(m, "panel", Key::P.into(), &cfg, &st, |_, _, s| {
        s.hide_panel = !s.hide_panel;
        Ok(())
    });
    act(m, "indicator_left", Chord::new(Key::Comma).shift(), &cfg, &st, |_, _, s| {
        s.indicator = if s.indicator == 1 { 0 } else { 1 };
        Ok(())
    });
    act(m, "indicator_right", Chord::new(Key::Period).shift(), &cfg, &st, |_, _, s| {
        s.indicator = if s.indicator == 2 { 0 } else { 2 };
        Ok(())
    });
    act(m, "hazards", Chord::new(Key::Minus).shift(), &cfg, &st, |_, _, s| {
        s.indicator = if s.indicator == 3 { 0 } else { 3 };
        Ok(())
    });
    act(m, "interior_light", Chord::new(Key::J).shift(), &cfg, &st, |_, _, s| {
        s.interior = !s.interior;
        Ok(())
    });
    act(m, "all_off", Chord::new(Key::J).ctrl(), &cfg, &st, |g, _, s| {
        s.stage = 0;
        s.siren = false;
        s.horn = false;
        s.cruise = false;
        s.takedown = false;
        s.scene = false;
        s.indicator = 0;
        s.interior = false;
        g.help_text("All lights and sirens off.", 1500)
    });

    let (c, s) = (cfg.clone(), st.clone());
    m.on_start(move |g| {
        let (c, s) = (c.clone(), s.clone());
        g.every(1, move |g| {
            tick(g, &c, &mut s.borrow_mut())?;
            Ok(Flow::Continue)
        });
        Ok(())
    });

    let s = st.clone();
    m.export("state", "-> light stage (0-3), siren on, tone name", move |_, _| {
        let s = s.borrow();
        Ok(Args::new().with(i64::from(s.stage)).with(s.siren).with(Tone::SIRENS[s.tone].name()))
    });

    let (c, s) = (cfg.clone(), st.clone());
    m.on("teneight.off_duty", move |g, _| {
        if c.need_duty {
            let mut s = s.borrow_mut();
            switch_off(g, &mut s);
            s.car = None;
            g.hide_image(PANEL_ID);
        }
        Ok(())
    });

    let s = st.clone();
    m.on_unload(move |g| {
        let mut s = s.borrow_mut();
        switch_off(g, &mut s);
        g.hide_image(PANEL_ID);
        for (t, _) in s.panel.take().into_iter().chain(s.pending.take()) {
            t.release(g);
        }
        Ok(())
    });
}

/// Whether the player is driving a car ELS works in; it becomes the ELS car (a new car starts
/// with everything off).
fn in_els_car(g: &Game<'_>, cfg: &Config, s: &mut Els) -> Result<bool> {
    let me = g.player()?;
    let Some(car) = me.vehicle()? else { return Ok(false) };
    let h = car.handle()?;
    let ok = match s.checked {
        Some((c, true)) if c == h => true,
        _ => {
            let ok = cfg.any_vehicle || police_looking(g, &car) || is_patrol_car(g, &car);
            s.checked = Some((h, ok));
            ok
        }
    };
    if ok && s.car != Some(h) {
        switch_off(g, s);
        *s = Els { car: Some(h), sounds: core::mem::take(&mut s.sounds), checked: s.checked, panel: s.panel.take(), pending: s.pending.take(), panel_serial: s.panel_serial, ..Els::default() };
        s.panel_dirty = true;
    }
    Ok(ok)
}

/// Everything off on the old car.
fn switch_off(g: &Game<'_>, s: &mut Els) {
    if s.playing.take().is_some() {
        siren::stop();
    }
    if let Some(car) = s.car.and_then(|h| g.vehicle_from_handle(h)) {
        if s.wigwag.take().is_some() {
            game_commands::vehicle_lights(g, &car, 0);
        }
        if s.indicator_set != 0 {
            game_commands::indicator(g, &car, true, false);
            game_commands::indicator(g, &car, false, false);
        }
        if s.interior_set {
            game_commands::interior_light(g, &car, false);
        }
        if s.traffic_siren {
            game_commands::siren_for_traffic(g, &car, false);
        }
        if s.beams {
            game_commands::full_beam(g, &car, false);
        }
        s.indicator_set = 0;
        s.interior_set = false;
        s.traffic_siren = false;
        s.beams = false;
    }
}

fn police_looking(g: &Game<'_>, car: &Vehicle<'_>) -> bool {
    const WORDS: [&str; 8] = ["police", "sheriff", "patrol", "trooper", "pursuit", "interceptor", "fbi", "marshal"];
    let Ok(model) = car.model() else { return false };
    g.vehicle_models()
        .into_iter()
        .find(|v| v.model.hash() == model.hash())
        .is_some_and(|v| {
            let l = v.label().to_lowercase();
            WORDS.iter().any(|w| l.contains(w))
        })
}

/// Whether `car` is the patrol car TenEight.Patrol brought.
fn is_patrol_car(g: &Game<'_>, car: &Vehicle<'_>) -> bool {
    let Ok(a) = g.call_export("teneight-patrol", "car_position", &Args::new()) else { return false };
    match (a.vec3(0), car.position()) {
        (Some(p), Ok(here)) => p.distance(here) < 3.0,
        _ => false,
    }
}

/// Every frame: the lights, the headlights, the sound, the traffic ahead, the panel.
fn tick(g: &Game<'_>, cfg: &Config, s: &mut Els) -> Result<()> {
    let now = g.now_ms();
    let Some(car) = s.car.and_then(|h| g.vehicle_from_handle(h)) else {
        if s.car.is_some() {
            switch_off(g, s);
            s.car = None;
            g.hide_image(PANEL_ID);
        }
        return Ok(());
    };
    let me = g.player()?;
    let near = me.position()?.distance(car.position()?) < 60.0;
    let inside = me.vehicle()?.and_then(|v| v.handle().ok()) == s.car;

    // The lights.
    let lights = lights(cfg, s, &car, now)?;
    if !lights.is_empty() {
        draw(g, cfg, &lights);
    }

    // Wig-wag headlights on stage 3.
    let want = (s.stage == 3).then(|| if (now / 260) % 2 == 0 { 2 } else { 1 });
    if want != s.wigwag {
        game_commands::vehicle_lights(g, &car, want.unwrap_or(0));
        s.wigwag = want;
    }

    // The car's own lights and the game's idea of the siren, only when they change.
    if s.indicator != s.indicator_set {
        let (l, r) = match s.indicator {
            1 => (true, false),
            2 => (false, true),
            3 => (true, true),
            _ => (false, false),
        };
        game_commands::indicator(g, &car, true, l);
        game_commands::indicator(g, &car, false, r);
        s.indicator_set = s.indicator;
    }
    if s.interior != s.interior_set {
        game_commands::interior_light(g, &car, s.interior);
        s.interior_set = s.interior;
    }
    let wail = s.siren && s.stage == 3;
    if wail != s.traffic_siren {
        // The game's own drivers and people react as to a real siren.
        game_commands::siren_for_traffic(g, &car, wail);
        s.traffic_siren = wail;
    }
    if s.takedown != s.beams {
        game_commands::full_beam(g, &car, s.takedown);
        s.beams = s.takedown;
    }

    // The horn lasts as long as the key is held.
    if s.horn && !zrox::host::async_key_down(i32::from(cfg.horn_vk)) {
        s.horn = false;
        s.panel_dirty = true;
    }
    let sound = if s.horn && inside {
        Some(Tone::Horn)
    } else if s.siren && s.stage == 3 && near {
        Some(Tone::SIRENS[s.tone])
    } else {
        None
    };
    if sound != s.playing {
        match sound {
            Some(t) => {
                if !s.sounds.iter().any(|(k, _)| *k == t) {
                    s.sounds.push((t, siren::make(t, cfg.volume)));
                }
                if let Some((_, wav)) = s.sounds.iter().find(|(k, _)| *k == t) {
                    siren::play(wav);
                }
            }
            None => siren::stop(),
        }
        s.playing = sound;
    }

    if cfg.traffic_yields {
        clear_the_way(g, s, &car, now)?;
    }
    panel(g, s, inside)?;
    Ok(())
}

/// The lights lit this frame: where, what colour, how far they reach, how bright.
fn lights(cfg: &Config, s: &Els, car: &Vehicle<'_>, now: u64) -> Result<Vec<(Vec3, [u8; 3], f32, f32)>> {
    let mut out = Vec::new();
    if s.stage == 0 && !s.cruise && !s.takedown && !s.scene {
        return Ok(out);
    }
    let [right, forward, up] = car.basis()?;
    let base = car.position()?;
    let at = |x: f32, y: f32, z: f32| base + right * x + forward * y + up * (z * cfg.bar_height);
    let (range, bright) = (cfg.range, cfg.intensity);

    // Stage 1 and up: the traffic advisor, an amber arrow sweeping to the right across the back.
    if s.stage >= 1 {
        let step = ((now / 110) % 6) as usize;
        for (i, x) in ADVISOR.iter().enumerate() {
            if i <= step.min(3) && step < 5 {
                out.push((at(*x, -0.55, 1.0), AMBER, range * 0.6, bright * 0.7));
            }
        }
    }
    // Stage 2: the bar; stage 3: everything, faster.
    if s.stage >= 2 {
        let p = &PATTERNS[s.pattern];
        let step_ms = if s.stage == 2 { p.step * 2 } else { p.step };
        let lit = p.steps[((now / step_ms) as usize) % p.steps.len()];
        let mut slots: Vec<(f32, f32, f32, [u8; 3])> = BAR.to_vec();
        if s.stage == 3 {
            slots.extend_from_slice(&GRILLE);
            slots.extend_from_slice(&REAR);
        }
        for (i, (x, y, z, rgb)) in slots.iter().enumerate() {
            if lit & (1 << i) != 0 {
                out.push((at(*x, *y, *z), *rgb, range, bright));
            }
        }
    } else if s.cruise {
        // Cruise lights: the bar's outer lights, steady and dim.
        for (x, y, z, rgb) in [BAR[0], BAR[3]] {
            out.push((at(x, y, z), rgb, range * 0.5, bright * 0.3));
        }
    }
    if s.takedown {
        out.push((at(0.0, 7.0, 0.8), WHITE, range * 1.6, bright * 1.2));
    }
    if s.scene {
        out.push((at(-4.0, 0.0, 1.0), WHITE, range, bright));
        out.push((at(4.0, 0.0, 1.0), WHITE, range, bright));
    }
    Ok(out)
}

/// Draws the lights, as a running game script if `draw_as_script` (the drawing commands are
/// meant to be called by one).
fn draw(g: &Game<'_>, cfg: &Config, lights: &[(Vec3, [u8; 3], f32, f32)]) {
    let paint = || {
        for (pos, rgb, range, bright) in lights {
            game_commands::draw_light(g, *pos, *rgb, *range, *bright);
        }
    };
    if cfg.as_script {
        if let Some(script) = g.scripts().into_iter().find(|s| s.is_running()) {
            if script.run_as(paint).is_some() {
                return;
            }
        }
    }
    paint();
}

/// With the siren on, the cars in front pull over to the right for a few seconds, then go on.
fn clear_the_way(g: &Game<'_>, s: &mut Els, car: &Vehicle<'_>, now: u64) -> Result<()> {
    // Done yielding: back to driving.
    let mut i = 0;
    while i < s.yielding.len() {
        let (h, since) = s.yielding[i];
        if now.saturating_sub(since) > 8000 {
            if let Some(v) = g.vehicle_from_handle(h) {
                if let Some(d) = game_commands::driver_of(&v) {
                    let _ = d.cruise(&v, 12.0, DrivingStyle::NORMAL);
                }
            }
            s.yielding.swap_remove(i);
        } else {
            i += 1;
        }
    }
    if !(s.siren && s.stage == 3) || now.saturating_sub(s.last_yield) < 900 {
        return Ok(());
    }
    s.last_yield = now;
    let [right, forward, _] = car.basis()?;
    let here = car.position()?;
    let me = g.player()?.handle()?;
    for v in g.nearby_vehicles(50.0)? {
        let Ok(h) = v.handle() else { continue };
        if Some(h) == s.car || s.yielding.iter().any(|(y, _)| *y == h) || s.yielding.len() >= 12 {
            continue;
        }
        // Moving, ahead of you, about in your lane, someone else at the wheel.
        let Some(driver) = game_commands::driver_of(&v) else { continue };
        if driver.handle().ok() == Some(me) || v.speed().unwrap_or(0.0) < 2.0 {
            continue;
        }
        let d = v.position()? - here;
        let (ahead, aside) = (d.dot(forward), d.dot(right));
        if !(4.0..=50.0).contains(&ahead) || aside.abs() > 6.0 {
            continue;
        }
        let [vr, vf, _] = v.basis()?;
        let spot = v.position()? + vf * 16.0 + vr * 3.6;
        let speed = (v.speed()? * 0.6).max(5.0);
        if driver.drive_to(&v, spot, speed, DrivingStyle::NORMAL, 3.0).is_ok() {
            s.yielding.push((h, now));
        }
    }
    Ok(())
}

// --- The control panel ----------------------------------------------------------------------

const PANEL_W: u32 = 720;
const PANEL_H: u32 = 104;

/// Keeps the panel at the bottom of the screen up to date while you're in the car.
fn panel(g: &Game<'_>, s: &mut Els, inside: bool) -> Result<()> {
    // A new picture ready: swap it in.
    if let Some((tex, h)) = s.pending {
        if tex.is_ready(g) || tex.failed(g) {
            s.pending = None;
            if let Some(d) = tex.dict(g) {
                g.show_image(PANEL_ID, d, h, panel_rect())?;
                if let Some((old, _)) = s.panel.replace((tex, h)) {
                    old.release(g);
                }
            } else {
                tex.release(g);
            }
        }
    }
    let show = inside && !s.hide_panel;
    if !show {
        if s.panel.is_some() {
            g.hide_image(PANEL_ID);
            if let Some((t, _)) = s.panel.take() {
                t.release(g);
            }
        }
        return Ok(());
    }
    if (s.panel_dirty || s.panel.is_none()) && s.pending.is_none() {
        s.panel_dirty = false;
        s.panel_serial = s.panel_serial.wrapping_add(1);
        let img = draw_panel(s);
        let name = format!("teneight_els_{}_{:x}", s.panel_serial, g.now_ms());
        let tex = g.create_texture(&name, img.width, img.height, &img.rgba)?;
        s.pending = Some((tex, hash(&name)));
    }
    Ok(())
}

fn panel_rect() -> ImageRect {
    ImageRect { x: 960.0 - PANEL_W as f32 * 0.5, y: 1080.0 - PANEL_H as f32 - 36.0, width: PANEL_W as f32, height: PANEL_H as f32 }
}

/// The control head: stage buttons, the siren and its tone, the horn, the extra lights, the
/// pattern.
fn draw_panel(s: &Els) -> Image {
    let mut img = Image::new(PANEL_W, PANEL_H);
    fill(&mut img, 0, 0, PANEL_W, PANEL_H, [16, 20, 26], 235);
    fill(&mut img, 0, 0, PANEL_W, 3, [200, 162, 74], 255);
    let mut t = Slot::text(14.0, 14.0, 10.0, Style::Bold);
    t.spacing = 0.2;
    card::print(&mut img, &t, "TENEIGHT ELS", [200, 162, 74]);
    let mut t = Slot::text(PANEL_W as f32 - 14.0, 14.0, 10.0, Style::Semibold);
    t.right = true;
    t.spacing = 0.12;
    card::print(&mut img, &t, &format!("PATTERN  {}", PATTERNS[s.pattern].name), [150, 160, 176]);

    let tone = Tone::SIRENS[s.tone].name();
    let buttons: [(String, bool, [u8; 3]); 8] = [
        ("STAGE 1".into(), s.stage >= 1, AMBER),
        ("STAGE 2".into(), s.stage >= 2, RED),
        ("STAGE 3".into(), s.stage >= 3, BLUE),
        (format!("SIREN {tone}"), s.siren, RED),
        ("HORN".into(), s.horn, AMBER),
        ("CRUISE".into(), s.cruise, BLUE),
        ("TAKEDN".into(), s.takedown, WHITE),
        ("SCENE".into(), s.scene, WHITE),
    ];
    let (x0, y0, gap) = (14u32, 38u32, 6u32);
    let widths = [66u32, 66, 66, 118, 56, 64, 64, 60];
    let mut x = x0;
    for ((label, on, rgb), w) in buttons.iter().zip(widths) {
        let (bg, fg) = if *on { (*rgb, if *rgb == WHITE || *rgb == AMBER { [20, 20, 20] } else { [255, 255, 255] }) } else { ([38, 44, 54], [140, 148, 160]) };
        fill(&mut img, x, y0, w, 44, bg, 255);
        let mut b = Slot::text((x + w / 2) as f32, (y0 + 16) as f32, 10.0, Style::Bold);
        b.center = true;
        b.w = w as f32 - 8.0;
        card::print(&mut img, &b, label, fg);
        x += w + gap;
    }
    let mut k = Slot::text(14.0, 90.0, 8.0, Style::Regular);
    k.spacing = 0.08;
    card::print(&mut img, &k, "J STAGE  G SIREN  1-4 TONE  5 HORN  N PATTERN  , CRUISE  . TAKEDOWN  - SCENE  SHIFT+, . - SIGNALS/HAZARDS  CTRL+J ALL OFF", [110, 118, 130]);
    img
}

fn fill(img: &mut Image, x: u32, y: u32, w: u32, h: u32, rgb: [u8; 3], a: u8) {
    for py in y..(y + h).min(img.height) {
        for px in x..(x + w).min(img.width) {
            let o = ((py * img.width + px) * 4) as usize;
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = a;
        }
    }
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
