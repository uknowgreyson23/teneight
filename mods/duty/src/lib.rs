//! TenEight.Duty: the shift.
//!
//! Runs once the player is in the game after TenEight.exe linked it in:
//!
//! 1. "Loading your patrol officer..." in the hint box while the rest settles;
//! 2. the ON DUTY banner, and the police stop caring about what you do (you're one of them);
//! 3. sends `teneight.on_duty` to every mod: TenEight.Uniform dresses you, TenEight.Loadout hands
//!    out the kit.
//!
//! F10 (`toggle_duty`) ends the shift (`teneight.off_duty`: your own clothes back, the police
//! watching again) and starts it again.
//!
//! Other mods can ask `teneight-duty` / `on_duty` whether the shift is on.

#![no_std]

extern crate alloc;

use alloc::rc::Rc;
use core::cell::Cell;

use zrox::{Args, Game, Key, Mod, Result};

zrox::register!(register);

/// How long the loading hint stays up before the officer is ready (ms).
const LOADING_MS: u32 = 3500;

const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

#[derive(Clone, Copy)]
struct Config {
    loading: u32,
    ignored: bool,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Puts the player on duty");

    let cfg = Config {
        loading: m.setting_u64("loading_ms").map_or(LOADING_MS, |v| v.clamp(500, 20_000) as u32),
        ignored: m.setting_bool("police_ignore_you").unwrap_or(true),
    };
    let on_duty = Rc::new(Cell::new(false));
    // Set once the first shift has been started, so a reload doesn't show the loading hint again.
    let started = Rc::new(Cell::new(false));

    let (flag, once) = (on_duty.clone(), started.clone());
    m.on_start(move |g| {
        if once.get() {
            return Ok(());
        }
        once.set(true);
        g.help_text("Loading your patrol officer...", cfg.loading + 500)?;
        zrox::log!("TenEight {VERSION}: shift starting");
        let flag = flag.clone();
        g.sequence("go on duty")
            .wait(u64::from(cfg.loading))
            // The player has to be back in control (not in a cutscene or a loading screen).
            .until(15_000, |g| g.player().is_ok() && !g.cutscene_active())
            .then(move |g| start_shift(g, &flag, cfg))
            .start();
        Ok(())
    });

    let flag = on_duty.clone();
    m.action("toggle_duty", Key::F10, move |g| {
        if flag.get() {
            end_shift(g, &flag)
        } else {
            start_shift(g, &flag, cfg)
        }
    });

    // TenEight.Uniform swaps the player's ped, and the police-ignore setting lives on the ped.
    let flag = on_duty.clone();
    m.on("teneight.dressed", move |g, _| {
        if flag.get() && cfg.ignored {
            g.player()?.set_ignored_by_police(true)?;
        }
        Ok(())
    });

    let flag = on_duty.clone();
    m.export("on_duty", "-> true while the shift is on", move |_, _| Ok(Args::new().with(flag.get())));
    m.export("version", "-> the TenEight version, like v0.0.6", |_, _| Ok(Args::new().with(VERSION)));

    let flag = on_duty.clone();
    m.on_unload(move |g| {
        if flag.get() {
            if let Ok(me) = g.player() {
                let _ = me.set_ignored_by_police(false);
            }
        }
        Ok(())
    });
}

fn start_shift(g: &Game<'_>, flag: &Cell<bool>, cfg: Config) -> Result<()> {
    flag.set(true);
    g.clear_help_text()?;
    if cfg.ignored {
        let me = g.player()?;
        me.clear_wanted_level()?;
        me.set_ignored_by_police(true)?;
    }
    g.big_message("ON DUTY", &alloc::format!("TENEIGHT {VERSION}"), 4.0)?;
    g.emit("teneight.on_duty", Args::new())?;
    zrox::log!("on duty");
    Ok(())
}

fn end_shift(g: &Game<'_>, flag: &Cell<bool>) -> Result<()> {
    flag.set(false);
    if let Ok(me) = g.player() {
        let _ = me.set_ignored_by_police(false);
    }
    g.emit("teneight.off_duty", Args::new())?;
    g.big_message("OFF DUTY", "F10 to go back on", 3.0)?;
    zrox::log!("off duty");
    Ok(())
}
