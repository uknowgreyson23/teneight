//! TenEight.Backup: call for backup.
//!
//! On duty, press B: two officers turn up behind you, in the uniform you copied with
//! TenEight.Uniform, armed, with blips on the map. They keep with you on foot, get in your car
//! with you, and fight anyone who goes for you. B again sends them back to patrol.
//!
//! With no uniform copied yet, `model` here (a model key, `0x...`) is used; with neither, B says
//! to copy one first.

#![no_std]

extern crate alloc;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::appearance::{Item, Outfit};
use zrox::catalog::search_weapons;
use zrox::{
    Args, Blip, BlipType, Formation, Game, Key, Mod, Model, RelationshipGroup, Result, ScriptHandle, TaskId, Vec3, Weapon,
};

zrox::register!(register);

struct Config {
    officers: u32,
    weapon: String,
    ammo: u32,
    model: Option<Model>,
    defend_m: f32,
    need_duty: bool,
}

#[derive(Default)]
struct State {
    out: Vec<(ScriptHandle, Option<Blip>)>,
    squad: Option<TaskId>,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Call two officers for backup");

    let cfg = Rc::new(Config {
        officers: m.setting_u64("officers").map_or(2, |n| n.clamp(1, 6) as u32),
        weapon: m.setting("weapon").unwrap_or("Glock|Combat Pistol|Pistol").to_string(),
        ammo: m.setting_u64("ammo").map_or(200, |n| n.clamp(1, 9999) as u32),
        model: m.setting("model").and_then(parse_hex).map(Model::from_hash),
        defend_m: m.setting_u64("defend_m").map_or(40.0, |n| n.clamp(5, 150) as f32),
        need_duty: m.setting_bool("only_on_duty").unwrap_or(true),
    });
    let state = Rc::new(RefCell::new(State::default()));

    let (c, s) = (cfg.clone(), state.clone());
    m.action("call_backup", Key::B, move |g| {
        if s.borrow().out.iter().any(|(h, _)| g.ped_from_handle(*h).is_some_and(|p| p.is_alive())) {
            send_back(g, &s, true)
        } else {
            call(g, &c, &s)
        }
    });

    let s = state.clone();
    m.on("teneight.off_duty", move |g, _| send_back(g, &s, false));

    let s = state.clone();
    m.on_unload(move |g| send_back(g, &s, false));
}

fn call(g: &Game<'_>, cfg: &Config, state: &Rc<RefCell<State>>) -> Result<()> {
    if cfg.need_duty && !on_duty(g) {
        return g.notify("Go on duty first (TenEight.exe).");
    }
    // Whatever is left from last time (down, or wandered off) is forgotten.
    send_back(g, state, false)?;

    let (model, items) = match uniform(g) {
        Some(u) => u,
        None => match cfg.model {
            Some(m) => (m, Vec::new()),
            None => return g.notify("Copy a uniform first: O next to a police officer (TenEight.Uniform)."),
        },
    };

    let me = g.player()?;
    let here = me.position()?;
    let heading = me.heading()?;
    let ahead = me.ahead(1.0)? - here;
    let right = Vec3::new(ahead.y, -ahead.x, 0.0);

    let mut spawned = Vec::new();
    for i in 0..cfg.officers {
        // Six metres back, spread out sideways.
        let side = i as f32 * 1.6 - (cfg.officers - 1) as f32 * 0.8;
        let at = here - ahead * 6.0 + right * side;
        // The first time, the model streams in: ModelStreaming makes Z-ROX run the action again.
        let p = match g.spawn_ped(model, at, heading) {
            Ok(p) => p,
            Err(e) => {
                for p in spawned.drain(..) {
                    if let Some(p) = g.ped_from_handle(p) {
                        let _ = p.delete();
                    }
                }
                return Err(e);
            }
        };
        spawned.push(p.handle()?);
    }

    let catalog = g.weapons();
    let weapon = pick_weapon(&catalog, &cfg.weapon);
    let mut squad = g.squad(&me)?;
    let mut out = Vec::new();
    for &h in &spawned {
        let Some(p) = g.ped_from_handle(h) else { continue };
        // On your side: the player's group, so they help you and you can't hurt each other.
        let _ = p.set_relationship_group(RelationshipGroup::PLAYER);
        if let Some(w) = weapon {
            let _ = g.give_weapon(&p, w, cfg.ammo);
        }
        if !items.is_empty() {
            dress(g, &p, &items);
        }
        let blip = g.add_blip_on_ped(BlipType::FRIENDLY, &p).ok();
        if let Some(b) = blip {
            let _ = g.set_blip_name(b, "Backup");
        }
        squad = squad.member(&p)?;
        out.push((h, blip));
    }
    let task = squad.formation(Formation::Wedge, 2.5).defend(cfg.defend_m).start();
    {
        let mut st = state.borrow_mut();
        st.out = out;
        st.squad = Some(task);
    }
    zrox::log!("backup: {} officers ({model})", spawned.len());
    g.help_text(&format!("{} units responding. B sends them back.", spawned.len()), 4000)?;
    g.emit("teneight.backup", Args::new().with(spawned.len()))
}

fn send_back(g: &Game<'_>, state: &Rc<RefCell<State>>, say: bool) -> Result<()> {
    let (out, squad) = {
        let mut st = state.borrow_mut();
        (core::mem::take(&mut st.out), st.squad.take())
    };
    if let Some(t) = squad {
        g.cancel(t);
    }
    let had = !out.is_empty();
    for (h, blip) in out {
        if let Some(b) = blip {
            let _ = g.remove_blip(b);
        }
        if let Some(p) = g.ped_from_handle(h).filter(|p| p.is_alive()) {
            let _ = p.clear_tasks();
            // Out of the car first, if they got in yours.
            match p.vehicle() {
                Ok(Some(v)) => {
                    let _ = p.leave_vehicle(&v);
                }
                _ => {
                    let _ = p.wander();
                }
            }
        }
    }
    if say && had {
        g.help_text("Backup back on patrol.", 3000)?;
    }
    Ok(())
}

fn dress(g: &Game<'_>, p: &zrox::Ped<'_>, items: &[Item]) {
    let Ok(o) = Outfit::new(g) else { return };
    for &i in items {
        let _ = o.add(g, i);
    }
    if let Err(e) = o.apply(g, p, |_, _| Ok(())) {
        zrox::log!("backup: couldn't dress an officer: {e:?}");
    }
    o.release(g);
}

/// The uniform TenEight.Uniform saved: model and items.
fn uniform(g: &Game<'_>) -> Option<(Model, Vec<Item>)> {
    let a = g.call_export("teneight-uniform", "uniform", &Args::new()).ok()?;
    let model = Model::from_hash(parse_hex(a.str(0)?)?);
    let items = a
        .str(1)
        .unwrap_or("")
        .split(';')
        .filter_map(|p| {
            let (h, v) = p.trim().split_once(':')?;
            Some(Item { hash: u32::from_str_radix(h, 16).ok()?, variant: u32::from_str_radix(v, 16).ok()? })
        })
        .collect();
    Some((model, items))
}

fn pick_weapon(catalog: &[zrox::WeaponModel], names: &str) -> Option<Weapon> {
    for name in names.split('|').map(str::trim).filter(|n| !n.is_empty()) {
        if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
            if let Ok(h) = u32::from_str_radix(hex, 16) {
                return Some(Weapon::from_hash(h));
            }
            continue;
        }
        if let Some(w) = search_weapons(catalog, name).into_iter().next() {
            return Some(w.weapon);
        }
    }
    catalog.iter().find(|w| w.group.to_lowercase().contains("pistol")).map(|w| w.weapon)
}

fn parse_hex(s: &str) -> Option<u64> {
    let s = s.trim();
    let hex = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")).unwrap_or(s);
    u64::from_str_radix(hex, 16).ok().filter(|&h| h != 0)
}

fn on_duty(g: &Game<'_>) -> bool {
    match g.call_export("teneight-duty", "on_duty", &Args::new()) {
        Ok(a) => a.bool(0).unwrap_or(true),
        Err(_) => true,
    }
}
