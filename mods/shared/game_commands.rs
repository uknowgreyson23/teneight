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
