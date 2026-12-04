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

use zrox::{Args, Blip, BlipType, Chord, Error, Game, Key, Mod, Model, Result, ScriptHandle, Vec3, VehicleModel};

zrox::register!(register);

/// Closer than this and K doesn't bring a new car.
const NEAR_M: f32 = 45.0;
/// How far to look for a real police car to copy.
const LEARN_M: f32 = 120.0;
/// The cars to use until a real police car has been seen. "Police" on its own picked the Brute
/// Police Riot truck in v0.3.1. The Stanier G2 is a plain four-door, the closest to a cruiser.
const DEFAULT_CARS: &str = "Vapid Stanier G2|Bravado '19 Buffalo|Declasse Granger 3600LX|Vapid '98 Stanier";

struct Config {
    car: String,
    blip: bool,
    /// Park it on the nearest road (a NativeDB command; see shared/game_commands.rs).
    game_commands: bool,
    need_duty: bool,
    /// Copy real police cars seen on the road.
    learn: bool,
    /// Bring the car when you go on duty.
    on_duty: bool,
    /// Take a real police car of the patrol car model from near you, if there is one.
    take_real: bool,
}

/// How long after going on duty the car comes: the uniform change (a new ped) comes first.
const ON_DUTY_DELAY_MS: u64 = 6000;

/// How far to look for a real police car to take as the patrol car.
const TAKE_M: f32 = 250.0;

/// The nearest real police car of `model` (one of the game's police at the wheel or inside, not
/// the helicopter, not yours): its officers are taken out and it's put on the road at `at`, facing
/// `heading`.
fn take_real_police_car<'g>(g: &'g Game<'_>, model: Model, at: Vec3, heading: f32) -> Option<zrox::Vehicle<'g>> {
    let cars = g.nearby_vehicles(TAKE_M).ok()?;
    for v in cars {
        if v.model().ok() != Some(model) {
            continue;
        }
        let Ok(inside) = v.occupants() else { continue };
        if inside.is_empty() || !inside.iter().any(|(_, p)| game_commands::is_cop(g, p)) {
            continue;
        }
        let from = v.position().map_or(0.0, |p| p.distance(at));
        for (_, p) in inside {
            if game_commands::is_cop(g, &p) {
                let _ = p.entity().delete();
            }
        }
        let e = v.entity();
        if e.set_position(at).is_err() {
            continue;
        }
        let _ = e.set_heading(heading);
        let _ = e.set_velocity(Vec3::new(0.0, 0.0, 0.0));
        zrox::log!("patrol car: took a real police car {} m away (its officers taken out)", from as u32);
        return Some(v);
    }
    zrox::log!("patrol car: no real police car of that model within {TAKE_M} m: a new one");
    None
}

/// Shift+K: the car you're in becomes your patrol car, model and every installed part (paint,
/// livery, light bar ...). K and going on duty bring one like it from then on.
fn save_this_car(g: &Game<'_>) -> Result<()> {
    let me = g.player()?;
    let Some(car) = me.vehicle()? else {
        return g.notify("Get in the car you want as your patrol car, then press Shift+K.");
    };
    let model = car.model()?;
    let items: Vec<u32> = car.custom_items().map(|v| v.into_iter().filter(|i| i.installed).map(|i| i.hash).collect()).unwrap_or_default();
    let text = items.iter().map(|h| format!("{h:08x}")).collect::<Vec<_>>().join(";");
    let store = g.store();
    store.set("police_model", format!("{:#018x}", model.hash()))?;
    store.set("police_items", &text)?;
    store.save()?;
    let name = g.vehicle_models().into_iter().find(|v| v.model == model).map(|v| v.label()).unwrap_or_else(|| String::from("this car"));
    zrox::log!("patrol car: saved your car: {name} ({model}) with {} items ({text})", items.len());
    g.notify(&format!("{name} is your patrol car now: going on duty (or K) brings it."))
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
            .unwrap_or(DEFAULT_CARS)
            .to_string(),
        blip: m.setting_bool("blip").unwrap_or(true),
        game_commands: m.setting_bool("game_commands").unwrap_or(true),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        learn: m.setting_bool("learn_from_police").unwrap_or(true),
        on_duty: m.setting_bool("bring_on_duty").unwrap_or(true),
        take_real: m.setting_bool("take_real_police_car").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State::default()));

    // On duty, every few seconds: is there a real police car about to copy?
    let c = cfg.clone();
    m.on_start(move |g| {
        let c = c.clone();
        g.every(4000, move |g| {
            if c.learn && (!c.need_duty || on_duty(g)) {
                learn(g, &c);
            }
            Ok(zrox::Flow::Continue)
        });
        Ok(())
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.action("patrol_car", Key::K, move |g| bring(g, &c, &s));

    // Shift+K in a car: that car (model, paint and parts) is your patrol car from now on.
    m.action("save_this_car", Chord::new(Key::K).shift(), save_this_car);

    // Going on duty brings the patrol car onto the road near you, once the uniform change is
    // done. The model may need a moment to stream in, so it's tried again for a while.
    let (c, s) = (cfg.clone(), state.clone());
    m.on("teneight.on_duty", move |g, _| {
        if !c.on_duty {
            return Ok(());
        }
        let (c, s) = (c.clone(), s.clone());
        let mut tries = 0;
        g.after(ON_DUTY_DELAY_MS, move |g| {
            let (c, s) = (c.clone(), s.clone());
            g.every(1000, move |g| {
                tries += 1;
                match bring(g, &c, &s) {
                    Err(Error::ModelStreaming) if tries < 30 => Ok(zrox::Flow::Continue),
                    Err(e) => {
                        zrox::log!("patrol car: on duty: {e:?}");
                        Ok(zrox::Flow::Stop)
                    }
                    Ok(()) => Ok(zrox::Flow::Stop),
                }
            });
            Ok(())
        });
        Ok(())
    });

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
    // A real police car seen on the road (model and paint), else the list in the settings.
    learn(g, cfg);
    // The saved car (Shift+K, or one learned from the police) whatever learn_from_police says.
    let learned = learned(g);
    let (pick, paint) = match learned {
        Some((model, items)) => {
            let all = g.vehicle_models();
            let v = all
                .into_iter()
                .find(|v| v.model == model)
                .unwrap_or(VehicleModel { model, name: String::from("Police car"), make: String::new() });
            (v, items)
        }
        None => match pick_model(g, &cfg.car) {
            Some(v) => (v, Vec::new()),
            None => {
                zrox::log!("patrol car: none of \"{}\" is a vehicle the game has", cfg.car);
                return g.notify("No patrol car found: set car in TenEight.Patrol.toml (see the log).");
            }
        },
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
    // A real police car of that model near you first: its livery, light bar and lights are the
    // game's own, which a spawned one doesn't get (the game doesn't tell which parts make the
    // police look). Else a new one. While the model streams in spawn_vehicle returns
    // ModelStreaming and Z-ROX runs the action again.
    let real = if cfg.take_real { take_real_police_car(g, pick.model, at, heading) } else { None };
    let is_real = real.is_some();
    let car = match real {
        Some(v) => v,
        None => g.spawn_vehicle(pick.model, at, heading)?,
    };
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
            // The police paint and parts the real one had.
            let mut put = 0;
            for &h in &paint {
                if v.add_custom_item(h).is_ok() {
                    put += 1;
                }
            }
            if !paint.is_empty() {
                zrox::log!("patrol car: put {put} of {} police items on", paint.len());
            }
            if let Ok(items) = v.custom_items() {
                let on: Vec<String> = items.iter().filter(|i| i.installed).map(|i| format!("{:08x}/{}", i.hash, i.slot)).collect();
                zrox::log!("patrol car: {} items allowed, installed: {}", items.len(), on.join(" "));
            }
        }
        Ok(())
    });

    zrox::log!("patrol car: {} ({})", pick.label(), pick.model);
    if is_real {
        g.notify(&format!("Patrol car: a police {}, brought over.", pick.label()))?;
    } else {
        g.notify(&format!("Patrol car: {}. (No police one near: a plain one.)", pick.label()))?;
    }
    g.emit("teneight.patrol_car", Args::new().with(pick.label().as_str()))?;
    Ok(())
}

/// Looks for a police car near you: a car with one of the game's police (relationship group COP)
/// at the wheel or inside. The first one found is saved, model and installed items (its paint,
/// light bar and so on), and from then on K brings one like it.
fn learn(g: &Game<'_>, cfg: &Config) {
    if !cfg.learn || learned(g).is_some() {
        return;
    }
    let Ok(here) = g.player().and_then(|p| p.position()) else { return };
    for p in g.peds_near(here, LEARN_M) {
        if !p.is_alive() || !game_commands::is_cop(g, &p) {
            continue;
        }
        let Some(car) = p.vehicle().ok().flatten() else { continue };
        let Ok(model) = car.model() else { continue };
        // Not the helicopter.
        if g.vehicle_models().iter().any(|v| v.model == model && v.label().to_lowercase().contains("maverick")) {
            continue;
        }
        let items: Vec<u32> = car.custom_items().map(|v| v.into_iter().filter(|i| i.installed).map(|i| i.hash).collect()).unwrap_or_default();
        let store = g.store();
        let text = items.iter().map(|h| format!("{h:08x}")).collect::<Vec<_>>().join(";");
        if store.set("police_model", format!("{:#018x}", model.hash())).is_ok() && store.set("police_items", &text).is_ok() {
            let _ = store.save();
            zrox::log!("patrol car: learned a real police car: {model} with {} items ({text})", items.len());
            let _ = g.notify("Saw a police car: your patrol car will look like it.");
        }
        return;
    }
}

/// The police car learned from the road, if any.
fn learned(g: &Game<'_>) -> Option<(Model, Vec<u32>)> {
    let store = g.store();
    let m = store.get("police_model")?;
    let hex = m.trim().trim_start_matches("0x");
    let model = Model::from_hash(u64::from_str_radix(hex, 16).ok().filter(|&h| h != 0)?);
    let items = store
        .get("police_items")
        .map(|t| t.split(';').filter_map(|h| u32::from_str_radix(h.trim(), 16).ok()).collect())
        .unwrap_or_default();
    Some((model, items))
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
