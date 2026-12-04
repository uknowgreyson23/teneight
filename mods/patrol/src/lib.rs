//! TenEight.Patrol: the patrol car.
//!
//! On duty, press K and your car is parked next to you with a blip on the map. Press K again
//! when you've left it somewhere and it's brought back (the old one goes); near it, K just says
//! where it is.
//!
//! The game has no single "police car" model, so the car is a list of names to look for, the
//! first one the game has wins (`car` in TenEight.Patrol.toml, `|` between names, or a model hash
//! `0x...`). The log lists the vehicles that look like police ones the first time K is used.

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::{Args, Blip, BlipType, Game, Key, Mod, Model, Result, ScriptHandle, Vec3, VehicleModel};

zrox::register!(register);

/// Closer than this and K doesn't bring a new car.
const NEAR_M: f32 = 45.0;

struct Config {
    car: String,
    blip: bool,
    /// Park it on the nearest road (a NativeDB command; see shared/game_commands.rs).
    game_commands: bool,
    need_duty: bool,
}

#[derive(Default)]
struct State {
    car: Option<ScriptHandle>,
    blip: Option<Blip>,
    listed: bool,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Brings your patrol car");

    let cfg = Rc::new(Config {
        car: m
            .setting("car")
            .unwrap_or("Police Cruiser|Police Interceptor|Sheriff Cruiser|Police|Sheriff")
            .to_string(),
        blip: m.setting_bool("blip").unwrap_or(true),
        game_commands: m.setting_bool("game_commands").unwrap_or(true),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State::default()));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("patrol_car", Key::K, move |g| bring(g, &c, &s));

    // Other parts (TenEight.Detain) ask where the car is.
    let s = state.clone();
    m.export("car_position", "Where the patrol car is (a position), nothing if there's none", move |g, _| {
        let st = s.borrow();
        let at = st.car.and_then(|h| g.vehicle_from_handle(h)).and_then(|v| v.position().ok());
        Ok(match at {
            Some(p) => Args::new().with(p),
            None => Args::new(),
        })
    });

    let s = state.clone();
    m.on_unload(move |g| {
        if let Some(b) = s.borrow_mut().blip.take() {
            let _ = g.remove_blip(b);
        }
        Ok(())
    });
}

fn bring(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;
    let here = me.position()?;

    // The car we brought last time, if it's still around.
    let old = state.borrow().car.and_then(|h| g.vehicle_from_handle(h));
    if let Some(v) = &old {
        let d = v.position().map_or(f32::MAX, |p| p.distance(here));
        if d < NEAR_M {
            return g.notify(&format!("Your patrol car is {} m away.", d as u32));
        }
    }

    if !state.borrow().listed {
        state.borrow_mut().listed = true;
        list_police_looking(g);
    }
    let Some(pick) = pick_model(g, &cfg.car) else {
        zrox::log!("patrol car: none of \"{}\" is a vehicle the game has", cfg.car);
        return g.notify("No patrol car found: set car in TenEight.Patrol.toml (see the log).");
    };

    // On the nearest road a little ahead, the way the road runs; with no road close by (or the
    // command off), six metres ahead and three to the right, facing the way you are.
    let heading = me.heading()?;
    let ahead = me.ahead(1.0)? - here;
    let right = Vec3::new(ahead.y, -ahead.x, 0.0);
    let road = if cfg.game_commands { game_commands::road_near(g, here + ahead * 10.0, 60.0) } else { None };
    let (at, heading) = match road {
        Some((p, h)) => {
            zrox::log!("patrol car: on the road at ({:.1}, {:.1}, {:.1}), {} m from you", p.x, p.y, p.z, p.distance(here) as u32);
            (p + Vec3::new(0.0, 0.0, 0.5), h)
        }
        None => {
            if cfg.game_commands {
                zrox::log!("patrol car: no road within 60 m; parked next to you");
            }
            (here + ahead * 6.0 + right * 3.0 + Vec3::new(0.0, 0.0, 0.5), heading)
        }
    };
    // While the model streams in this returns ModelStreaming and Z-ROX runs the action again.
    let car = g.spawn_vehicle(pick.model, at, heading)?;
    let handle = car.handle()?;

    // Only now that the new one is out: the old one goes, wherever it is.
    let old_blip = state.borrow_mut().blip.take();
    if let Some(b) = old_blip {
        let _ = g.remove_blip(b);
    }
    if let Some(v) = old {
        if v.driver().ok().flatten().is_none() {
            let _ = v.entity().delete();
        }
    }

    if cfg.blip {
        if let Ok(b) = g.add_blip_on_vehicle(BlipType::CAR, &car) {
            let _ = g.set_blip_name(b, "Patrol car");
            let _ = g.set_blip_style(b, BlipType::BLUE, true);
            state.borrow_mut().blip = Some(b);
        }
    }
    state.borrow_mut().car = Some(handle);

    // The game finishes setting a new vehicle up over the next frames: start it after that.
    g.after(600, move |g| {
        if let Some(v) = g.vehicle_from_handle(handle) {
            let _ = v.set_engine_on(true, true, false);
            let _ = v.set_dirt(0.0);
        }
        Ok(())
    });

    zrox::log!("patrol car: {} ({})", pick.label(), pick.model);
    g.notify(&format!("Patrol car: {}.", pick.label()))?;
    g.emit("teneight.patrol_car", Args::new().with(pick.label().as_str()))?;
    Ok(())
}

/// The first name in `names` (`|` between them) the game has a vehicle for, or a model hash.
fn pick_model(g: &Game<'_>, names: &str) -> Option<VehicleModel> {
    let all = g.vehicle_models();
    for name in names.split('|').map(str::trim).filter(|n| !n.is_empty()) {
        if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
            if let Ok(h) = u64::from_str_radix(hex, 16) {
                if let Some(v) = all.iter().find(|v| v.model.hash() == h) {
                    return Some(v.clone());
                }
                return Some(VehicleModel { model: Model::from_hash(h), name: String::new(), make: String::new() });
            }
            continue;
        }
        if let Some(v) = zrox::catalog::search(&all, name).into_iter().next() {
            return Some(v.clone());
        }
    }
    None
}

/// Writes the vehicles whose names sound like law enforcement to the log, to pick from.
fn list_police_looking(g: &Game<'_>) {
    const WORDS: [&str; 7] = ["police", "sheriff", "patrol", "trooper", "riot", "pursuit", "interceptor"];
    let found: Vec<String> = g
        .vehicle_models()
        .into_iter()
        .filter(|v| {
            let l = v.label().to_lowercase();
            WORDS.iter().any(|w| l.contains(w))
        })
        .map(|v| format!("{} ({})", v.label(), v.model))
        .collect();
    if found.is_empty() {
        zrox::log!("patrol car: no vehicle names with police words in them");
    } else {
        zrox::log!("patrol car: police-looking vehicles: {}", found.join(", "));
    }
    // Every one, for picking another (the game's police drive ordinary models in police paint).
    let all: Vec<String> = g.vehicle_models().into_iter().map(|v| format!("{} ({})", v.label(), v.model)).collect();
    zrox::log!("patrol car: all {} vehicles: {}", all.len(), all.join(", "));
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
