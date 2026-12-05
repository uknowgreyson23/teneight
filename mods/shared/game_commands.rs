//! Game commands Z-ROX doesn't wrap yet, called by their hash.
//!
//! The names, hashes and argument layouts come from the GTA VI NativeDB in ScriptHook VI
//! (https://github.com/modpapi/scripthook-vi, `nativedb/db/1794606036`, licensed CC BY 4.0), for
//! the Xbox 1.0.2.1 game. Each one used here is a name the NativeDB marks "corroborated" (its
//! place in the game's code matches the name) with a signature that fits (the right kind of
//! entity in each slot). None has been checked by Z-ROX itself, so every part that uses them has
//! a `game_commands` setting to turn them off, and each call is logged the first time.
//!
//! The argument slots are the game's: a ped or vehicle handle takes two, a vector two, an int,
//! float or bool one. All but `road_near` take handles and plain values only.

#![allow(dead_code)]

use core::sync::atomic::{AtomicU32, Ordering};

use zrox::commands::Args;
use zrox::{Game, Ped, Vehicle};

/// `TASK_HANDS_UP(Ped ped, int duration, Ped facingPed, int timeToFacePed, int flags)`.
const TASK_HANDS_UP: u64 = 0x8658_06EF_0D15_4CE6;
/// `SET_BLOCKING_OF_NON_TEMPORARY_EVENTS(Ped ped, BOOL toggle)`: the ped ignores what goes on
/// around it (gunfire, sirens) and keeps to what it was told.
const SET_BLOCKING_OF_NON_TEMPORARY_EVENTS: u64 = 0x9268_240B_6075_56B2;
/// `TASK_ARREST_PED(Ped ped, Ped target)`: the arrest the game's police do (tackle, cuffs).
const TASK_ARREST_PED: u64 = 0xE87A_8D4E_0C46_5875;
/// `CUFF_PED(Ped ped)` / `UNCUFF_PED(Ped ped)` / `IS_PED_CUFFED(Ped ped)`.
const CUFF_PED: u64 = 0x6918_2E8B_867E_FC85;
const UNCUFF_PED: u64 = 0x7078_03B0_98BF_90D3;
const IS_PED_CUFFED: u64 = 0x436E_F97A_8B1A_A64C;
/// `IS_PED_BEING_ARRESTED(Ped ped)`.
const IS_PED_BEING_ARRESTED: u64 = 0xBA01_2977_6F5F_60C5;

/// `GET_CLOSEST_VEHICLE_NODE_WITH_HEADING(Vector3 coords, Vector3* outPosition, float* outHeading,
/// int nodeType, float p6, BOOL p7)`: the closest point on a road, and the way the road runs.
const GET_CLOSEST_VEHICLE_NODE_WITH_HEADING: u64 = 0x34DB_CCAB_DC30_02B3;


/// `IS_PED_HUMAN(Ped ped)`: false for the animals (birds, dogs, ...), which are peds too.
const IS_PED_HUMAN: u64 = 0x566D_8862_467F_F9E2;

/// Which commands have been logged already (one bit each).
static LOGGED: AtomicU32 = AtomicU32::new(0);

/// Calls `hash` with `args`; whether the game has it. `bit` and `name` are for the log.
fn call(g: &Game<'_>, hash: u64, args: &Args, results: u32, bit: u32, name: &str) -> Option<zrox::commands::Results> {
    // SAFETY: each caller builds exactly the slots the NativeDB gives for that command (handles
    // and plain values only).
    let r = unsafe { g.call_by_hash(hash, args, results) };
    if LOGGED.fetch_or(1 << bit, Ordering::Relaxed) & (1 << bit) == 0 {
        zrox::log!("game command {name}: {}", if r.is_some() { "called" } else { "not in this game" });
    }
    r
}

/// Hands up for `ms` (-1: until told otherwise), facing `facing` if given.
pub fn hands_up(g: &Game<'_>, ped: &Ped<'_>, ms: i32, facing: Option<&Ped<'_>>) -> bool {
    let (Ok(h), f) = (ped.handle(), facing.and_then(|p| p.handle().ok())) else { return false };
    let mut a = Args::new();
    a.handle(h).i32(ms).handle(f.unwrap_or_default()).i32(if f.is_some() { 1000 } else { 0 }).i32(0);
    call(g, TASK_HANDS_UP, &a, 0, 0, "TASK_HANDS_UP").is_some()
}

/// Whether `ped` ignores the world around it and keeps to its orders.
pub fn keep_calm(g: &Game<'_>, ped: &Ped<'_>, on: bool) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(on);
    call(g, SET_BLOCKING_OF_NON_TEMPORARY_EVENTS, &a, 0, 1, "SET_BLOCKING_OF_NON_TEMPORARY_EVENTS").is_some()
}

/// `cop` arrests `target` the way the game's police do.
pub fn arrest(g: &Game<'_>, cop: &Ped<'_>, target: &Ped<'_>) -> bool {
    let (Ok(c), Ok(t)) = (cop.handle(), target.handle()) else { return false };
    let mut a = Args::new();
    a.handle(c).handle(t);
    call(g, TASK_ARREST_PED, &a, 0, 2, "TASK_ARREST_PED").is_some()
}

/// Puts `ped` in handcuffs, or takes them off.
pub fn cuff(g: &Game<'_>, ped: &Ped<'_>, on: bool) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h);
    if on {
        call(g, CUFF_PED, &a, 0, 3, "CUFF_PED").is_some()
    } else {
        call(g, UNCUFF_PED, &a, 0, 4, "UNCUFF_PED").is_some()
    }
}

/// Whether `ped` is in handcuffs (`None`: the game has no such command).
pub fn is_cuffed(g: &Game<'_>, ped: &Ped<'_>) -> Option<bool> {
    let h = ped.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, IS_PED_CUFFED, &a, 1, 5, "IS_PED_CUFFED").map(|r| r.bool())
}

/// Whether someone is arresting `ped` right now (`None`: the game has no such command).
pub fn is_being_arrested(g: &Game<'_>, ped: &Ped<'_>) -> Option<bool> {
    let h = ped.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, IS_PED_BEING_ARRESTED, &a, 1, 6, "IS_PED_BEING_ARRESTED").map(|r| r.bool())
}

/// `DRAW_LIGHT_WITH_RANGE(Vector3 pos, int r, int g, int b, float range, float intensity)`: a
/// light at `pos` for this frame (call it every frame to keep it lit).
const DRAW_LIGHT_WITH_RANGE: u64 = 0xF206_D80B_2D26_1FB3;
/// `SET_VEHICLE_LIGHTS(Vehicle vehicle, int state)`: 0 as normal, 1 off, 2 on.
const SET_VEHICLE_LIGHTS: u64 = 0x6AD3_5182_9D60_F5F1;

/// A coloured light at `at` for this frame, lighting `range` metres around it.
pub fn draw_light(g: &Game<'_>, at: zrox::Vec3, rgb: [u8; 3], range: f32, intensity: f32) -> bool {
    let mut a = Args::new();
    a.vec3(at).i32(i32::from(rgb[0])).i32(i32::from(rgb[1])).i32(i32::from(rgb[2])).f32(range).f32(intensity);
    call(g, DRAW_LIGHT_WITH_RANGE, &a, 0, 7, "DRAW_LIGHT_WITH_RANGE").is_some()
}

/// A vehicle's headlights: 0 as normal, 1 off, 2 on.
pub fn vehicle_lights(g: &Game<'_>, car: &Vehicle<'_>, state: i32) -> bool {
    let Ok(h) = car.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).i32(state);
    call(g, SET_VEHICLE_LIGHTS, &a, 0, 8, "SET_VEHICLE_LIGHTS").is_some()
}

/// The closest point on a road to `at` and the road's heading (radians, as Z-ROX's headings), if
/// there is one within `reach` metres. The one command here that writes through pointers: it
/// fills a vector (x, y, z, 0, as the game passes vectors) and a float; the buffer is twice the
/// size it needs, and the answer is only used if it is near `at`.
pub fn road_near(g: &Game<'_>, at: zrox::Vec3, reach: f32) -> Option<(zrox::Vec3, f32)> {
    #[repr(C, align(16))]
    struct Out([f32; 8]);
    let mut pos = Out([f32::NAN; 8]);
    let mut heading = f32::NAN;
    let mut a = Args::new();
    a.vec3(at).ptr(&mut pos as *mut Out).ptr(&mut heading as *mut f32).i32(1).f32(3.0).i32(0);
    let r = call(g, GET_CLOSEST_VEHICLE_NODE_WITH_HEADING, &a, 1, 9, "GET_CLOSEST_VEHICLE_NODE_WITH_HEADING")?;
    let p = zrox::Vec3::new(pos.0[0], pos.0[1], pos.0[2]);
    let ok = r.bool() && [p.x, p.y, p.z, heading].iter().all(|v| v.is_finite()) && p.distance(at) <= reach;
    ok.then(|| (p, heading.to_radians()))
}

/// Whether `ped` is a person (not a seagull or a dog). True if the game can't say.
pub fn is_human(g: &Game<'_>, ped: &Ped<'_>) -> bool {
    let Ok(h) = ped.handle() else { return true };
    let mut a = Args::new();
    a.handle(h);
    call(g, IS_PED_HUMAN, &a, 1, 11, "IS_PED_HUMAN").map_or(true, |r| r.bool())
}

/// The driver of `car`, if someone other than the player is driving it.
pub fn driver_of<'g>(car: &Vehicle<'g>) -> Option<Ped<'g>> {
    car.driver().ok().flatten().filter(|p| p.is_alive())
}

/// `GET_PED_RELATIONSHIP_GROUP_HASH(Ped ped)`: the name hash of the ped's relationship group.
const GET_PED_RELATIONSHIP_GROUP_HASH: u64 = 0x9D26_A0FB_8242_2FB7;

/// The relationship group `ped` is in (`None`: the game can't say).
pub fn relationship_group(g: &Game<'_>, ped: &Ped<'_>) -> Option<u32> {
    let h = ped.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, GET_PED_RELATIONSHIP_GROUP_HASH, &a, 1, 12, "GET_PED_RELATIONSHIP_GROUP_HASH").map(|r| r.u32())
}

/// Whether `ped` is one of the game's police (their relationship group is COP).
pub fn is_cop(g: &Game<'_>, ped: &Ped<'_>) -> bool {
    relationship_group(g, ped) == Some(zrox::RelationshipGroup::from_name("COP").hash())
}

/// `SET_ENABLE_HANDCUFFS(Ped ped, BOOL toggle, BOOL p2)`: the cuffed pose, hands behind the back
/// (and no fighting or climbing while it's on).
const SET_ENABLE_HANDCUFFS: u64 = 0x2A9A_BD05_20E5_074A;
/// `IS_PED_ARRESTING_ANY_PED(Ped ped)`: whether `ped` is in the middle of an arrest.
const IS_PED_ARRESTING_ANY_PED: u64 = 0x2AD2_42DA_5633_87A9;

/// The cuffed pose (hands behind the back) on or off.
pub fn handcuff_pose(g: &Game<'_>, ped: &Ped<'_>, on: bool) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(on).bool(false);
    call(g, SET_ENABLE_HANDCUFFS, &a, 0, 13, "SET_ENABLE_HANDCUFFS").is_some()
}

/// Whether `ped` is arresting someone right now (`None`: the game has no such command).
pub fn is_arresting(g: &Game<'_>, ped: &Ped<'_>) -> Option<bool> {
    let h = ped.handle().ok()?;
    let mut a = Args::new();
    a.handle(h);
    call(g, IS_PED_ARRESTING_ANY_PED, &a, 1, 14, "IS_PED_ARRESTING_ANY_PED").map(|r| r.bool())
}

/// `SET_ENTITY_VISIBLE(Entity entity, BOOL toggle)` (the NativeDB has it confirmed in the game).
const SET_ENTITY_VISIBLE: u64 = 0x37B2_7ED0_E86B_4B03;

/// Shows or hides `ped` (still there, just not drawn).
pub fn set_visible(g: &Game<'_>, ped: &Ped<'_>, on: bool) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(on);
    call(g, SET_ENTITY_VISIBLE, &a, 0, 15, "SET_ENTITY_VISIBLE").is_some()
}

/// `SET_ENTITY_AS_MISSION_ENTITY(Entity entity, BOOL scriptHost, BOOL grab)` and
/// `SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER(Vehicle vehicle, BOOL owned)`: the game keeps the car
/// (it isn't cleared away as traffic) and treats it as yours.
const SET_ENTITY_AS_MISSION_ENTITY: u64 = 0xF7D1_A791_23E6_3D77;
const SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER: u64 = 0x12C6_863A_44A5_C057;

/// Keeps `car` in the world as the player's own.
pub fn keep_vehicle(g: &Game<'_>, car: &Vehicle<'_>) -> bool {
    let Ok(h) = car.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(true).bool(true);
    let kept = call(g, SET_ENTITY_AS_MISSION_ENTITY, &a, 0, 16, "SET_ENTITY_AS_MISSION_ENTITY").is_some();
    let mut b = Args::new();
    b.handle(h).bool(true);
    call(g, SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER, &b, 0, 17, "SET_VEHICLE_HAS_BEEN_OWNED_BY_PLAYER");
    kept
}

/// `CLEAR_PED_TASKS_IMMEDIATELY(Ped ped, BOOL p1, BOOL resetCrouch)`: stops what the ped is doing
/// at once; a ped in a vehicle is put straight out of it.
const CLEAR_PED_TASKS_IMMEDIATELY: u64 = 0x834C_DF67_555C_B075;
/// `DELETE_PED(Ped* ped)`.
const DELETE_PED: u64 = 0x066C_9A3A_33F1_0EBF;

/// Stops everything `ped` is doing right away (out of a vehicle, if in one).
pub fn clear_tasks_now(g: &Game<'_>, ped: &Ped<'_>) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(false).bool(false);
    call(g, CLEAR_PED_TASKS_IMMEDIATELY, &a, 0, 18, "CLEAR_PED_TASKS_IMMEDIATELY").is_some()
}

/// Removes `ped` the way a mission script does: made the script's own first, then deleted.
pub fn delete_ped(g: &Game<'_>, ped: &Ped<'_>) -> bool {
    let Ok(h) = ped.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(true).bool(true);
    call(g, SET_ENTITY_AS_MISSION_ENTITY, &a, 0, 16, "SET_ENTITY_AS_MISSION_ENTITY");
    let mut slot = [h.0[0], h.0[1], 0, 0];
    let mut b = Args::new();
    b.ptr(slot.as_mut_ptr());
    call(g, DELETE_PED, &b, 0, 19, "DELETE_PED").is_some()
}

/// Empties `car` of everyone but the player: each is taken out, then removed (Z-ROX first, then
/// the game's own delete), and as a last resort put 60 m away. How many are still inside.
pub fn empty_vehicle(g: &Game<'_>, car: &Vehicle<'_>) -> zrox::Result<usize> {
    let me = g.player()?.handle()?;
    let inside = car.occupants()?;
    for (_, p) in inside {
        if p.handle().ok() == Some(me) {
            continue;
        }
        let at = p.position().ok();
        clear_tasks_now(g, &p);
        if p.entity().delete().is_ok() {
            continue;
        }
        delete_ped(g, &p);
        if p.is_alive() {
            if let Some(at) = at {
                let _ = p.teleport(at + zrox::Vec3::new(60.0, 60.0, 0.0));
            }
        }
    }
    Ok(car.occupants()?.into_iter().filter(|(_, p)| p.handle().ok() != Some(me)).count())
}

/// `SET_VEHICLE_FIXED`, `SET_VEHICLE_ENGINE_HEALTH`, `SET_VEHICLE_BODY_HEALTH`.
const SET_VEHICLE_FIXED: u64 = 0x562E_51A9_867E_ED7D;
const SET_VEHICLE_ENGINE_HEALTH: u64 = 0x74B9_AB10_7423_A466;
const SET_VEHICLE_BODY_HEALTH: u64 = 0x0D73_985F_AA33_551B;

/// Repairs `car`: body, engine, glass, the lot.
pub fn fix_vehicle(g: &Game<'_>, car: &Vehicle<'_>) -> bool {
    let Ok(h) = car.handle() else { return false };
    let mut a = Args::new();
    a.handle(h);
    let ok = call(g, SET_VEHICLE_FIXED, &a, 0, 20, "SET_VEHICLE_FIXED").is_some();
    let mut b = Args::new();
    b.handle(h).f32(1000.0);
    call(g, SET_VEHICLE_ENGINE_HEALTH, &b, 0, 21, "SET_VEHICLE_ENGINE_HEALTH");
    call(g, SET_VEHICLE_BODY_HEALTH, &b, 0, 22, "SET_VEHICLE_BODY_HEALTH");
    ok
}

/// `SET_VEHICLE_ACT_AS_IF_HAS_SIREN_ON(Vehicle vehicle, BOOL on)`: the game's traffic and people
/// treat the car as one with its siren going.
const SET_VEHICLE_ACT_AS_IF_HAS_SIREN_ON: u64 = 0x3133_9639_6BBC_68B5;
/// `SET_VEHICLE_INDICATOR_LIGHTS(Vehicle vehicle, BOOL turnSignal, BOOL on)`: 0 the right, 1 the left.
const SET_VEHICLE_INDICATOR_LIGHTS: u64 = 0x1561_A233_A564_614A;
/// `SET_VEHICLE_INTERIORLIGHT(Vehicle vehicle, BOOL on)`.
const SET_VEHICLE_INTERIORLIGHT: u64 = 0x0A0E_B658_A091_99B2;
/// `SET_VEHICLE_FULLBEAM(Vehicle vehicle, BOOL on)`.
const SET_VEHICLE_FULLBEAM: u64 = 0x9408_EC23_8C9C_66B2;

fn vehicle_bool(g: &Game<'_>, car: &Vehicle<'_>, hash: u64, on: bool, bit: u32, name: &str) -> bool {
    let Ok(h) = car.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(on);
    call(g, hash, &a, 0, bit, name).is_some()
}

/// The game's traffic reacts to `car` as to one with its siren on.
pub fn siren_for_traffic(g: &Game<'_>, car: &Vehicle<'_>, on: bool) -> bool {
    vehicle_bool(g, car, SET_VEHICLE_ACT_AS_IF_HAS_SIREN_ON, on, 23, "SET_VEHICLE_ACT_AS_IF_HAS_SIREN_ON")
}

/// A turn signal: `left` or the right one, on or off.
pub fn indicator(g: &Game<'_>, car: &Vehicle<'_>, left: bool, on: bool) -> bool {
    let Ok(h) = car.handle() else { return false };
    let mut a = Args::new();
    a.handle(h).bool(left).bool(on);
    call(g, SET_VEHICLE_INDICATOR_LIGHTS, &a, 0, 24, "SET_VEHICLE_INDICATOR_LIGHTS").is_some()
}

/// The light inside the car.
pub fn interior_light(g: &Game<'_>, car: &Vehicle<'_>, on: bool) -> bool {
    vehicle_bool(g, car, SET_VEHICLE_INTERIORLIGHT, on, 25, "SET_VEHICLE_INTERIORLIGHT")
}

/// High beams.
pub fn full_beam(g: &Game<'_>, car: &Vehicle<'_>, on: bool) -> bool {
    vehicle_bool(g, car, SET_VEHICLE_FULLBEAM, on, 26, "SET_VEHICLE_FULLBEAM")
}
