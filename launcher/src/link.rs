//! The CAD link: a small web server on this PC only (http://127.0.0.1:8190) that a CAD outside
//! the game talks to. TenEight.Cad, inside the game, writes your unit and what happens to
//! `<game>\mods\teneight-cad\` (live.json, events.json); this passes them on, and hands commands
//! the other way (inbox.jsonl). It also serves the script that links Spillman CAD
//! (`cad-link/teneight-cad-link.js`) and, if you exported one, the Vice City map.
//!
//!   GET  /live                  {"connected": bool, "live": {...}} (connected: updated in the last 5 s)
//!   GET  /events                {"events": [...]}
//!   POST /command               one JSON command, passed to the game (waypoint, clear_waypoint, notify)
//!   GET  /map.json              {"image": bool, "world": [left, bottom, right, top] or null}
//!   GET  /map.png               the Vice City map (cad\vice_city_map.png next to TenEight.exe)
//!   GET  /teneight-cad-link.js  the Spillman CAD link

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use crate::kit;

pub const PORT: u16 = 8190;
const SCRIPT: &str = include_str!("../../cad-link/teneight-cad-link.js");

/// Starts the server in the background. Returns false if the port is taken (another TenEight).
pub fn start() -> bool {
    let Ok(listener) = TcpListener::bind(("127.0.0.1", PORT)) else { return false };
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let _ = serve(stream);
            });
        }
    });
    true
}

/// Where TenEight.Cad writes: `<game>\mods\teneight-cad`.
fn cad_dir() -> PathBuf {
    let mods = kit::game_dir().map(|g| g.join("mods")).or_else(|| kit::home().parent().map(PathBuf::from)).unwrap_or_else(kit::home);
    mods.join("teneight-cad")
}

fn serve(mut stream: TcpStream) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("/").to_string());
    let path = target.split('?').next().unwrap_or("/").to_string();
    let mut length = 0usize;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h)? == 0 || h.trim().is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                length = v.trim().parse().unwrap_or(0).min(64 * 1024);
            }
        }
    }
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body)?;

    let (status, kind, data): (&str, &str, Vec<u8>) = match (method.as_str(), path.as_str()) {
        ("OPTIONS", _) => ("204 No Content", "text/plain", Vec::new()),
        ("GET", "/live") => ("200 OK", "application/json", live().into_bytes()),
        ("GET", "/events") => {
            let text = fs::read_to_string(cad_dir().join("events.json")).unwrap_or_else(|_| "{\"events\":[]}".into());
            ("200 OK", "application/json", text.into_bytes())
        }
        ("POST", "/command") => match command(&body) {
            Ok(()) => ("200 OK", "application/json", b"{\"ok\":true}".to_vec()),
            Err(e) => ("400 Bad Request", "application/json", format!("{{\"ok\":false,\"message\":{e:?}}}").into_bytes()),
        },
        ("GET", "/map.json") => ("200 OK", "application/json", map_info().into_bytes()),
        ("GET", "/map.png") => match map_image() {
            Some(bytes) => ("200 OK", "image/png", bytes),
            None => ("404 Not Found", "text/plain", b"no map".to_vec()),
        },
        ("GET", "/teneight-cad-link.js") => ("200 OK", "application/javascript; charset=utf-8", SCRIPT.as_bytes().to_vec()),
        ("GET", "/") => ("200 OK", "text/plain; charset=utf-8", b"TenEight CAD link. See README.txt, \"The CAD\".".to_vec()),
        _ => ("404 Not Found", "text/plain", b"not here".to_vec()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Access-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type\r\nConnection: close\r\n\r\n",
        data.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&data)?;
    stream.flush()
}

/// The game's live.json, and whether it's fresh (the game is running with TenEight.Cad).
fn live() -> String {
    let file = cad_dir().join("live.json");
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| SystemTime::now().duration_since(t).ok())
        .is_some_and(|age| age < Duration::from_secs(5));
    match fs::read_to_string(&file) {
        Ok(text) if text.trim_start().starts_with('{') => format!("{{\"connected\":{fresh},\"live\":{}}}", text.trim()),
        _ => "{\"connected\":false,\"live\":null}".into(),
    }
}

/// One command for the game: a JSON object on one line, added to the game's inbox.
fn command(body: &[u8]) -> Result<(), String> {
    let text = std::str::from_utf8(body).map_err(|_| "not text")?.trim().replace(['\r', '\n'], " ");
    if !text.starts_with('{') || !text.ends_with('}') || text.len() > 2000 {
        return Err("one JSON object, please".into());
    }
    let dir = cad_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut f = fs::OpenOptions::new().create(true).append(true).open(dir.join("inbox.jsonl")).map_err(|e| e.to_string())?;
    writeln!(f, "{text}").map_err(|e| e.to_string())
}

/// `map_world` from TenEight.Cad.toml: the game positions of the map image's left, bottom, right
/// and top edges.
fn map_info() -> String {
    let toml = fs::read_to_string(kit::home().join("TenEight.Cad.toml")).unwrap_or_default();
    let world = toml.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        if k.trim() != "map_world" {
            return None;
        }
        let nums: Vec<f64> = v.trim().trim_matches('"').split(',').filter_map(|n| n.trim().parse().ok()).collect();
        (nums.len() == 4 && nums[0] < nums[2] && nums[1] < nums[3]).then_some(nums)
    });
    let world = world.map_or("null".to_string(), |w| format!("[{},{},{},{}]", w[0], w[1], w[2], w[3]));
    format!("{{\"image\":{},\"world\":{world}}}", map_image_path().is_some())
}

fn map_image_path() -> Option<PathBuf> {
    let p = kit::home().join("cad").join("vice_city_map.png");
    p.is_file().then_some(p)
}

fn map_image() -> Option<Vec<u8>> {
    fs::read(map_image_path()?).ok()
}
