//! TenEight.Detain: stop people and take them in.
//!
//! On duty, next to someone:
//!
//! - **U** "Police, stop right there": they stop and keep their eyes on you. Now and then one
//!   runs instead (`run_percent`).
//! - **U** again: detained. They walk a step behind you wherever you go.
//! - **U** next to a car (yours from TenEight.Patrol, or any with a free seat): they get in the
//!   back.
//! - **L** lets them go, out of the car first if they're in one.
//!
//! I (TenEight.IdCheck) still works on whoever you've stopped. Other mods hear
//! `teneight.stopped`, `teneight.detained`, `teneight.in_car` and `teneight.released`.

#![no_std]

extern crate alloc;

use alloc::rc::Rc;
use core::cell::RefCell;

use zrox::{Args, Flow, Gait, Game, Key, Mod, Ped, Result, ScriptHandle, Seat, TaskId, Vec3};

zrox::register!(register);

/// A follow task lasts at most a minute: it's given again this often.
const FOLLOW_AGAIN_MS: u64 = 40_000;

struct Config {
    reach: f32,
    car_reach: f32,
    run_percent: u64,
    need_duty: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hold {
    Stopped,
    Following,
    InCar,
}

struct Held {
    who: ScriptHandle,
    hold: Hold,
    follow: Option<TaskId>,
}

#[derive(Default)]
struct State {
    held: Option<Held>,
    dice: u64,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Stop, detain, put in the car, release");

    let cfg = Rc::new(Config {
        reach: m.setting_u64("reach_m").map_or(6.0, |r| r.clamp(1, 20) as f32),
        car_reach: m.setting_u64("car_reach_m").map_or(10.0, |r| r.clamp(3, 30) as f32),
        run_percent: m.setting_u64("run_percent").map_or(8, |p| p.min(100)),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State { held: None, dice: 0x2545_F491_4F6C_DD1D }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("stop_or_detain", Key::U, move |g| press(g, &c, &s));

    let s = state.clone();
    m.action("let_go", Key::L, move |g| release(g, &s, true));

    let s = state.clone();
    m.export("held", "Whether someone is stopped or detained", move |_, _| {
        Ok(Args::new().with(s.borrow().held.is_some()))
    });

    let s = state.clone();
    m.on_unload(move |g| release(g, &s, false));
}

fn press(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;

    // Someone already held: the next step for them.
    let current = state.borrow().held.as_ref().map(|h| (h.who, h.hold));
    if let Some((who, hold)) = current {
        match g.ped_from_handle(who).filter(|p| p.is_alive()) {
            Some(p) => {
                return match hold {
                    Hold::Stopped => detain(g, state, &p),
                    Hold::Following => into_car(g, cfg, state, &p),
                    Hold::InCar => g.notify("They're in the car. L lets them go."),
                };
            }
            // Gone or down: start over with whoever's next to you.
            None => forget(g, state),
        }
    }

    let here = me.position()?;
    let Some(them) = g.peds_near(here, cfg.reach).into_iter().find(|p| p.is_alive() && p.vehicle().ok().flatten().is_none())
    else {
        return g.notify("Nobody close enough.");
    };
    let who = them.handle()?;

    // Stir where you're standing into the dice, so it isn't the same every game.
    state.borrow_mut().dice ^= (u64::from(here.x.to_bits()) << 21 ^ u64::from(here.y.to_bits())) | 1;
    if roll(state) < cfg.run_percent {
        them.clear_tasks()?;
        them.flee_from(&me.entity())?;
        zrox::log!("stop: they ran");
        g.help_text("They're running!", 3000)?;
        return g.emit("teneight.ran", Args::new());
    }

    them.clear_tasks()?;
    them.face(&me.entity(), None)?;
    state.borrow_mut().held = Some(Held { who, hold: Hold::Stopped, follow: None });
    g.help_text("Police, stop right there. U detains them, L lets them go.", 5000)?;
    g.emit("teneight.stopped", Args::new())
}

fn detain(g: &Game<'_>, state: &Rc<RefCell<State>>, p: &Ped<'_>) -> Result<()> {
    walk_behind(g, p)?;
    let who = p.handle()?;
    // Keep them walking with you: the game ends a follow task after a minute.
    let s = state.clone();
    let task = g.every(FOLLOW_AGAIN_MS, move |g| {
        let still = s.borrow().held.as_ref().is_some_and(|h| h.who == who && h.hold == Hold::Following);
        if !still {
            return Ok(Flow::Stop);
        }
        match g.ped_from_handle(who).filter(|p| p.is_alive()) {
            Some(p) => {
                walk_behind(g, &p)?;
                Ok(Flow::Continue)
            }
            None => {
                forget(g, &s);
                Ok(Flow::Stop)
            }
        }
    });
    if let Some(h) = state.borrow_mut().held.as_mut() {
        h.hold = Hold::Following;
        h.follow = Some(task);
    }
    g.help_text("Detained. U next to a car puts them in the back.", 5000)?;
    g.emit("teneight.detained", Args::new())
}

fn walk_behind(g: &Game<'_>, p: &Ped<'_>) -> Result<()> {
    let me = g.player()?;
    // Half a metre to your right, a metre and a half back.
    p.follow(&me.entity(), Vec3::new(0.5, -1.5, 0.0), Gait::Walk, None)?;
    Ok(())
}

fn into_car(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, p: &Ped<'_>) -> Result<()> {
    let me = g.player()?;
    // The car you're sitting in, else the closest one.
    let car = match me.vehicle()? {
        Some(v) => v,
        None => match g.nearest_vehicle(cfg.car_reach) {
            Ok(v) => v,
            Err(_) => return g.notify("Get them next to a car first."),
        },
    };
    // The back seats first.
    let Some(seat) = [Seat::Passenger(1), Seat::Passenger(2), Seat::Passenger(0)]
        .into_iter()
        .find(|s| car.is_seat_free(*s).unwrap_or(false))
    else {
        return g.notify("No free seat in that car.");
    };
    p.clear_tasks()?;
    p.enter_vehicle(&car, seat, Gait::Walk, Some(20_000))?;
    let task = state.borrow_mut().held.as_mut().and_then(|h| {
        h.hold = Hold::InCar;
        h.follow.take()
    });
    if let Some(t) = task {
        g.cancel(t);
    }
    g.help_text("In the back of the car. L lets them go.", 4000)?;
    g.emit("teneight.in_car", Args::new())
}

/// Lets whoever is held go; `say` puts it on screen.
fn release(g: &Game<'_>, state: &Rc<RefCell<State>>, say: bool) -> Result<()> {
    let Some(held) = state.borrow_mut().held.take() else {
        return if say { g.notify("Nobody to let go.") } else { Ok(()) };
    };
    if let Some(t) = held.follow {
        g.cancel(t);
    }
    if let Some(p) = g.ped_from_handle(held.who).filter(|p| p.is_alive()) {
        p.clear_tasks()?;
        match p.vehicle()? {
            Some(car) => {
                let car_handle = car.handle()?;
                g.task_sequence(&p)?
                    .then_until(
                        move |g, p| match g.vehicle_from_handle(car_handle) {
                            Some(v) => p.leave_vehicle(&v).map(Some),
                            None => Ok(None),
                        },
                        |_, p| p.vehicle().ok().flatten().is_none(),
                    )
                    .then(|_, p| p.wander().map(Some))
                    .step_timeout(15_000)
                    .start();
            }
            None => {
                p.wander()?;
            }
        }
    }
    if say {
        g.help_text("You're free to go.", 3000)?;
    }
    g.emit("teneight.released", Args::new())
}

fn forget(g: &Game<'_>, state: &Rc<RefCell<State>>) {
    if let Some(h) = state.borrow_mut().held.take() {
        if let Some(t) = h.follow {
            g.cancel(t);
        }
    }
}

/// 0..100, from a xorshift kept in the state.
fn roll(state: &Rc<RefCell<State>>) -> u64 {
    let mut st = state.borrow_mut();
    let mut x = st.dice;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    st.dice = x;
    x % 100
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
