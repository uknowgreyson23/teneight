// Bringing your settings files up to date.
//
// Each TenEight.*.toml is the new version's file (its comments, its order, the settings added
// since) with your values put back in. A value you never changed from an old default that has
// since changed (the ticket key that moved off Y, say) takes the new default instead: those are
// listed in RETIRED. Settings you added that the new file doesn't have are kept at the end of
// their section.

/// Old defaults that changed: file, section, key, the old value. A setting that still holds one
/// of these was never changed by you, so it takes the new default.
const RETIRED: &[(&str, &str, &str, &str)] = &[
    // v0.0.5
    ("TenEight.IdCheck.toml", "mod", "card_width", "700"),
    ("TenEight.IdCheck.toml", "mod", "ink", "\"#3a3a3e\""),
    ("TenEight.IdCheck.toml", "mod", "show_seconds", "8"),
    // v0.3.1: Y is get in / out of a car on the keyboard pads, H a stick click on Darner's.
    ("TenEight.Traffic.toml", "keys", "ticket", "\"Y\""),
    ("TenEight.Traffic.toml", "keys", "warning", "\"Shift+Y\""),
    ("TenEight.ELS.toml", "keys", "horn", "\"H\""),
    ("TenEight.ELS.toml", "mod", "horn_key", "\"H\""),
    // v0.3.1: GTA VI's taser is the Coil Shocker, and its Baton can't be carried.
    ("TenEight.Loadout.toml", "mod", "taser", "\"Taser|Stun Gun\""),
    ("TenEight.Loadout.toml", "mod", "baton", "\"Nightstick|Baton\""),
    // v0.3.2: "Police" picked the Brute Police Riot truck.
    ("TenEight.Patrol.toml", "mod", "car", "\"Police Cruiser|Police Interceptor|Sheriff Cruiser|Police|Sheriff\""),
];

/// `key = value` on one line: the key and the value as written (trimmed).
fn setting(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    if t.starts_with('#') || t.starts_with('[') {
        return None;
    }
    let (k, v) = t.split_once('=')?;
    let k = k.trim();
    let ok = !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    ok.then(|| (k, v.trim()))
}

/// `[name]` on one line: the name.
fn section(line: &str) -> Option<&str> {
    let t = line.trim();
    t.strip_prefix('[')?.strip_suffix(']').map(str::trim)
}

/// Every setting in `text`: (section, key, value), in order.
fn settings(text: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut sec = String::new();
    for line in text.lines() {
        if let Some(s) = section(line) {
            sec = s.to_string();
        } else if let Some((k, v)) = setting(line) {
            out.push((sec.clone(), k.to_string(), v.to_string()));
        }
    }
    out
}

/// The new file `new` (file name `name`) with the values from your file `old`.
pub fn merge(name: &str, new: &str, old: &str) -> String {
    let yours = settings(old);
    let retired = |sec: &str, key: &str, value: &str| {
        RETIRED.iter().any(|&(f, s, k, v)| f.eq_ignore_ascii_case(name) && s == sec && k == key && v == value)
    };
    let in_new = settings(new);
    let has = |sec: &str, key: &str| in_new.iter().any(|(s, k, _)| s == sec && k == key);
    // Yours that the new file doesn't have, by section.
    let extra = |sec: &str| -> Vec<String> {
        yours.iter().filter(|(s, k, _)| s == sec && !has(s, k)).map(|(_, k, v)| format!("{k} = {v}")).collect()
    };

    let eol = if new.contains("\r\n") { "\r\n" } else { "\n" };
    let mut out: Vec<String> = Vec::new();
    let mut sec = String::new();
    let mut sections = vec![String::new()];
    // Puts the extra settings of the section just finished before any blank lines that end it.
    let close = |out: &mut Vec<String>, sec: &str| {
        let more = extra(sec);
        if more.is_empty() {
            return;
        }
        let mut blanks = 0;
        while out.last().is_some_and(|l| l.trim().is_empty()) {
            out.pop();
            blanks += 1;
        }
        out.extend(more);
        out.extend(std::iter::repeat_n(String::new(), blanks));
    };
    for line in new.lines() {
        if let Some(s) = section(line) {
            close(&mut out, &sec);
            sec = s.to_string();
            sections.push(sec.clone());
            out.push(line.to_string());
            continue;
        }
        if let Some((k, v)) = setting(line) {
            if let Some((_, _, mine)) = yours.iter().find(|(s, key, _)| *s == sec && key == k) {
                if mine != v && !retired(&sec, k, mine) {
                    out.push(format!("{k} = {mine}"));
                    continue;
                }
            }
        }
        out.push(line.to_string());
    }
    close(&mut out, &sec);
    // Whole sections of yours the new file doesn't have.
    let mut missing: Vec<&str> = Vec::new();
    for (s, _, _) in &yours {
        if !sections.iter().any(|n| n == s) && !missing.contains(&s.as_str()) {
            missing.push(s);
        }
    }
    for s in missing {
        if out.last().is_some_and(|l| !l.trim().is_empty()) {
            out.push(String::new());
        }
        out.push(format!("[{s}]"));
        out.extend(extra(s));
    }
    let mut text = out.join(eol);
    text.push_str(eol);
    text
}

#[cfg(test)]
mod tests {
    use super::merge;

    const NEW: &str = "# Traffic.\n\n[keys]\n# Ticket.\nticket = \"V\"\nwarning = \"Shift+V\"\n\n[mod]\nreach_m = 45\nrun_percent = 10\n";

    #[test]
    fn keeps_changes_and_drops_old_defaults() {
        let old = "[keys]\nticket = \"Y\"\nwarning = \"Ctrl+W\"\n\n[mod]\nreach_m = 60\n";
        let got = merge("TenEight.Traffic.toml", NEW, old);
        assert!(got.contains("ticket = \"V\""), "old default replaced: {got}");
        assert!(got.contains("warning = \"Ctrl+W\""), "your key kept: {got}");
        assert!(got.contains("reach_m = 60"), "your value kept: {got}");
        assert!(got.contains("run_percent = 10"), "new setting added: {got}");
        assert!(got.contains("# Ticket."), "new comments: {got}");
    }

    #[test]
    fn keeps_settings_the_new_file_lacks() {
        let old = "[keys]\nticket = \"V\"\nhonk = \"B\"\n\n[mod]\nreach_m = 45\n\n[extra]\nx = 1\n";
        let got = merge("TenEight.Traffic.toml", NEW, old);
        let keys = got.find("[keys]").unwrap();
        let module = got.find("[mod]").unwrap();
        let honk = got.find("honk = \"B\"").unwrap();
        assert!(keys < honk && honk < module, "kept in its section: {got}");
        assert!(got.contains("[extra]\nx = 1"), "whole section kept: {got}");
    }

    #[test]
    fn unchanged_file_stays_the_same() {
        assert_eq!(merge("TenEight.Traffic.toml", NEW, NEW), NEW);
    }
}
