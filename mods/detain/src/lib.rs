//! TenEight.Detain: stop people, arrest them, take them in.
//!
//! On duty, next to someone:
//!
//! - **U** "Police, stop right there": they stop, hands up, eyes on you. Now and then one runs
//!   instead (`run_percent`).
//! - **U** again: under arrest. You put them in handcuffs the way the game's police do, and from
//!   then on they walk a step behind you wherever you go.
//! - **U** next to someone running (a runner, or anyone legging it past you): you tackle them,
//!   and cuff them on the ground.
//! - **U** next to a car (yours from TenEight.Patrol, or any with a free seat): they get in the
//!   back.
//! - **L** lets them go: out of the car first if they're in one, and the cuffs come off.
//!
//! I (TenEight.IdCheck) still works on whoever you've stopped. Other mods hear
//! `teneight.stopped`, `teneight.ran`, `teneight.tackled`, `teneight.detained`,
//! `teneight.in_car` and `teneight.released`.
//!
//! The arrest, the cuffs and the hands up are the game's own commands, which Z-ROX doesn't wrap
//! yet (see `mods/shared/game_commands.rs`); `game_commands = false` goes back to plain stops
//! with no cuffs.

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

use alloc::rc::Rc;
use core::cell::RefCell;

use zrox::query::Force;
use zrox::{Args, Flow, Gait, Game, Key, Mod, Ped, Result, ScriptHandle, Seat, TaskId, Vec3};

zrox::register!(register);

/// A follow task lasts at most a minute: it's given again this often.
const FOLLOW_AGAIN_MS: u64 = 40_000;
/// How long the arrest may take before the cuffs go on anyway.
const ARREST_MS: u64 = 9000;
/// Faster than this (m/s), someone is running.
const RUNNING: f32 = 3.0;
/// How close you have to be to tackle someone.
const TACKLE_REACH: f32 = 3.0;

struct Config {
    reach: f32,
    car_reach: f32,
    run_percent: u64,
    need_duty: bool,
    game_commands: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hold {
    Stopped,
    /// They ran from you: catch them and U tackles.
    Running,
    /// Being put in cuffs.
    Arresting,
    Following,
    InCar,
}

struct Held {
    who: ScriptHandle,
    hold: Hold,
    /// The follow task, or the wait for the cuffs.
    task: Option<TaskId>,
}

#[derive(Default)]
struct State {
    held: Option<Held>,
    dice: u64,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Stop, arrest (tackle, cuffs), put in the car, release");

    let cfg = Rc::new(Config {
        reach: m.setting_u64("reach_m").map_or(6.0, |r| r.clamp(1, 20) as f32),
        car_reach: m.setting_u64("car_reach_m").map_or(10.0, |r| r.clamp(3, 30) as f32),
        run_percent: m.setting_u64("run_percent").map_or(8, |p| p.min(100)),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        game_commands: m.setting_bool("game_commands").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State { held: None, dice: 0x2545_F491_4F6C_DD1D }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("stop_or_detain", Key::U, move |g| press(g, &c, &s));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("let_go", Key::L, move |g| release(g, &c, &s, true));

    let s = state.clone();
    m.export("held", "Whether someone is stopped or detained", move |_, _| {
        Ok(Args::new().with(s.borrow().held.is_some()))
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.on_unload(move |g| release(g, &c, &s, false));
}

fn press(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    let me = g.player()?;
    let here = me.position()?;

    // Someone already held: the next step for them.
    let current = state.borrow().held.as_ref().map(|h| (h.who, h.hold));
    if let Some((who, hold)) = current {
        match g.ped_from_handle(who).filter(|p| p.is_alive()) {
            Some(p) => {
                return match hold {
                    Hold::Stopped => arrest(g, cfg, state, &p, false),
                    Hold::Running if p.position()?.distance(here) <= TACKLE_REACH => arrest(g, cfg, state, &p, true),
                    Hold::Running => g.notify("Catch up with them first."),
                    Hold::Arresting => g.notify("Cuffing them."),
                    Hold::Following => into_car(g, cfg, state, &p),
                    Hold::InCar => g.notify("They're in the car. L lets them go."),
                };
            }
            // Gone or down: start over with whoever's next to you.
            None => forget(g, state),
        }
    }

    let Some(them) = g.peds_near(here, cfg.reach).into_iter().find(|p| p.is_alive() && p.vehicle().ok().flatten().is_none())
    else {
        return g.notify("Nobody close enough.");
    };
    let who = them.handle()?;

    // Legging it right past you: straight to the ground.
    let fast = them.speed().unwrap_or(0.0) > RUNNING;
    if fast && them.position()?.distance(here) <= TACKLE_REACH {
        state.borrow_mut().held = Some(Held { who, hold: Hold::Running, task: None });
        return arrest(g, cfg, state, &them, true);
    }

    // Stir where you're standing into the dice, so it isn't the same every game.
    state.borrow_mut().dice ^= (u64::from(here.x.to_bits()) << 21 ^ u64::from(here.y.to_bits())) | 1;
    if fast || roll(state) < cfg.run_percent {
        them.clear_tasks()?;
        them.flee_from(&me.entity())?;
        state.borrow_mut().held = Some(Held { who, hold: Hold::Running, task: None });
        zrox::log!("stop: they ran");
        g.help_text("They're running! Catch them and press U to tackle.", 4000)?;
        return g.emit("teneight.ran", Args::new());
    }

    them.clear_tasks()?;
    if !(cfg.game_commands && game_commands::hands_up(g, &them, -1, Some(&me))) {
        them.face(&me.entity(), None)?;
    }
    if cfg.game_commands {
        game_commands::keep_calm(g, &them, true);
    }
    state.borrow_mut().held = Some(Held { who, hold: Hold::Stopped, task: None });
    g.help_text("Police, stop right there. U arrests them, L lets them go.", 5000)?;
    g.emit("teneight.stopped", Args::new())
}

/// Under arrest: the game's own arrest (a tackle first if they're running), then cuffs, then they
/// walk behind you.
fn arrest(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>, p: &Ped<'_>, tackle: bool) -> Result<()> {
    let me = g.player()?;
    let who = p.handle()?;
    if tackle {
        zrox::log!("stop: tackle");
        g.emit("teneight.tackled", Args::new())?;
    }
    let _ = p.set_can_ragdoll(true);
    if !cfg.game_commands {
        // Without the game's arrest: a shove to the ground for a runner, then along with you.
        if tackle {
            shove(g, p)?;
        }
        return detain(g, cfg, state, p);
    }

    game_commands::keep_calm(g, p, true);
    if !game_commands::arrest(g, &me, p) {
        // The game has no arrest command after all: cuffs straight on.
        if tackle {
            shove(g, p)?;
        }
        game_commands::cuff(g, p, true);
        return detain(g, cfg, state, p);
    }

    // Wait for the cuffs to go on (or long enough), then they come along.
    let (c, s) = (cfg.clone(), state.clone());
    let start = g.now_ms();
    let task = g.every(250, move |g| {
        let still = s.borrow().held.as_ref().is_some_and(|h| h.who == who && h.hold == Hold::Arresting);
        if !still {
            return Ok(Flow::Stop);
        }
        let Some(p) = g.ped_from_handle(who).filter(|p| p.is_alive()) else {
            forget(g, &s);
            return Ok(Flow::Stop);
        };
        let cuffed = game_commands::is_cuffed(g, &p).unwrap_or(false);
        let late = g.now_ms().saturating_sub(start) > ARREST_MS;
        if !(cuffed || late) {
            return Ok(Flow::Continue);
        }
        if !cuffed {
            // Taking too long: finish it here.
            if let Ok(me) = g.player() {
                let _ = me.clear_tasks();
            }
            game_commands::cuff(g, &p, true);
        }
        if let Some(h) = s.borrow_mut().held.as_mut() {
            h.task = None;
        }
        detain(g, &c, &s, &p)?;
        Ok(Flow::Stop)
    });
    if let Some(h) = state.borrow_mut().held.as_mut() {
        h.hold = Hold::Arresting;
        h.task = Some(task);
    }
    g.help_text(if tackle { "Tackled! Cuffing them." } else { "You're under arrest. Cuffing them." }, 4000)
}

/// Knocks `p` over: a hard push the way you're facing, a little upwards.
fn shove(g: &Game<'_>, p: &Ped<'_>) -> Result<()> {
    let me = g.player()?;
    let [_, forward, _] = me.basis()?;
    let e = p.entity();
    e.activate_physics()?;
    e.apply_force(Force::Impulse, forward * 7.0 + Vec3::UP * 2.5, Vec3::new(0.0, 0.0, 0.6), false)
}

/// From now on they walk behind you.
fn detain(g: &Game<'_>, _cfg: &Rc<Config>, state: &Rc<RefCell<State>>, p: &Ped<'_>) -> Result<()> {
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
        h.task = Some(task);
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
        h.task.take()
    });
    if let Some(t) = task {
        g.cancel(t);
    }
    g.help_text("In the back of the car. L lets them go.", 4000)?;
    g.emit("teneight.in_car", Args::new())
}

/// Lets whoever is held go (cuffs off); `say` puts it on screen.
fn release(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, say: bool) -> Result<()> {
    let Some(held) = state.borrow_mut().held.take() else {
        return if say { g.notify("Nobody to let go.") } else { Ok(()) };
    };
    if let Some(t) = held.task {
        g.cancel(t);
    }
    if held.hold == Hold::Arresting {
        if let Ok(me) = g.player() {
            let _ = me.clear_tasks();
        }
    }
    if let Some(p) = g.ped_from_handle(held.who).filter(|p| p.is_alive()) {
        if cfg.game_commands {
            game_commands::cuff(g, &p, false);
            game_commands::keep_calm(g, &p, false);
        }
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
        if let Some(t) = h.task {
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
