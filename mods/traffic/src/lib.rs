//! TenEight.Traffic: traffic stops.
//!
//! On duty, driving:
//!
//! - **T** behind a car pulls it over. The driver pulls onto the right-hand shoulder a little way
//!   ahead, stops and turns the engine off. Now and then one floors it instead (`run_percent`).
//! - Walk up to the window: **I** (TenEight.IdCheck) asks for their license as usual.
//! - **T** next to the car orders the driver out; they stand by the car with their hands up.
//!   **T** again sends them back in. Out of the car, **U** (TenEight.Detain) detains them.
//! - **Y** writes them a ticket and **Shift+Y** lets them off with a warning; either way they
//!   get back in and drive off.
//! - **T** in your car during a stop calls it off.
//!
//! Every stop has a reason (speeding, a broken tail light, ...) and a ticket a fine to go with it.
//! Other mods hear `teneight.pulled_over` (reason), `teneight.stop_fled` and
//! `teneight.stop_ended` (`ticket` or `warning`, the fine).

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

use alloc::format;
use alloc::rc::Rc;
use core::cell::RefCell;

use zrox::{Args, Blip, BlipType, Chord, DrivingStyle, Flow, Gait, Game, Key, Mod, Ped, Result, ScriptHandle, Seat, TaskId, Vec3, Vehicle};

zrox::register!(register);

/// What they were pulled over for, and the fine on the ticket (dollars).
const REASONS: &[(&str, u32)] = &[
    ("speeding", 180),
    ("speeding", 240),
    ("running a red light", 260),
    ("a broken tail light", 95),
    ("no seatbelt", 120),
    ("expired tags", 140),
    ("rolling through a stop sign", 160),
    ("following too closely", 150),
    ("being on the phone while driving", 200),
    ("no turn signal", 90),
    ("driving without headlights", 110),
    ("reckless driving", 420),
];

struct Config {
    ahead: f32,
    pull_distance: f32,
    run_percent: u64,
    need_duty: bool,
    game_commands: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Driving to the shoulder.
    PullingOver,
    /// Stopped, driver at the wheel.
    Stopped,
    /// The driver is out, by the car.
    Out,
    /// They took off.
    Fled,
}

struct Stop {
    car: ScriptHandle,
    driver: ScriptHandle,
    reason: (&'static str, u32),
    phase: Phase,
    blip: Option<Blip>,
    watch: Option<TaskId>,
    /// Where they were told to stop.
    spot: Vec3,
    /// When the stop began (ms).
    since: u64,
}

#[derive(Default)]
struct State {
    stop: Option<Stop>,
    dice: u64,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Traffic stops: pull a car over, ticket or warning");

    let cfg = Rc::new(Config {
        ahead: m.setting_u64("reach_m").map_or(45.0, |r| r.clamp(10, 120) as f32),
        pull_distance: m.setting_u64("pull_over_m").map_or(30.0, |r| r.clamp(5, 100) as f32),
        run_percent: m.setting_u64("run_percent").map_or(10, |p| p.min(100)),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        game_commands: m.setting_bool("game_commands").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State { stop: None, dice: 0x9E37_79B9_7F4A_7C15 }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("pull_over", Key::T, move |g| press(g, &c, &s));
    let (c, s) = (cfg.clone(), state.clone());
    m.action("ticket", Key::Y, move |g| finish(g, &c, &s, true));
    let (c, s) = (cfg.clone(), state.clone());
    m.action("warning", Chord::new(Key::Y).shift(), move |g| finish(g, &c, &s, false));

    let s = state.clone();
    m.export("stopped", "Whether a traffic stop is going on", move |_, _| Ok(Args::new().with(s.borrow().stop.is_some())));

    let (c, s) = (cfg.clone(), state.clone());
    m.on_unload(move |g| {
        end(g, &c, &s, false);
        Ok(())
    });
}

fn press(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;
    let in_car = me.vehicle()?.is_some();

    let current = state.borrow().stop.as_ref().map(|s| (s.car, s.driver, s.phase));
    if let Some((car_h, driver_h, phase)) = current {
        let (Some(car), Some(driver)) = (g.vehicle_from_handle(car_h), g.ped_from_handle(driver_h).filter(|p| p.is_alive())) else {
            end(g, cfg, state, false);
            return g.notify("The stop is over: the car or the driver is gone.");
        };
        if in_car {
            end(g, cfg, state, true);
            return g.help_text("Stop called off.", 3000);
        }
        if me.position()?.distance(car.position()?) > 8.0 {
            return g.notify("Walk up to the car first.");
        }
        return match phase {
            // Caught up with a runner, or they're slow to stop: they give up here.
            Phase::Fled | Phase::PullingOver => {
                if car.speed()? > 1.5 {
                    return g.notify("They're still moving.");
                }
                settle(g, cfg, state, &car, &driver)?;
                order_out(g, cfg, state, &car, &driver)
            }
            Phase::Stopped => order_out(g, cfg, state, &car, &driver),
            Phase::Out => back_in(g, state, &car, &driver),
        };
    }

    let Some(mine) = me.vehicle()? else {
        return g.notify("Get in your car and pull up behind someone.");
    };
    let Some((car, driver)) = car_ahead(g, &mine, cfg.ahead)? else {
        return g.notify("No car in front of you to pull over.");
    };
    let (car_h, driver_h) = (car.handle()?, driver.handle()?);
    let here = me.position()?;
    state.borrow_mut().dice ^= (u64::from(here.x.to_bits()) << 21 ^ u64::from(here.y.to_bits())) | 1;
    let reason = REASONS[(roll(state) % REASONS.len() as u64) as usize];
    let blip = g.add_blip_on_vehicle(BlipType::CAR, &car).ok();

    if roll(state) % 100 < cfg.run_percent {
        driver.flee_from(&me.entity())?;
        state.borrow_mut().stop = Some(Stop {
            car: car_h,
            driver: driver_h,
            reason,
            phase: Phase::Fled,
            blip,
            watch: None,
            spot: here,
            since: g.now_ms(),
        });
        zrox::log!("traffic stop: they ran");
        g.help_text("They're not stopping! Stay on them. T next to the car once it's stopped.", 6000)?;
        return g.emit("teneight.stop_fled", Args::new());
    }

    // The right-hand shoulder a little way ahead of them.
    let [right, forward, _] = car.basis()?;
    let at = car.position()?;
    let spot = at + forward * cfg.pull_distance + right * 3.5;
    if cfg.game_commands {
        game_commands::keep_calm(g, &driver, true);
    }
    driver.drive_to(&car, spot, 9.0, DrivingStyle::NORMAL, 3.0)?;

    let (c, s) = (cfg.clone(), state.clone());
    let watch = g.every(400, move |g| watch_stop(g, &c, &s));
    state.borrow_mut().stop = Some(Stop { car: car_h, driver: driver_h, reason, phase: Phase::PullingOver, blip, watch: Some(watch), spot, since: g.now_ms() });
    zrox::log!("traffic stop: {}", reason.0);
    g.help_text(&format!("Pulling them over for {}.", reason.0), 4000)?;
    g.emit("teneight.pulled_over", Args::new().with(reason.0))
}

/// The closest car in front of `mine`, more or less in its lane, with someone at the wheel.
fn car_ahead<'g>(g: &'g Game<'_>, mine: &Vehicle<'_>, reach: f32) -> Result<Option<(Vehicle<'g>, Ped<'g>)>> {
    let [right, forward, _] = mine.basis()?;
    let here = mine.position()?;
    let me = g.player()?.handle()?;
    let mut best: Option<(f32, Vehicle<'g>, Ped<'g>)> = None;
    for v in g.nearby_vehicles(reach)? {
        let Some(driver) = game_commands::driver_of(&v) else { continue };
        if driver.handle().ok() == Some(me) {
            continue;
        }
        let d = v.position()? - here;
        let (ahead, aside) = (d.dot(forward), d.dot(right));
        if ahead < 3.0 || ahead > reach || aside.abs() > 4.5 {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _, _)| ahead < *b) {
            best = Some((ahead, v, driver));
        }
    }
    Ok(best.map(|(_, v, p)| (v, p)))
}

/// Keeps an eye on the stop: has the car stopped yet, or did it take off.
fn watch_stop(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<Flow> {
    let Some((car_h, driver_h, phase, spot, since, reason)) =
        state.borrow().stop.as_ref().map(|s| (s.car, s.driver, s.phase, s.spot, s.since, s.reason))
    else {
        return Ok(Flow::Stop);
    };
    let (Some(car), Some(driver)) = (g.vehicle_from_handle(car_h), g.ped_from_handle(driver_h).filter(|p| p.is_alive())) else {
        end(g, cfg, state, false);
        return Ok(Flow::Stop);
    };
    let speed = car.speed()?;
    match phase {
        Phase::PullingOver => {
            let there = car.position()?.distance(spot) < 9.0;
            let waited = g.now_ms().saturating_sub(since);
            // At the spot and stopped, or stopped for long enough anywhere after a while.
            if speed < 0.8 && (there || waited > 12_000) || waited > 30_000 {
                settle(g, cfg, state, &car, &driver)?;
                g.help_text(
                    &format!(
                        "Pulled over for {}. Walk up: I asks for their license, T orders them out, Y writes a ticket, Shift+Y a warning.",
                        reason.0
                    ),
                    9000,
                )?;
            }
            Ok(Flow::Continue)
        }
        // Stopped, but driving off after all.
        Phase::Stopped if speed > 4.0 => {
            if let Some(s) = state.borrow_mut().stop.as_mut() {
                s.phase = Phase::Fled;
            }
            g.help_text("They're taking off!", 4000)?;
            g.emit("teneight.stop_fled", Args::new())?;
            Ok(Flow::Continue)
        }
        _ => Ok(Flow::Continue),
    }
}

/// Stopped for good: engine off, sitting there.
fn settle(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, car: &Vehicle<'_>, driver: &Ped<'_>) -> Result<()> {
    driver.clear_tasks()?;
    car.set_engine_on(false, false, true)?;
    if cfg.game_commands {
        game_commands::keep_calm(g, driver, true);
    }
    if let Some(s) = state.borrow_mut().stop.as_mut() {
        s.phase = Phase::Stopped;
    }
    Ok(())
}

fn order_out(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, car: &Vehicle<'_>, driver: &Ped<'_>) -> Result<()> {
    let me = g.player()?;
    let car_h = car.handle()?;
    let hands = cfg.game_commands;
    let me_h = me.handle()?;
    g.task_sequence(driver)?
        .then_until(
            move |g, p| match g.vehicle_from_handle(car_h) {
                Some(v) => p.leave_vehicle(&v).map(Some),
                None => Ok(None),
            },
            |_, p| p.vehicle().ok().flatten().is_none(),
        )
        .then(move |g, p| {
            let Some(cop) = g.ped_from_handle(me_h) else { return Ok(None) };
            if hands && game_commands::hands_up(g, p, -1, Some(&cop)) {
                Ok(None)
            } else {
                p.face(&cop.entity(), None).map(Some)
            }
        })
        .step_timeout(15_000)
        .start();
    if let Some(s) = state.borrow_mut().stop.as_mut() {
        s.phase = Phase::Out;
    }
    g.help_text("Step out of the car, please. U detains them, T sends them back in, Y writes the ticket.", 6000)
}

fn back_in(g: &Game<'_>, state: &Rc<RefCell<State>>, car: &Vehicle<'_>, driver: &Ped<'_>) -> Result<()> {
    driver.clear_tasks()?;
    driver.enter_vehicle(car, Seat::Driver, Gait::Walk, Some(20_000))?;
    if let Some(s) = state.borrow_mut().stop.as_mut() {
        s.phase = Phase::Stopped;
    }
    g.help_text("Back in the car.", 3000)
}

/// Y (ticket) and Shift+Y (warning): the stop ends and they drive on.
fn finish(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>, ticket: bool) -> Result<()> {
    let Some((car_h, reason, phase)) = state.borrow().stop.as_ref().map(|s| (s.car, s.reason, s.phase)) else {
        return g.notify("No traffic stop going on (T behind a car starts one).");
    };
    if phase == Phase::Fled || phase == Phase::PullingOver {
        return g.notify("They haven't stopped yet.");
    }
    if let Some(car) = g.vehicle_from_handle(car_h) {
        if g.player()?.position()?.distance(car.position()?) > 15.0 {
            return g.notify("Walk back to the car first.");
        }
    }
    let line = if ticket {
        format!("Ticket written for {}: ${}. They're on their way.", reason.0, reason.1)
    } else {
        format!("Let off with a warning for {}. They're on their way.", reason.0)
    };
    end(g, cfg, state, true);
    g.help_text(&line, 5000)?;
    let fine = if ticket { reason.1 } else { 0 };
    g.emit("teneight.stop_ended", Args::new().with(if ticket { "ticket" } else { "warning" }).with(fine as i64))
}

/// Ends the stop. With `drive_on` the driver goes back to the car (unless TenEight.Detain has
/// them) and drives off.
fn end(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, drive_on: bool) {
    let Some(stop) = state.borrow_mut().stop.take() else { return };
    if let Some(t) = stop.watch {
        g.cancel(t);
    }
    if let Some(b) = stop.blip {
        let _ = g.remove_blip(b);
    }
    let (Some(car), Some(driver)) = (g.vehicle_from_handle(stop.car), g.ped_from_handle(stop.driver).filter(|p| p.is_alive())) else {
        return;
    };
    if cfg.game_commands {
        game_commands::keep_calm(g, &driver, false);
    }
    if !drive_on || stop.phase == Phase::Fled {
        return;
    }
    let in_car = driver.vehicle().ok().flatten().is_some();
    if !in_car && detained(g) {
        // Detain has them now; the car stays where it is.
        return;
    }
    let _ = car.set_engine_on(true, false, false);
    let _ = driver.clear_tasks();
    let car_h = stop.car;
    if in_car {
        let _ = driver.cruise(&car, 11.0, DrivingStyle::NORMAL);
    } else if let Ok(seq) = g.task_sequence(&driver) {
        seq.then_until(
            move |g, p| match g.vehicle_from_handle(car_h) {
                Some(v) => p.enter_vehicle(&v, Seat::Driver, Gait::Walk, Some(20_000)).map(Some),
                None => Ok(None),
            },
            |_, p| p.vehicle().ok().flatten().is_some(),
        )
        .then(move |g, p| {
            if let Some(v) = g.vehicle_from_handle(car_h) {
                let _ = v.set_engine_on(true, false, false);
                p.cruise(&v, 11.0, DrivingStyle::NORMAL)?;
            }
            Ok(None)
        })
        .step_timeout(25_000)
        .start();
    }
}

/// Whether TenEight.Detain is holding someone.
fn detained(g: &Game<'_>) -> bool {
    g.call_export("teneight-detain", "held", &Args::new()).ok().and_then(|a| a.bool(0)).unwrap_or(false)
}

/// 0.. from a xorshift kept in the state.
fn roll(state: &Rc<RefCell<State>>) -> u64 {
    let mut st = state.borrow_mut();
    let mut x = st.dice;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    st.dice = x;
    x
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
