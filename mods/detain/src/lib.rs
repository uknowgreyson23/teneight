//! TenEight.Detain: stop people, arrest them, take them in.
//!
//! On duty, next to someone:
//!
//! - **U** "Police, stop right there": they stop, hands up, eyes on you. Now and then one runs
//!   instead (`run_percent`).
//! - **U** again: under arrest. The cuffs go on (the game's own handcuffs), and from
//!   then on they walk a step behind you wherever you go.
//! - **U** next to someone running (a runner, or anyone legging it past you, within 4.5 m): you
//!   tackle them, they go down hard, and the cuffs go on once they're on the ground.
//! - **U** next to a car (yours from TenEight.Patrol, or any with a free seat): they get in the
//!   back.
//! - **L** lets them go: out of the car first if they're in one, and the cuffs come off.
//!
//! I (TenEight.IdCheck) still works on whoever you've stopped. Other mods hear
//! `teneight.stopped`, `teneight.ran`, `teneight.tackled`, `teneight.detained`,
//! `teneight.in_car` and `teneight.released`.
//!
//! The cuffs, the hands up and telling people from animals are the game's own commands, which
//! Z-ROX doesn't wrap yet (see `mods/shared/game_commands.rs`); `game_commands = false` goes back
//! to plain stops with no cuffs. The tackle is physics: a hard push that throws them over.

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

mod aim;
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

use alloc::rc::Rc;
use core::cell::RefCell;

use zrox::controls::{self, Control};
use zrox::query::Force;
use zrox::{Args, Flow, Gait, Game, Key, Mod, Ped, RelationshipGroup, Result, ScriptHandle, Seat, TaskId, Vec3};

zrox::register!(register);

/// A follow task lasts at most a minute: it's given again this often.
const FOLLOW_AGAIN_MS: u64 = 40_000;
/// How long a tackled runner is down before the cuffs go on.
const TACKLE_DOWN_MS: u64 = 1600;
/// How long the game's arrest has to start before the cuffs go on by hand. 1.5 s (v0.3.3) was
/// too short: the officer walks over first, and giving up then cancelled your task, so an arrest
/// that was only slow to begin never played.
const ARREST_START_MS: u64 = 6000;
/// How long the game's arrest may run before the cuffs go on anyway.
const ARREST_MS: u64 = 15_000;
/// Faster than this (m/s), someone is running.
const RUNNING: f32 = 3.0;
/// How close you have to be to tackle someone. A sprinting runner gains a metre or so between the
/// press and the game seeing it (at 15 fps), and the game's arrest closes the rest itself.
const TACKLE_REACH: f32 = 4.5;

struct Config {
    reach: f32,
    car_reach: f32,
    run_percent: u64,
    need_duty: bool,
    game_commands: bool,
    /// Show the DETAIN prompt while aiming at someone.
    prompt: bool,
    /// The game's own arrest (grab, ground, knee, cuffs) with you as the officer.
    arrest_animation: bool,
    /// The controller button that stops whoever you're aiming at (a game control action), and
    /// how the prompt draws it.
    button: Option<Control>,
    glyph: aim::Glyph,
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
    /// The DETAIN prompt while you aim at someone.
    prompt: aim::Prompt,
    /// Your relationship group while the game's arrest has you in the police one.
    own_group: Option<u32>,
    /// The aim button was down at the last look (a press counts once, on the way down).
    button_down: bool,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Stop, arrest (tackle, cuffs), put in the car, release");

    let cfg = Rc::new(Config {
        reach: m.setting_u64("reach_m").map_or(6.0, |r| r.clamp(1, 20) as f32),
        car_reach: m.setting_u64("car_reach_m").map_or(10.0, |r| r.clamp(3, 30) as f32),
        run_percent: m.setting_u64("run_percent").map_or(8, |p| p.min(100)),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
        game_commands: m.setting_bool("game_commands").unwrap_or(true),
        prompt: m.setting_bool("aim_prompt").unwrap_or(true),
        arrest_animation: m.setting_bool("arrest_animation").unwrap_or(true),
        button: match m.setting("aim_button") {
            Some(s) if s.trim().is_empty() || s.trim().eq_ignore_ascii_case("none") => None,
            Some(s) => Some(Control::named(s.trim())),
            None => Some(Control::named("INPUT_CONTEXT")),
        },
        glyph: aim::Glyph::named(&m.setting("aim_button_glyph").unwrap_or_default()),
    });
    let state = Rc::new(RefCell::new(State {
        held: None,
        dice: 0x2545_F491_4F6C_DD1D,
        prompt: aim::Prompt::new(cfg.glyph),
        own_group: None,
        button_down: false,
    }));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("stop_or_detain", Key::U, move |g| press(g, &c, &s));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("let_go", Key::L, move |g| release(g, &c, &s, true));

    let s = state.clone();
    m.export("held", "Whether someone is stopped or detained", move |_, _| {
        Ok(Args::new().with(s.borrow().held.is_some()))
    });
    let s = state.clone();
    m.export("held_at", "-> where the person stopped or detained is, and their heading (nothing if none)", move |g, _| {
        let who = s.borrow().held.as_ref().map(|h| h.who);
        match who.and_then(|h| g.ped_from_handle(h)) {
            Some(p) => Ok(Args::new().with(p.position()?).with(p.heading()?)),
            None => Ok(Args::new()),
        }
    });

    // While you aim at a person: the DETAIN prompt.
    let (c, s) = (cfg.clone(), state.clone());
    m.on_start(move |g| {
        let (c, s) = (c.clone(), s.clone());
        g.every(100, move |g| {
            let show = c.prompt && s.borrow().held.is_none() && aim::target(g).is_some() && (!c.need_duty || on_duty(g));
            if let Err(e) = s.borrow_mut().prompt.update(g, show) {
                zrox::log!("prompt: {e:?}");
            }
            // The controller button: a press while the prompt is up stops them, like U.
            if let Some(b) = c.button {
                let down = show && controls::pressed(g, b);
                let was = core::mem::replace(&mut s.borrow_mut().button_down, down);
                if down && !was {
                    zrox::log!("prompt: controller button pressed");
                    if let Err(e) = press(g, &c, &s) {
                        zrox::log!("prompt: {e:?}");
                    }
                }
            }
            Ok(Flow::Continue)
        });
        Ok(())
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.on_unload(move |g| {
        s.borrow_mut().prompt.release(g);
        release(g, &c, &s, false)
    });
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
                    Hold::Running => {
                        zrox::log!("stop: runner {:.1} m away", p.position()?.distance(here));
                        g.notify("Catch up with them first.")
                    }
                    Hold::Arresting => g.notify("Cuffing them."),
                    Hold::Following => into_car(g, cfg, state, &p),
                    Hold::InCar => g.notify("They're in the car. L lets them go."),
                };
            }
            // Gone or down: start over with whoever's next to you.
            None => forget(g, state),
        }
    }

    // Whoever you're aiming at (from up to 30 m), else whoever is next to you.
    let aimed = aim::target(g);
    let at_gunpoint = aimed.is_some();
    let Some(them) = aimed.or_else(|| {
        g.peds_near(here, cfg.reach).into_iter().find(|p| p.is_alive() && p.vehicle().ok().flatten().is_none() && game_commands::is_human(g, p))
    }) else {
        return g.notify("Nobody close enough. Aim at someone or stand next to them.");
    };
    let who = them.handle()?;
    if at_gunpoint {
        zrox::log!("stop: at gunpoint, {:.1} m", them.position()?.distance(here));
    }

    // Legging it right past you: straight to the ground.
    let fast = them.speed().unwrap_or(0.0) > RUNNING;
    if fast && them.position()?.distance(here) <= TACKLE_REACH {
        state.borrow_mut().held = Some(Held { who, hold: Hold::Running, task: None });
        return arrest(g, cfg, state, &them, true);
    }

    // Stir where you're standing into the dice, so it isn't the same every game.
    state.borrow_mut().dice ^= (u64::from(here.x.to_bits()) << 21 ^ u64::from(here.y.to_bits())) | 1;
    // At gunpoint nobody chances it.
    if !at_gunpoint && (fast || roll(state) < cfg.run_percent) {
        them.clear_tasks()?;
        // Z-ROX's flee_from leaves them standing in GTA VI (it asks the game for a flee of no
        // length), so they sprint off to a point 80 m the other side of them from you instead.
        let at = them.position()?;
        let mut away = at - here;
        away.z = 0.0;
        let len = away.length();
        let away = if len > 0.1 { away * (1.0 / len) } else { me.ahead(1.0)? - here };
        them.go_to(at + away * 80.0, Gait::Sprint)?;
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
    g.help_text(
        if at_gunpoint { "Police! Hands where I can see them. U arrests them, L lets them go." } else { "Police, stop right there. U arrests them, L lets them go." },
        5000,
    )?;
    g.emit("teneight.stopped", Args::new())
}

/// Under arrest. A runner is tackled first: knocked flat the way you're going. Then the game's
/// own arrest, the one its police do (grab, ground, knee in the back, cuffs), with you as the
/// officer; then they walk behind you with their hands cuffed behind them.
///
/// In v0.3.1 TASK_ARREST_PED did nothing with the player as the officer (tested on Darner: the
/// runner ran on and the cuffs only went on nine seconds later). The game's police are the COP
/// relationship group, so you're put in it while the arrest runs. If the arrest hasn't started
/// after 1.5 s the cuffs go on by hand (CUFF_PED) as in v0.3.2.
fn arrest(g: &Game<'_>, cfg: &Rc<Config>, state: &Rc<RefCell<State>>, p: &Ped<'_>, tackle: bool) -> Result<()> {
    let who = p.handle()?;
    let _ = p.set_can_ragdoll(true);
    if tackle {
        zrox::log!("stop: tackle");
        knock_down(g, p)?;
        g.emit("teneight.tackled", Args::new())?;
    }
    if cfg.game_commands {
        game_commands::keep_calm(g, p, true);
    }

    // The game's own arrest, the one its police do to you: the grab, down on the ground, a knee
    // in the back and the cuffs. A tackled runner gets a moment on the ground first.
    let wants_anim = cfg.game_commands && cfg.arrest_animation;
    let (c, s) = (cfg.clone(), state.clone());
    let start = g.now_ms();
    let first = if tackle { TACKLE_DOWN_MS } else { 0 };
    let mut asked = false;
    let mut seen = false;
    let task = g.every(250, move |g| {
        let still = s.borrow().held.as_ref().is_some_and(|h| h.who == who && h.hold == Hold::Arresting);
        if !still {
            return Ok(Flow::Stop);
        }
        let Some(p) = g.ped_from_handle(who).filter(|p| p.is_alive()) else {
            police_off(g, &s);
            forget(g, &s);
            return Ok(Flow::Stop);
        };
        let waited = g.now_ms().saturating_sub(start);
        if waited < first {
            return Ok(Flow::Continue);
        }
        if wants_anim && !asked {
            asked = true;
            if start_game_arrest(g, &s, &p) {
                return Ok(Flow::Continue);
            }
        }
        if asked && s.borrow().own_group.is_some() {
            let me = g.player()?;
            let busy = game_commands::is_arresting(g, &me).unwrap_or(false) || game_commands::is_being_arrested(g, &p).unwrap_or(false);
            if busy && !seen {
                seen = true;
                zrox::log!("stop: the game's arrest started after {} ms", waited - first);
            }
            let cuffed = game_commands::is_cuffed(g, &p).unwrap_or(false);
            let since = waited - first;
            if !cuffed && ((seen && busy && since < ARREST_MS) || (!seen && since < ARREST_START_MS)) {
                return Ok(Flow::Continue);
            }
            zrox::log!(
                "stop: the game's arrest {} ({} ms, cuffed {cuffed})",
                if seen { "ran" } else { "didn't start: cuffs on by hand" },
                since
            );
            // Your tasks are left alone: clearing them cut off an arrest the game was about to play.
            police_off(g, &s);
        }
        if c.game_commands {
            if !game_commands::is_cuffed(g, &p).unwrap_or(false) {
                game_commands::cuff(g, &p, true);
            }
            game_commands::handcuff_pose(g, &p, true);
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

/// Asks the game for its arrest with you as the officer. The game's police are the COP
/// relationship group, and its arrest did nothing for the player in v0.3.1, so you're in that
/// group while it runs ([`police_off`] puts you back).
fn start_game_arrest(g: &Game<'_>, state: &Rc<RefCell<State>>, p: &Ped<'_>) -> bool {
    let Ok(me) = g.player() else { return false };
    let cop = RelationshipGroup::from_name("COP");
    if state.borrow().own_group.is_none() {
        let own = game_commands::relationship_group(g, &me).unwrap_or(RelationshipGroup::PLAYER.hash());
        if g.has_relationship_group(cop) && me.set_relationship_group(cop).is_ok() {
            state.borrow_mut().own_group = Some(own);
        } else {
            zrox::log!("stop: no COP group in this game");
        }
    }
    if game_commands::arrest(g, &me, p) {
        zrox::log!("stop: asked the game for its arrest");
        if state.borrow().own_group.is_none() {
            // Not in the police group: still worth a try, watched the same way.
            state.borrow_mut().own_group = Some(RelationshipGroup::PLAYER.hash());
        }
        true
    } else {
        police_off(g, state);
        false
    }
}

/// Back to your own relationship group after the game's arrest.
fn police_off(g: &Game<'_>, state: &Rc<RefCell<State>>) {
    let Some(own) = state.borrow_mut().own_group.take() else { return };
    if let Ok(me) = g.player() {
        let _ = me.set_relationship_group(RelationshipGroup::from_hash(own));
    }
}

/// The tackle: you turn on them and they go down hard, thrown the way you were going (forward
/// and a little up, pushed at the hips so they topple rather than slide).
fn knock_down(g: &Game<'_>, p: &Ped<'_>) -> Result<()> {
    let me = g.player()?;
    let mut dir = p.position()? - me.position()?;
    dir.z = 0.0;
    let len = dir.length();
    let dir = if len > 0.1 { dir * (1.0 / len) } else { me.basis()?[1] };
    me.set_heading(zrox::heading_of(dir))?;
    let e = p.entity();
    e.activate_physics()?;
    e.apply_force(Force::Impulse, dir * 9.0 + Vec3::UP * 3.0, Vec3::new(0.0, 0.0, 0.9), false)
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
    police_off(g, state);
    if let Some(p) = g.ped_from_handle(held.who).filter(|p| p.is_alive()) {
        if cfg.game_commands {
            game_commands::cuff(g, &p, false);
            game_commands::handcuff_pose(g, &p, false);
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
    police_off(g, state);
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
