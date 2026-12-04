//! TenEight.Loadout: the duty kit.
//!
//! When the shift starts (`teneight.on_duty`, sent by TenEight.Duty, or `teneight.dressed` once
//! TenEight.Uniform has you in uniform) the player gets a baton, a taser and a Glock, in that
//! order, so the sidearm ends up in hand.
//!
//! Weapons are looked up by the name the game shows for them. Each slot takes a list of names to
//! try, separated by `|`; a 32-bit hash (`0x1234abcd`) works too. Settings, in
//! `TenEight.Loadout.toml` next to the .asi:
//!
//! ```toml
//! [mod]
//! sidearm = "Glock|Combat Pistol|Pistol"
//! sidearm_ammo = 120
//! taser = "Taser|Stun Gun"
//! taser_ammo = 10
//! baton = "Nightstick|Baton"
//! ```

#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use zrox::catalog::search_weapons;
use zrox::{Game, Mod, Result, Weapon, WeaponModel};

zrox::register!(register);

/// One piece of the kit.
#[derive(Clone)]
struct Piece {
    what: &'static str,
    names: String,
    ammo: u32,
    /// Weapon group to fall back on when no name matches (lower case, part of the group name).
    group: &'static str,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("Hands out the duty kit");

    // Given in this order: the last one is drawn.
    let kit = [
        Piece {
            what: "baton",
            names: m.setting("baton").unwrap_or("Nightstick|Baton").to_string(),
            ammo: 1,
            group: "melee",
        },
        Piece {
            what: "taser",
            names: m.setting("taser").unwrap_or("Taser|Stun Gun").to_string(),
            ammo: m.setting_u64("taser_ammo").map_or(10, |n| n.min(999) as u32),
            group: "stun",
        },
        Piece {
            what: "sidearm",
            names: m.setting("sidearm").unwrap_or("Glock|Combat Pistol|Pistol").to_string(),
            ammo: m.setting_u64("sidearm_ammo").map_or(120, |n| n.min(9999) as u32),
            group: "pistol",
        },
    ];

    // Changing into the uniform swaps the player's ped, which leaves the weapons behind: when
    // TenEight.Uniform is going to dress you, the kit comes once it has (`teneight.dressed`).
    let k = kit.clone();
    m.on("teneight.on_duty", move |g, _| {
        if will_dress(g) {
            return Ok(());
        }
        hand_out(g, &k)
    });
    m.on("teneight.dressed", move |g, _| hand_out(g, &kit));
}

fn hand_out(g: &Game<'_>, kit: &[Piece]) -> Result<()> {
    let me = g.player()?;
    let catalog = g.weapons();
    // The game normally allows two of a kind; the taser can share the pistol slot.
    me.set_weapon_slot_limit(false)?;

    let mut given = Vec::new();
    let mut missing = Vec::new();
    for piece in kit {
        let Some(w) = pick(&catalog, piece) else {
            zrox::log!("{}: nothing matches \"{}\"", piece.what, piece.names);
            missing.push(piece.what);
            continue;
        };
        match me.give_weapon(w.weapon, piece.ammo) {
            Ok(()) => {
                zrox::log!("{}: {} ({:#010x}), {} rounds", piece.what, w.label(), w.weapon.hash(), piece.ammo);
                given.push(w.label());
            }
            Err(e) => {
                zrox::log!("{}: couldn't give {}: {:?}", piece.what, w.label(), e);
                missing.push(piece.what);
            }
        }
    }

    if missing.is_empty() {
        g.notify("Duty kit issued: baton, taser and sidearm.")
    } else if given.is_empty() {
        g.notify("Couldn't issue the duty kit. See zrox.log.")
    } else {
        g.notify(&format!("Kit issued, but no {} was found.", missing.join(" or ")))
    }
}

/// Whether TenEight.Uniform is about to put the player in a uniform.
fn will_dress(g: &Game<'_>) -> bool {
    g.call_export("teneight-uniform", "will_dress", &zrox::Args::new())
        .ok()
        .and_then(|a| a.bool(0))
        .unwrap_or(false)
}

/// The weapon for one slot: the first name that matches, else the first of its group.
fn pick<'a>(catalog: &'a [WeaponModel], piece: &Piece) -> Option<&'a WeaponModel> {
    for name in piece.names.split('|').map(str::trim).filter(|n| !n.is_empty()) {
        if let Some(hex) = name.strip_prefix("0x").or_else(|| name.strip_prefix("0X")) {
            if let Ok(h) = u32::from_str_radix(hex, 16) {
                if let Some(w) = catalog.iter().find(|w| w.weapon == Weapon::from_hash(h)) {
                    return Some(w);
                }
            }
            continue;
        }
        // Prefer an exact name; search_weapons puts those first.
        if let Some(w) = search_weapons(catalog, name).into_iter().next() {
            return Some(w);
        }
    }
    catalog.iter().find(|w| w.group.to_lowercase().contains(piece.group))
}
