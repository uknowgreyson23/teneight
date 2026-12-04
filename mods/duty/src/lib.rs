//! Badge305.Duty: starts the shift.
//!
//! Runs once the player is in the game after Badge305.exe linked it in:
//!
//! 1. "Loading your patrol officer..." in the hint box while the rest settles;
//! 2. the ON DUTY banner;
//! 3. sends `badge305.on_duty` to every mod (Badge305.Loadout hands out the kit on it).
//!
//! Other mods can ask `badge305-duty` / `on_duty` whether the shift has started.

#![no_std]

extern crate alloc;

use alloc::rc::Rc;
use core::cell::Cell;

use zrox::{Args, Game, Mod, Result};

zrox::register!(register);

/// How long the loading hint stays up before the officer is ready (ms).
const LOADING_MS: u32 = 3500;

fn register(m: &mut Mod) {
    m.author("Badge305").description("Puts the player on duty");

    let loading = m.setting_u64("loading_ms").map_or(LOADING_MS, |v| v.clamp(500, 20_000) as u32);
    let on_duty = Rc::new(Cell::new(false));

    let flag = on_duty.clone();
    m.on_start(move |g| {
        if flag.get() {
            return Ok(());
        }
        g.help_text("Loading your patrol officer...", loading + 500)?;
        zrox::log!("shift starting");
        let flag = flag.clone();
        g.sequence("go on duty")
            .wait(u64::from(loading))
            // The player has to be back in control (not in a cutscene or a loading screen).
            .until(15_000, |g| g.player().is_ok() && !g.cutscene_active())
            .then(move |g| {
                flag.set(true);
                start_shift(g)
            })
            .start();
        Ok(())
    });

    let flag = on_duty.clone();
    m.export("on_duty", "-> true once the shift has started", move |_, _| Ok(Args::new().with(flag.get())));
}

fn start_shift(g: &Game<'_>) -> Result<()> {
    g.clear_help_text()?;
    g.big_message("ON DUTY", "BADGE305", 4.0)?;
    g.emit("badge305.on_duty", Args::new())?;
    zrox::log!("on duty");
    Ok(())
}
