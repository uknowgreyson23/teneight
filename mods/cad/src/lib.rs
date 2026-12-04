//! TenEight.Cad: the game's side of the CAD link.
//!
//! A CAD outside the game (Spillman CAD, through TenEight.exe's link) needs to know where your
//! unit is and what you're doing, and to send things back. This part writes, in its folder
//! (`mods\teneight-cad\`):
//!
//! - `live.json`, about once a second: you (name, badge, unit), on duty or not, where you are
//!   and which way you face, whether you're in a car, your lights and siren, the game's date and
//!   time, and the traffic stop going on, if any.
//! - `events.json`: the last hundred things that happened, numbered: ID checks, traffic stops
//!   and how they ended (citation number), runners, tackles, arrests, releases, backup, going on
//!   and off duty, each with where it happened.
//!
//! and reads `inbox.jsonl`, one command per line, which TenEight.exe writes for the CAD:
//! `{"cmd":"waypoint","x":..,"y":..}`, `{"cmd":"clear_waypoint"}`, `{"cmd":"notify","text":".."}`.

#![no_std]

extern crate alloc;

#[path = "../../shared/today.rs"]
mod today;

use alloc::format;
use alloc::rc::Rc;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::cell::RefCell;

use zrox::{Args, Flow, Game, Mod, Result, Value, Vec3};

zrox::register!(register);

/// The events passed on to the CAD.
const EVENTS: &[&str] = &[
    "teneight.on_duty",
    "teneight.off_duty",
    "teneight.id_checked",
    "teneight.pulled_over",
    "teneight.stop_fled",
    "teneight.stop_ended",
    "teneight.stopped",
    "teneight.ran",
    "teneight.tackled",
    "teneight.detained",
    "teneight.in_car",
    "teneight.released",
    "teneight.backup",
];

struct Event {
    seq: u64,
    kind: String,
    args: Vec<String>,
    at: Vec3,
    clock: (u32, u32),
}

#[derive(Default)]
struct State {
    events: Vec<Event>,
    seq: u64,
    dirty: bool,
}

struct Config {
    unit: String,
}

fn register(m: &mut Mod) {
    m.author("TenEight").description("The CAD link: your unit and what happens, for Spillman CAD");
    let cfg = Rc::new(Config {
        unit: m.setting("unit").map(str::trim).filter(|v| !v.is_empty()).unwrap_or("1-ADAM-12").to_ascii_uppercase(),
    });
    let st = Rc::new(RefCell::new(State::default()));

    for name in EVENTS {
        let s = st.clone();
        m.on(name, move |g, e| {
            let at = g.player().and_then(|p| p.position()).unwrap_or(Vec3::ZERO);
            let mut s = s.borrow_mut();
            s.seq += 1;
            let seq = s.seq;
            let kind = e.name.trim_start_matches("teneight.").to_string();
            let args = e.args.iter().map(text).collect();
            s.events.push(Event { seq, kind, args, at, clock: g.clock() });
            if s.events.len() > 100 {
                s.events.remove(0);
            }
            s.dirty = true;
            Ok(())
        });
    }

    // Where you are, in game positions: what lines a Vice City map image up (map_world).
    m.action("where_am_i", zrox::Chord::new(zrox::Key::M).ctrl(), |g| {
        let p = g.player()?.position()?;
        zrox::log!("cad: you are at {:.0}, {:.0}", p.x, p.y);
        g.help_text(&format!("You are at {:.0}, {:.0} (east, north). Written to zrox.log too.", p.x, p.y), 6000)
    });

    let (c, s) = (cfg.clone(), st.clone());
    m.on_start(move |g| {
        let (c, s) = (c.clone(), s.clone());
        // A new game session starts the numbers over; the CAD notices the drop.
        let _ = g.write_mod_file("events.json", b"{\"events\":[]}");
        g.every(1000, move |g| {
            let _ = tick(g, &c, &s);
            Ok(Flow::Continue)
        });
        Ok(())
    });
}

fn tick(g: &Game<'_>, cfg: &Config, st: &Rc<RefCell<State>>) -> Result<()> {
    g.write_mod_file("live.json", live(g, cfg).as_bytes())?;
    {
        let mut s = st.borrow_mut();
        if s.dirty {
            s.dirty = false;
            g.write_mod_file("events.json", events(&s).as_bytes())?;
        }
    }
    if let Ok(text) = g.read_mod_text("inbox.jsonl") {
        g.delete_mod_file("inbox.jsonl")?;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Err(e) = command(g, line) {
                zrox::log!("cad: {line}: {e:?}");
            }
        }
    }
    Ok(())
}

/// One command from the CAD.
fn command(g: &Game<'_>, line: &str) -> Result<()> {
    match field_str(line, "cmd").as_deref() {
        Some("waypoint") => {
            let (Some(x), Some(y)) = (field_num(line, "x"), field_num(line, "y")) else { return Ok(()) };
            g.set_waypoint(Vec3::new(x, y, 0.0))?;
            g.notify("CAD: waypoint set.")
        }
        Some("clear_waypoint") => g.clear_waypoint(),
        Some("notify") => {
            let text = field_str(line, "text").unwrap_or_default();
            if text.is_empty() {
                return Ok(());
            }
            g.help_text(&format!("CAD: {}", text.chars().take(160).collect::<String>()), 6000)
        }
        _ => Ok(()),
    }
}

/// You, right now.
fn live(g: &Game<'_>, cfg: &Config) -> String {
    let me = g.player().ok();
    let pos = me.as_ref().and_then(|p| p.position().ok()).unwrap_or(Vec3::ZERO);
    let heading = me.as_ref().and_then(|p| p.heading().ok()).unwrap_or(0.0);
    let car = me.as_ref().and_then(|p| p.vehicle().ok().flatten());
    let speed = car.as_ref().and_then(|c| c.speed().ok()).unwrap_or(0.0);
    let ask = |module: &str, name: &str| g.call_export(module, name, &Args::new()).ok();
    let on_duty = ask("teneight-duty", "on_duty").and_then(|a| a.bool(0)).unwrap_or(false);
    let officer = ask("ten_eight", "officer");
    let name = officer.as_ref().and_then(|a| a.str(0)).unwrap_or("").to_string();
    let badge = officer.as_ref().and_then(|a| a.str(1)).unwrap_or("").to_string();
    let els = ask("teneight-els", "state");
    let stage = els.as_ref().and_then(|a| a.int(0)).unwrap_or(0);
    let siren = els.as_ref().and_then(|a| a.bool(1)).unwrap_or(false);
    let stopped = ask("teneight-traffic", "stopped").and_then(|a| a.bool(0)).unwrap_or(false);
    let held = ask("teneight-detain", "held").and_then(|a| a.bool(0)).unwrap_or(false);
    let d = today::today(g);
    let (h, mi) = g.clock();
    // Headings come in radians; the CAD wants degrees, north 0, clockwise.
    let mut deg = 360.0 - heading * 57.295_78;
    while deg >= 360.0 {
        deg -= 360.0;
    }
    while deg < 0.0 {
        deg += 360.0;
    }
    // Whole degrees, 0 to 359 (359.6 rounds to 0, not 360).
    let deg = ((deg + 0.5) as u32) % 360;
    format!(
        "{{\"game\":\"gta6\",\"t\":{},\"onDuty\":{on_duty},\"unit\":{},\"officer\":{},\"badge\":{},\
         \"x\":{:.1},\"y\":{:.1},\"z\":{:.1},\"heading\":{},\"inVehicle\":{},\"speed\":{:.1},\
         \"lights\":{stage},\"siren\":{siren},\"trafficStop\":{stopped},\"holding\":{held},\
         \"date\":\"{:02}/{:02}/{}\",\"clock\":\"{h:02}:{mi:02}\"}}",
        g.now_ms(),
        json(&cfg.unit),
        json(&name),
        json(&badge),
        pos.x,
        pos.y,
        pos.z,
        deg,
        car.is_some(),
        speed,
        d.month,
        d.day,
        d.year,
    )
}

fn events(s: &State) -> String {
    let mut o = String::from("{\"events\":[");
    for (i, e) in s.events.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        let args: Vec<String> = e.args.iter().map(|a| json(a)).collect();
        o.push_str(&format!(
            "\n{{\"seq\":{},\"kind\":{},\"args\":[{}],\"x\":{:.1},\"y\":{:.1},\"clock\":\"{:02}:{:02}\"}}",
            e.seq,
            json(&e.kind),
            args.join(","),
            e.at.x,
            e.at.y,
            e.clock.0,
            e.clock.1
        ));
    }
    o.push_str("\n]}");
    o
}

fn text(v: &Value) -> String {
    match v {
        Value::Int(i) => i.to_string(),
        Value::Float(f) => format!("{f}"),
        Value::Bool(b) => b.to_string(),
        Value::Str(s) => s.clone(),
        Value::Vec3(p) => format!("{:.1},{:.1},{:.1}", p.x, p.y, p.z),
    }
}

fn json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push(' '),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// `"key":"value"` out of a line of JSON.
fn field_str(line: &str, key: &str) -> Option<String> {
    let at = line.find(&format!("\"{key}\""))?;
    let rest = line[at + key.len() + 2..].trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => {
                if let Some(n) = chars.next() {
                    out.push(match n {
                        'n' => ' ',
                        c => c,
                    });
                }
            }
            c => out.push(c),
        }
    }
    None
}

/// `"key":number` out of a line of JSON.
fn field_num(line: &str, key: &str) -> Option<f32> {
    let at = line.find(&format!("\"{key}\""))?;
    let rest = line[at + key.len() + 2..].trim_start().strip_prefix(':')?.trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.' || c == 'e' || c == 'E' || c == '+')).unwrap_or(rest.len());
    rest[..end].parse().ok().filter(|v: &f32| v.is_finite())
}
