//! You, the officer: name, rank, badge number and signature, as the launcher asks for them and
//! TenEight.IdCheck puts them on your VCPD ID card.
//!
//! Name, rank and badge number go in TenEight.IdCheck.toml (`officer_name`, `officer_rank`,
//! `badge_number` under `[mod]`), the rest of that file left as it is. The signature goes in
//! signature.txt, one stroke per line; with no signature the mod writes one from your name.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::kit::home;
use crate::sign;

const SETTINGS: &str = "TenEight.IdCheck.toml";
const SIGNATURE: &str = "signature.txt";
/// The ID check's own store, where it keeps a name and number it made up.
const STORE: &str = "store.txt";

#[derive(Clone, Default)]
pub struct Officer {
    pub first: String,
    pub last: String,
    pub rank: String,
    pub badge: String,
    /// The signature as drawn: strokes of points, y down.
    pub strokes: Vec<Vec<(f32, f32)>>,
}

impl Officer {
    pub fn name(&self) -> String {
        format!("{} {}", self.first.trim(), self.last.trim()).trim().to_string()
    }
}

/// What was saved last time (or what the mod made up, if nothing was).
pub fn load() -> Officer {
    let settings = fs::read_to_string(home().join(SETTINGS)).unwrap_or_default();
    let store = fs::read_to_string(home().join(STORE)).unwrap_or_default();
    let get = |key: &str| setting(&settings, key).filter(|v| !v.is_empty()).or_else(|| stored(&store, key));
    let name = get("officer_name").unwrap_or_default();
    let (first, last) = match name.split_once(' ') {
        Some((f, l)) => (f.to_string(), l.trim().to_string()),
        None => (name, String::new()),
    };
    Officer {
        first,
        last,
        rank: setting(&settings, "officer_rank").filter(|v| !v.is_empty()).unwrap_or_else(|| "Police Officer".into()),
        badge: get("badge_number").unwrap_or_else(new_badge),
        strokes: fs::read_to_string(home().join(SIGNATURE)).map(|t| sign::parse(&t)).unwrap_or_default(),
    }
}

/// Writes it where TenEight.IdCheck reads it.
pub fn save(o: &Officer) -> Result<(), String> {
    let path = home().join(SETTINGS);
    let mut text = fs::read_to_string(&path).unwrap_or_default();
    text = set(&text, "officer_name", &clean(&o.name()));
    text = set(&text, "officer_rank", &clean(&o.rank));
    text = set(&text, "badge_number", &clean(&o.badge));
    fs::write(&path, text).map_err(|e| format!("Couldn't save {}: {e}", path.display()))?;

    let sig: PathBuf = home().join(SIGNATURE);
    if o.strokes.iter().all(|s| s.is_empty()) {
        match fs::remove_file(&sig) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(format!("Couldn't remove {}: {e}", sig.display())),
            _ => {}
        }
        return Ok(());
    }
    let mut out = String::from(
        "# Your signature, drawn in TenEight.exe. TenEight.IdCheck signs your VCPD ID with it.\r\n\
         # Delete this file and it writes one from your name instead.\r\n",
    );
    for s in o.strokes.iter().filter(|s| !s.is_empty()) {
        let pts: Vec<String> = s.iter().map(|(x, y)| format!("{x:.1},{y:.1}")).collect();
        out.push_str(&pts.join(" "));
        out.push_str("\r\n");
    }
    fs::write(&sig, out).map_err(|e| format!("Couldn't save {}: {e}", sig.display()))
}

/// A badge number like the game's ("782023-019"), different every time.
pub fn new_badge() -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = (t ^ (u64::from(std::process::id()) << 32)) | 1;
    let mut b = String::new();
    for i in 0..9 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        if i == 6 {
            b.push('-');
        }
        b.push((b'0' + (x % 10) as u8) as char);
    }
    b
}

/// What a settings file can hold in quotes.
fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && *c != '"' && *c != '\\').collect::<String>().trim().to_string()
}

/// `key`'s value under `[mod]`, quotes taken off.
fn setting(text: &str, key: &str) -> Option<String> {
    let mut section = String::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            section = t.trim_matches(|c| c == '[' || c == ']').trim().to_string();
            continue;
        }
        if section != "mod" {
            continue;
        }
        if let Some((k, v)) = t.split_once('=') {
            if k.trim() == key {
                let v = v.split('#').next().unwrap_or("").trim();
                return Some(v.trim_matches('"').to_string());
            }
        }
    }
    None
}

/// `text` with `key = "value"` under `[mod]`: the line replaced where it is, or added at the end
/// of the section (which is made if it isn't there).
fn set(text: &str, key: &str, value: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("{key} = \"{value}\"");
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut section = String::new();
    let mut end_of_mod = None;
    for (i, l) in lines.iter_mut().enumerate() {
        let t = l.trim();
        if t.starts_with('[') {
            section = t.trim_matches(|c| c == '[' || c == ']').trim().to_string();
            continue;
        }
        if section != "mod" {
            continue;
        }
        if t.split_once('=').is_some_and(|(k, _)| k.trim() == key) {
            *l = line;
            return lines.join(nl) + nl;
        }
        if !t.is_empty() && !t.starts_with('#') {
            end_of_mod = Some(i);
        }
    }
    match end_of_mod {
        Some(i) => lines.insert(i + 1, line),
        None => {
            match lines.iter().position(|l| l.trim() == "[mod]") {
                Some(i) => lines.insert(i + 1, line),
                None => {
                    lines.push(String::new());
                    lines.push("[mod]".into());
                    lines.push(line);
                }
            }
        }
    }
    lines.join(nl) + nl
}

/// A value from the Z-ROX store file (`key<TAB>value` lines).
fn stored(text: &str, key: &str) -> Option<String> {
    text.lines().filter(|l| !l.starts_with('#')).find_map(|l| {
        let (k, v) = l.trim_end_matches('\r').split_once('\t')?;
        (k == key).then(|| v.replace("\\t", "\t").replace("\\\\", "\\")).filter(|v| !v.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_in_place_and_adds() {
        let t = "[keys]\nask_for_id = \"I\"\n\n[mod]\nink = \"#000000\"\nofficer_name = \"\"\n\n# end\n";
        let t = set(t, "officer_name", "Dana Whitlock");
        assert!(t.contains("officer_name = \"Dana Whitlock\"\n\n# end"));
        let t = set(&t, "badge_number", "123456-789");
        assert!(t.contains("officer_name = \"Dana Whitlock\"\nbadge_number = \"123456-789\"\n"));
        assert_eq!(setting(&t, "badge_number").as_deref(), Some("123456-789"));
        assert_eq!(setting(&t, "ask_for_id"), None);
        let t = set("", "officer_rank", "Sergeant");
        assert_eq!(setting(&t, "officer_rank").as_deref(), Some("Sergeant"));
    }
}
