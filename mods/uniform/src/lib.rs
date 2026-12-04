//! TenEight.Uniform: dress as a cop.
//!
//! The game has no "police officer" model you can ask for by name: its officers are ordinary
//! people models in police clothes, and which clothes is a list of outfit items (docs/uniform.md
//! has what was looked at). So the uniform is copied from a real one:
//!
//! - **O** next to an officer (anyone, really): their look is saved, body and every piece they
//!   wear, and you change into it. From then on every shift starts in it.
//! - **Ctrl+O** puts it on or takes it off.
//! - Off duty (F10 in TenEight.Duty) gives you your own character back.
//!
//! `mode = "officer"` (the default) plays as the officer's model in their clothes, so it looks
//! exactly like them. `mode = "clothes"` keeps your character and only puts their clothes on
//! (pieces made for another body may not take; the log says which). A model key in `model`
//! (`0x...`, 16 digits) is used instead of the saved one.
//!
//! Sends `teneight.dressed` (true once it worked, false when it couldn't change you) and
//! `teneight.undressed`. Asks: `will_dress`, `wearing`, `uniform` (model key and items, for
//! TenEight.Backup).

#![no_std]

extern crate alloc;

#[path = "../../shared/game_commands.rs"]
mod game_commands;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::appearance::{Item, Outfit};
use zrox::{Args, Chord, Error, Flow, Game, Key, Mod, Model, Result};

zrox::register!(register);

/// How long to keep trying to change (the model streaming in, the player getting out of a car).
const CHANGE_WAIT_MS: u64 = 60_000;
const POLL_MS: u64 = 300;
/// How far O (and going on duty with no uniform yet) looks for a police officer to copy.
const COP_SEARCH_M: f32 = 80.0;
/// The model of an officer of the game's police (COP group), copied on 2026-12-04, whose uniform
/// showed in full: used to start a shift as a cop when no uniform was copied yet and no officer
/// is near.
const KNOWN_OFFICER: u64 = 0x36cb_5213_a451_39f9;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Officer,
    Clothes,
}

struct Config {
    mode: Mode,
    on_duty: bool,
    reach: f32,
    model: Option<Model>,
}

#[derive(Clone)]
struct Uniform {
    model: Model,
    items: Vec<Item>,
}

#[derive(Default)]
struct State {
    /// None until read from the store.
    saved: Option<Option<Uniform>>,
    wearing: bool,
    busy: bool,
    /// What you wore before, in clothes mode.
    own: Vec<Item>,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Dress as a police officer");

    let cfg = Rc::new(Config {
        mode: match m.setting("mode") {
            Some(s) if s.eq_ignore_ascii_case("clothes") => Mode::Clothes,
            _ => Mode::Officer,
        },
        on_duty: m.setting_bool("wear_on_duty").unwrap_or(true),
        reach: m.setting_u64("reach_m").map_or(3.0, |r| r.clamp(1, 10) as f32),
        model: m.setting("model").and_then(parse_hex).map(Model::from_hash),
    });
    let state = Rc::new(RefCell::new(State::default()));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("copy_uniform", Key::O, move |g| copy(g, &c, &s));

    let s = state.clone();
    m.action("save_my_look", Chord::new(Key::O).shift(), move |g| save_mine(g, &s));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("uniform_on_off", Chord::new(Key::O).ctrl(), move |g| {
        if s.borrow().wearing {
            take_off(g, &c, &s)
        } else {
            match saved(g, &c, &s) {
                Some(u) => put_on(g, &c, &s, u),
                None => g.notify("No uniform yet: press O next to a police officer."),
            }
        }
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.on("teneight.on_duty", move |g, _| {
        if !c.on_duty || s.borrow().wearing {
            return Ok(());
        }
        match saved(g, &c, &s) {
            Some(u) => put_on(g, &c, &s, u),
            // No uniform yet: copy an officer if there's one about, else the officer model seen
            // on this game's police (in its own clothes), so a shift always starts as a cop.
            None => match officer(g, &c, false)? {
                Some((cop, _)) => save_from(g, &c, &s, &cop),
                None => {
                    zrox::log!("uniform: no officer near: the known officer model {:#018x}", KNOWN_OFFICER);
                    g.notify("No officer near to copy: in the standard police model. O next to an officer copies theirs.")?;
                    put_on(g, &c, &s, Uniform { model: Model::from_hash(KNOWN_OFFICER), items: Vec::new() })
                }
            },
        }
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.on("teneight.off_duty", move |g, _| {
        if s.borrow().wearing {
            take_off(g, &c, &s)?;
        }
        Ok(())
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.export("will_dress", "-> true if going on duty changes you into the uniform", move |g, _| {
        // A shift always ends up in a uniform now (copied, saved or the known officer model).
        let _ = saved(g, &c, &s);
        let yes = c.on_duty && !s.borrow().wearing;
        Ok(Args::new().with(yes))
    });

    let s = state.clone();
    m.export("wearing", "-> true while you're in the uniform", move |_, _| Ok(Args::new().with(s.borrow().wearing)));

    let (c, s) = (cfg.clone(), state.clone());
    m.export("uniform", "-> model key (0x... text) and items (hash:variant;...), nothing if none", move |g, _| {
        Ok(match saved(g, &c, &s) {
            Some(u) => Args::new().with(format!("{:#018x}", u.model.hash())).with(items_text(&u.items)),
            None => Args::new(),
        })
    });

    let (c, s) = (cfg.clone(), state.clone());
    m.on_unload(move |g| {
        if s.borrow().wearing {
            let _ = take_off(g, &c, &s);
        }
        Ok(())
    });
}

/// The saved uniform (read from the store the first time), with `model` from the settings on top.
fn saved(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Option<Uniform> {
    if state.borrow().saved.is_none() {
        let store = g.store();
        let model = store.get("model").as_deref().and_then(parse_hex).map(Model::from_hash);
        let items = store.get("outfit").map(|t| parse_items(&t)).unwrap_or_default();
        // Up to v0.3.6 O copied anyone when no officer was near, so a saved look may be a
        // civilian's: only one marked as copied from a police officer counts.
        let from_cop = store.get("from_cop").is_some_and(|v| v.trim() == "1");
        let u = model.filter(|_| from_cop).map(|model| Uniform { model, items });
        match (&u, model) {
            (Some(u), _) => zrox::log!("saved uniform: {} with {} pieces", u.model, u.items.len()),
            (None, Some(m)) => zrox::log!("saved look {m} wasn't copied from a police officer: not used"),
            (None, None) => {}
        }
        state.borrow_mut().saved = Some(u);
    }
    let mut u = state.borrow().saved.clone().flatten();
    if let Some(m) = cfg.model {
        match &mut u {
            Some(u) => u.model = m,
            None => u = Some(Uniform { model: m, items: Vec::new() }),
        }
    }
    u
}

fn copy(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    if state.borrow().busy {
        return Ok(());
    }
    let Some((them, far)) = officer(g, cfg, false)? else {
        return g.notify("No police officer within 80 m to copy. Find one, then press O.");
    };
    if far > cfg.reach {
        g.notify(&format!("Copying the officer {far:.0} m away."))?;
    }
    save_from(g, cfg, state, &them)
}

/// Who to copy: a police officer within [`COP_SEARCH_M`] (the closest), else, if `anyone`,
/// whoever is next to you. With how far away they are.
fn officer<'g>(g: &'g Game<'_>, cfg: &Config, anyone: bool) -> Result<Option<(zrox::Ped<'g>, f32)>> {
    let here = g.player()?.position()?;
    let mut cop: Option<(zrox::Ped<'g>, f32)> = None;
    let mut groups = Vec::new();
    for p in g.peds_near(here, COP_SEARCH_M) {
        if !p.is_alive() || !game_commands::is_human(g, &p) {
            continue;
        }
        let d = p.position().map_or(f32::MAX, |at| at.distance(here));
        if groups.len() < 12 {
            groups.push(format!("{:08x}@{d:.0}m", game_commands::relationship_group(g, &p).unwrap_or(0)));
        }
        if game_commands::is_cop(g, &p) && cop.as_ref().map_or(true, |(_, b)| d < *b) {
            cop = Some((p, d));
        }
    }
    zrox::log!("uniform: looked for officers within {COP_SEARCH_M} m: {} (groups: {})", if cop.is_some() { "found one" } else { "none" }, groups.join(" "));
    if cop.is_some() || !anyone {
        return Ok(cop);
    }
    Ok(g.peds_near(here, cfg.reach)
        .into_iter()
        .find(|p| p.is_alive() && game_commands::is_human(g, p))
        .map(|p| {
            let d = p.position().map_or(0.0, |at| at.distance(here));
            (p, d)
        }))
}

/// Shift+O: the model and clothes you have on right now become the uniform, exactly as they are
/// (whoever you play as, from any mod or trainer). Every shift starts in it.
fn save_mine(g: &Game<'_>, state: &Rc<RefCell<State>>) -> Result<()> {
    let me = g.player()?;
    let model = me.model()?;
    let outfit = Outfit::of(g, &me)?;
    let items = outfit.items(g);
    outfit.release(g);
    let store = g.store();
    store.set("model", format!("{:#018x}", model.hash()))?;
    store.set("outfit", items_text(&items))?;
    // Your own choice: counts as a uniform.
    store.set("from_cop", "1")?;
    store.save()?;
    zrox::log!("uniform: your own look saved: {model}, {} pieces: {}", items.len(), items_text(&items));
    state.borrow_mut().saved = Some(Some(Uniform { model, items }));
    g.notify("This look is your uniform now: every shift starts in it.")
}

/// Saves `them`'s look as the uniform and changes into it.
fn save_from(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, them: &zrox::Ped<'_>) -> Result<()> {
    let model = them.model()?;
    let outfit = Outfit::of(g, them)?;
    let items = outfit.items(g);
    outfit.release(g);

    let store = g.store();
    store.set("model", format!("{:#018x}", model.hash()))?;
    store.set("outfit", items_text(&items))?;
    // Only police officers are copied (officer() with anyone = false).
    store.set("from_cop", "1")?;
    store.save()?;
    zrox::log!("uniform copied: {model}, {} pieces: {}", items.len(), items_text(&items));
    let u = Uniform { model, items };
    state.borrow_mut().saved = Some(Some(u.clone()));

    g.notify(&format!("Uniform saved ({} pieces). Every shift starts in it; Ctrl+O on and off.", u.items.len()))?;
    // Change now, unless already in one (then the next Ctrl+O or shift uses the new one).
    if !state.borrow().wearing {
        put_on(g, cfg, state, u)?;
    }
    Ok(())
}

fn put_on(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>, u: Uniform) -> Result<()> {
    if state.borrow().busy {
        return Ok(());
    }
    state.borrow_mut().busy = true;
    let mode = cfg.mode;
    let s = state.clone();
    let mut waited = 0u64;
    let mut told = false;
    g.every(POLL_MS, move |g| {
        waited += POLL_MS;
        let give_up = waited > CHANGE_WAIT_MS;
        let me = g.player()?;
        // Changing models (and dressing) only works on foot.
        if me.vehicle()?.is_some() {
            if give_up {
                failed(g, &s, "Couldn't change into uniform: you stayed in the car.");
                return Ok(Flow::Stop);
            }
            if !told {
                told = true;
                g.help_text("Get out of the car to change into uniform.", 4000)?;
            }
            return Ok(Flow::Continue);
        }
        match mode {
            Mode::Officer => match g.set_player_model(u.model) {
                Ok(()) => {
                    // v0.3.5-v0.3.7 hid your own character (left standing aside) by its handle,
                    // and that handle turned out to mean the player: you went invisible. Now the
                    // player is made visible after the change, which also undoes that.
                    if let Ok(p) = g.player() {
                        game_commands::set_visible(g, &p, true);
                    }
                }
                Err(Error::ModelStreaming) if !give_up => return Ok(Flow::Continue),
                Err(e) => {
                    zrox::log!("uniform: couldn't play as {}: {e:?}", u.model);
                    failed(g, &s, "Couldn't change into uniform (see the log).");
                    return Ok(Flow::Stop);
                }
            },
            Mode::Clothes => {
                if let Ok(o) = Outfit::of(g, &me) {
                    s.borrow_mut().own = o.items(g);
                    o.release(g);
                }
            }
        }
        dress(g, &s, &u.items);
        Ok(Flow::Stop)
    });
    Ok(())
}

/// Puts `items` on the player; done (or not) is sent as `teneight.dressed`.
fn dress(g: &Game<'_>, state: &Rc<RefCell<State>>, items: &[Item]) {
    let finish = {
        let s = state.clone();
        move |g: &Game<'_>, ok: bool| {
            {
                let mut st = s.borrow_mut();
                st.busy = false;
                st.wearing = true;
            }
            if ok {
                let _ = g.notify("In uniform.");
            }
            let _ = g.emit("teneight.dressed", Args::new().with(true));
        }
    };
    if items.is_empty() {
        finish(g, true);
        return;
    }
    let Ok(me) = g.player() else { return failed(g, state, "Couldn't change into uniform.") };
    // Start from what the body wears now and put the uniform's pieces over it: a piece that
    // doesn't take leaves that body's own clothes there, not bare skin.
    let Ok(outfit) = Outfit::of(g, &me).or_else(|_| Outfit::new(g)) else {
        return failed(g, state, "Couldn't change into uniform.");
    };
    let mut missing = 0;
    for &i in items {
        if outfit.add(g, i).is_err() {
            missing += 1;
        }
    }
    if missing > 0 {
        zrox::log!("uniform: {missing} of {} pieces don't fit this body", items.len());
    }
    let applied = outfit.apply(g, &me, move |g, r| {
        if let Err(e) = &r {
            zrox::log!("uniform: the clothes didn't go on: {e:?}");
        }
        // Even half-dressed you're in the uniform's body: count it.
        finish(g, r.is_ok());
        Ok(())
    });
    outfit.release(g);
    if let Err(e) = applied {
        zrox::log!("uniform: {e:?}");
        let mut st = state.borrow_mut();
        st.busy = false;
        st.wearing = true;
        drop(st);
        let _ = g.emit("teneight.dressed", Args::new().with(true));
    }
}

fn take_off(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    if g.player_model_changed() {
        g.restore_player_model()?;
    } else if cfg.mode == Mode::Clothes {
        let own = core::mem::take(&mut state.borrow_mut().own);
        if !own.is_empty() {
            let me = g.player()?;
            let o = Outfit::new(g)?;
            for i in own {
                let _ = o.add(g, i);
            }
            let _ = o.apply(g, &me, |_, _| Ok(()));
            o.release(g);
        }
    }
    {
        let mut st = state.borrow_mut();
        st.wearing = false;
        st.busy = false;
    }
    g.emit("teneight.undressed", Args::new())?;
    g.notify("Out of uniform.")
}

fn failed(g: &Game<'_>, state: &Rc<RefCell<State>>, say: &str) {
    state.borrow_mut().busy = false;
    let _ = g.notify(say);
    // TenEight.Loadout waits for this before handing out the kit.
    let _ = g.emit("teneight.dressed", Args::new().with(false));
}

fn items_text(items: &[Item]) -> String {
    items.iter().map(|i| format!("{:08x}:{:x}", i.hash, i.variant)).collect::<Vec<_>>().join(";")
}

fn parse_items(text: &str) -> Vec<Item> {
    text.split(';')
        .filter_map(|p| {
            let (h, v) = p.trim().split_once(':')?;
            Some(Item { hash: u32::from_str_radix(h, 16).ok()?, variant: u32::from_str_radix(v, 16).ok()? })
        })
        .collect()
}

fn parse_hex(s: &str) -> Option<u64> {
    let s = s.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    if hex.is_empty() {
        return None;
    }
    u64::from_str_radix(hex, 16).ok().filter(|&h| h != 0)
}
