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
const NEAR_M: f32 = 12.0;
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
    let player_car = g.player().ok()?.vehicle().ok()?.and_then(|v| v.handle().ok());
    let cars = g.nearby_vehicles(TAKE_M).ok()?;
    for v in cars {
        if v.model().ok() != Some(model) || v.handle().ok() == player_car {
            continue;
        }
        let Ok(inside) = v.occupants() else { continue };
        if inside.is_empty() || !inside.iter().any(|(_, p)| game_commands::is_cop(g, p)) {
            continue;
        }
        let from = v.position().map_or(0.0, |p| p.distance(at));
        // Everyone out (v0.3.9 only took out the COP group, and the game's delete refused some:
        // the car came with people in it). A car that can't be emptied is left alone.
        let Ok(left) = game_commands::empty_vehicle(g, &v) else { continue };
        if left > 0 {
            zrox::log!("patrol car: {left} still in the police car {} m away: not taken", from as u32);
            continue;
        }
        game_commands::keep_vehicle(g, &v);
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
fn save_this_car(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    let me = g.player()?;
    let Some(car) = me.vehicle()? else {
        return g.notify("Get in the car you want as your patrol car, then press Shift+K.");
    };
    // This very car is the patrol car now (kept, with its blip): K and going on duty use it while
    // it's there, livery and all, instead of making a plain one.
    adopt(g, cfg, state, &car);
    let model = car.model()?;
    let items: Vec<u32> = car.custom_items().map(|v| v.into_iter().filter(|i| i.installed).map(|i| i.hash).collect()).unwrap_or_default();
    let text = items.iter().map(|h| format!("{h:08x}")).collect::<Vec<_>>().join(";");
    let store = g.store();
    store.set("police_model", format!("{:#018x}", model.hash()))?;
    store.set("police_items", &text)?;
    store.save()?;
    let name = g.vehicle_models().into_iter().find(|v| v.model == model).map(|v| v.label()).unwrap_or_else(|| String::from("this car"));
    zrox::log!("patrol car: saved your car: {name} ({model}) with {} items ({text})", items.len());
    g.notify(&format!("This {name} is your patrol car now (blip on the map). Going on duty or K brings it to you."))
}

/// Makes `car` the patrol car: kept by the game, a blip on it, the old blip gone.
fn adopt(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, car: &zrox::Vehicle<'_>) {
    let Ok(h) = car.handle() else { return };
    game_commands::keep_vehicle(g, car);
    let old_blip = state.borrow_mut().blip.take();
    if let Some(b) = old_blip {
        let _ = g.remove_blip(b);
    }
    if cfg.blip {
        if let Ok(b) = g.add_blip_on_vehicle(BlipType::CAR, car) {
            let _ = g.set_blip_name(b, "Patrol car");
            let _ = g.set_blip_style(b, BlipType::BLUE, true);
            state.borrow_mut().blip = Some(b);
        }
    }
    state.borrow_mut().car = Some(h);
    // Remembered for the rest of this game: "Go on duty" loads the mods again, which forgets.
    let store = g.store();
    if store.set("car_handle", format!("{:x}:{:x}", h.0[0], h.0[1])).is_ok() {
        let _ = store.save();
    }
}

/// The patrol car from before the mods were loaded again, if it's still in the game (same model).
fn remembered<'g>(g: &'g Game<'_>) -> Option<zrox::Vehicle<'g>> {
    let text = g.store().get("car_handle")?;
    let (a, b) = text.trim().split_once(':')?;
    let h = ScriptHandle([u64::from_str_radix(a, 16).ok()?, u64::from_str_radix(b, 16).ok()?]);
    let v = g.vehicle_from_handle(h)?;
    let (model, _) = learned(g)?;
    (v.model().ok()? == model).then_some(v)
}

/// Ctrl+K: the patrol car repaired, cleaned and filled up, if you're in it or near it.
fn repair(g: &Game<'_>, state: &Rc<RefCell<State>>) -> Result<()> {
    let me = g.player()?;
    let here = me.position()?;
    let car = match me.vehicle()? {
        Some(v) => Some(v),
        None => state.borrow().car.and_then(|h| g.vehicle_from_handle(h)).filter(|v| v.position().map_or(false, |p| p.distance(here) < 15.0)),
    };
    let Some(car) = car else { return g.notify("Be in or next to your patrol car to fix it.") };
    game_commands::fix_vehicle(g, &car);
    let _ = car.set_dirt(0.0);
    g.notify("Patrol car repaired and cleaned.")
}

#[derive(Default)]
struct State {
    car: Option<ScriptHandle>,
    pending: Option<ScriptHandle>,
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
    let (c, s) = (cfg.clone(), state.clone());
    m.on_start(move |g| {
        // The patrol car from before the mods were loaded again: its blip back on.
        if let Some(v) = remembered(g) {
            adopt(g, &c, &s, &v);
            zrox::log!("patrol car: still here from before");
        }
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
    let (c, s) = (cfg.clone(), state.clone());
    m.action("save_this_car", Chord::new(Key::K).shift(), move |g| save_this_car(g, &c, &s));

    let s = state.clone();
    m.action("repair_car", Chord::new(Key::K).ctrl(), move |g| repair(g, &s));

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

fn bring(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    if state.borrow().pending.is_some() {
        return g.notify("Your patrol car is being prepared.");
    }
    let me = g.player()?;
    let here = me.position()?;

    // The car we brought last time, if it's still around (or the one from before the mods were
    // loaded again).
    if state.borrow().car.is_none() {
        if let Some(v) = remembered(g) {
            adopt(g, cfg, state, &v);
        }
    }
    let old = state.borrow().car.and_then(|h| g.vehicle_from_handle(h));
    // In a car of the saved patrol model (the one Shift+K saved, police livery and all): that
    // very car is the patrol car, nothing is spawned.
    if let Some(v) = me.vehicle()? {
        let mine = learned(g).is_some_and(|(m, _)| v.model().ok() == Some(m));
        if old.as_ref().and_then(|o| o.handle().ok()) == v.handle().ok() {
            return g.notify("You're in your patrol car.");
        }
        if mine {
            adopt(g, cfg, state, &v);
            zrox::log!("patrol car: the car you're in is the patrol car");
            return g.notify("The car you're in is your patrol car.");
        }
    }

    if let Some(v) = &old {
        let d = v.position().map_or(f32::MAX, |p| p.distance(here));
        if d < NEAR_M && matches!(game_commands::empty_vehicle(g, v), Ok(0)) {
            zrox::log!("patrol car: confirmed empty, {} m away", d as u32);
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
    // The patrol car you already have (the one you saved with Shift+K, or brought before), left
    // somewhere: that same car is brought to you, not swapped for a new one.
    if let Some(v) = &old {
        if v.driver()?.is_none() && matches!(game_commands::empty_vehicle(g, v), Ok(0)) {
            let e = v.entity();
            if e.set_position(at).is_ok() {
                let _ = e.set_heading(heading);
                let _ = e.set_velocity(Vec3::new(0.0, 0.0, 0.0));
                game_commands::keep_vehicle(g, v);
                zrox::log!("patrol car: your patrol car brought to you");
                g.notify("Your patrol car is here.")?;
                return Ok(());
            }
        }
    }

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
    game_commands::keep_vehicle(g, &car);
    state.borrow_mut().pending = Some(handle);
    let previous = state.borrow().car;
    let label = pick.label();
    let cfg = cfg.clone();
    let state = state.clone();
    let mut checks = 0;
    let mut empty_checks = 0;
    g.every(300, move |g| {
        checks += 1;
        let Some(car) = g.vehicle_from_handle(handle) else {
            state.borrow_mut().pending = None;
            g.notify("The patrol car disappeared. Press K to try again.")?;
            return Ok(zrox::Flow::Stop);
        };

        // Let the game initialize passenger slots before accepting the car. A newly
        // created car can report zero seats or gain occupants in its first frames.
        if checks < 3 {
            return Ok(zrox::Flow::Continue);
        }
        if matches!(game_commands::empty_vehicle(g, &car), Ok(0)) {
            empty_checks += 1;
        } else {
            empty_checks = 0;
        }
        if empty_checks < 2 && checks < 12 {
            return Ok(zrox::Flow::Continue);
        }
        state.borrow_mut().pending = None;
        if empty_checks < 2 {
            zrox::log!("patrol car: seat clearance failed for {label}");
            g.notify("Couldn't clear the patrol car. Press K to try again.")?;
            return Ok(zrox::Flow::Stop);
        }

        // A manual Shift+K during setup takes priority over this delivery.
        if state.borrow().car != previous {
            return Ok(zrox::Flow::Stop);
        }
        let _ = car.set_engine_on(true, true, false);
        let _ = car.set_dirt(0.0);
        if !is_real {
            for &item in &paint {
                let _ = car.add_custom_item(item);
            }
        }
        adopt(g, &cfg, &state, &car);

        zrox::log!("patrol car: confirmed empty, delivered {label} ({})", pick.model);
        let message = if is_real {
            format!("Patrol car: a police {label}, brought over.")
        } else if paint.is_empty() {
            format!("Patrol car: {label}. No nearby police version was available.")
        } else {
            format!("Patrol car: {label}, spawned from your saved model.")
        };
        g.notify(&message)?;
        g.emit("teneight.patrol_car", Args::new().with(label.as_str()))?;
        Ok(zrox::Flow::Stop)
    });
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
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
