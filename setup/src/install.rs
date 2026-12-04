//! What setup does, a step at a time, and how it takes TenEight out again.
//!
//! TenEight goes in `<mods folder>\ten_eight`. An older install in `mods\TenEight` (v0.0.4 to
//! v0.0.6) is moved over first: its settings, ID cards, signature and store come along, the rest
//! is replaced. Settings files that are already there are never overwritten.

use std::ffi::c_void;
use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE,
    REG_DWORD, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
};
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::Shell::{SHGetKnownFolderPath, FOLDERID_Desktop, FOLDERID_Programs};

use crate::payload::FILES;
use crate::sheet::wide;

/// The folder TenEight goes in, inside the mods folder.
pub const FOLDER: &str = "ten_eight";
/// What setup calls itself once it's installed (it takes TenEight out again).
pub const SETUP_NAME: &str = "TenEight Setup.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TenEight";
const GAME_EXE: &str = "game_scarlett_master.exe";

/// What to install where.
#[derive(Clone)]
pub struct Plan {
    pub mods: PathBuf,
    pub desktop: bool,
    pub start_menu: bool,
    /// A folder of exported card textures to make the ID cards from.
    pub textures: Option<PathBuf>,
    /// Link Spillman CAD (installed there) to the game through TenEight.
    pub link_cad: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Mods,
    Old,
    Files,
    Uninstaller,
    Shortcuts,
    Cards,
    Cad,
}

impl Step {
    pub fn label(self) -> &'static str {
        match self {
            Step::Mods => "Make the mods folder",
            Step::Old => "Move the old TenEight over",
            Step::Files => "Copy TenEight",
            Step::Uninstaller => "Add it to Installed apps",
            Step::Shortcuts => "Make the shortcuts",
            Step::Cards => "Make the ID cards",
            Step::Cad => "Link Spillman CAD",
        }
    }
}

impl Plan {
    pub fn dest(&self) -> PathBuf {
        self.mods.join(FOLDER)
    }

    /// An earlier TenEight (mods\TenEight) to move over.
    pub fn old(&self) -> Option<PathBuf> {
        let old = self.mods.join("TenEight");
        old.join("TenEight.exe").is_file().then_some(old)
    }

    pub fn steps(&self) -> Vec<Step> {
        let mut s = Vec::new();
        if !self.mods.is_dir() {
            s.push(Step::Mods);
        }
        if self.old().is_some() || self.mods.join("Badge305").join("Badge305.exe").is_file() {
            s.push(Step::Old);
        }
        s.push(Step::Files);
        s.push(Step::Uninstaller);
        if self.desktop || self.start_menu {
            s.push(Step::Shortcuts);
        }
        if self.link_cad.is_some() {
            s.push(Step::Cad);
        }
        if self.textures.is_some() {
            s.push(Step::Cards);
        }
        s
    }

    /// Does one step; says briefly how it went.
    pub fn run(&self, step: Step) -> Result<String, String> {
        let dest = self.dest();
        match step {
            Step::Mods => {
                std::fs::create_dir_all(&self.mods).map_err(|e| why(&e, &self.mods))?;
                Ok("done".into())
            }
            Step::Old => {
                let mut moved = 0;
                if let Some(old) = self.old() {
                    moved = move_over(&old, &dest)?;
                }
                // Up to v0.0.3 it was called Badge305.
                let b = self.mods.join("Badge305");
                if b.join("Badge305.exe").is_file() {
                    std::fs::remove_dir_all(&b).map_err(|e| why(&e, &b))?;
                }
                Ok(if moved == 1 { "1 file kept".into() } else { format!("{moved} files kept") })
            }
            Step::Files => {
                let (mut copied, mut kept) = (0, 0);
                for (rel, data) in FILES {
                    let to = dest.join(rel);
                    // Your settings stay as you left them, in the new version's file (new
                    // settings and comments, old defaults that changed brought up to date).
                    if rel.ends_with(".toml") && to.exists() {
                        let name = Path::new(rel).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if let (Ok(old), Ok(new)) = (std::fs::read_to_string(&to), std::str::from_utf8(data)) {
                            let merged = crate::merge::merge(&name, new, &old);
                            if merged != old {
                                std::fs::write(&to, merged).map_err(|e| why(&e, &to))?;
                            }
                        }
                        kept += 1;
                        continue;
                    }
                    if let Some(dir) = to.parent() {
                        std::fs::create_dir_all(dir).map_err(|e| why(&e, dir))?;
                    }
                    std::fs::write(&to, data).map_err(|e| why(&e, &to))?;
                    copied += 1;
                }
                if copied == 0 {
                    return Err("This setup has no files in it (it was built without them).".into());
                }
                Ok(if kept > 0 { format!("{copied} files, your settings kept") } else { format!("{copied} files") })
            }
            Step::Uninstaller => {
                let me = std::env::current_exe().map_err(|e| e.to_string())?;
                let copy = dest.join(SETUP_NAME);
                if !same_file(&me, &copy) {
                    std::fs::copy(&me, &copy).map_err(|e| why(&e, &copy))?;
                }
                register(&dest);
                Ok("done".into())
            }
            Step::Shortcuts => {
                let mut links = Vec::new();
                if self.desktop {
                    links.extend(known_folder(&FOLDERID_Desktop));
                }
                if self.start_menu {
                    links.extend(known_folder(&FOLDERID_Programs));
                }
                let exe = dest.join("TenEight.exe");
                let q = |p: &Path| p.display().to_string().replace('\'', "''");
                let mut script = String::from("$w = New-Object -ComObject WScript.Shell; ");
                for dir in &links {
                    script.push_str(&format!(
                        "$s = $w.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.WorkingDirectory = '{}'; \
                         $s.IconLocation = '{},0'; $s.Description = 'TenEight: go on duty'; $s.Save(); ",
                        q(&dir.join("TenEight.lnk")),
                        q(&exe),
                        q(&dest),
                        q(&exe)
                    ));
                }
                let out = powershell(&["-Command", &script])?;
                if !out.0 {
                    return Err(format!("Couldn't make the shortcuts: {}", out.1));
                }
                Ok("done".into())
            }
            Step::Cards => {
                let tex = self.textures.as_ref().ok_or("no folder")?;
                let script = dest.join("ids").join("Make-IdCard.ps1");
                let ids = dest.join("ids");
                let (ok, last) = powershell(&[
                    "-File",
                    &script.display().to_string(),
                    "-From",
                    &tex.display().to_string(),
                    "-Out",
                    &ids.display().to_string(),
                ])?;
                if !ok {
                    return Err(format!("Couldn't make the cards: {last}"));
                }
                // "Wrote 3 card(s), ..."
                let n = last.strip_prefix("Wrote ").and_then(|r| r.split(' ').next()).unwrap_or("the");
                Ok(format!("{n} made"))
            }
            Step::Cad => {
                let cad = self.link_cad.as_ref().ok_or("no Spillman CAD")?;
                let script = dest.join("cad").join("Link-SpillmanCAD.ps1");
                let (ok, last) = powershell(&["-File", &script.display().to_string(), "-Cad", &cad.display().to_string()])?;
                if !ok {
                    return Err(format!("Couldn't link Spillman CAD: {last}"));
                }
                Ok("linked".into())
            }
        }
    }
}

/// Spillman CAD, if it's installed (in the user's Programs folder).
pub fn spillman_cad() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs");
    let mut found: Vec<PathBuf> = std::fs::read_dir(&root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Spillman CAD")) && p.join("SpillmanCAD.exe").is_file())
        .collect();
    found.sort();
    found.pop()
}

/// Brings your files from an older install (settings, signature, store, ID cards and textures)
/// into the new folder, then removes the old one. Returns how many came along.
fn move_over(old: &Path, dest: &Path) -> Result<usize, String> {
    let mut moved = 0;
    for file in files_in(old) {
        let rel = file.strip_prefix(old).unwrap_or(&file);
        let name = rel.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
        let top = rel.components().count() == 1;
        let in_ids = rel.components().next().is_some_and(|c| c.as_os_str().eq_ignore_ascii_case("ids"));
        let yours = if top {
            name.ends_with(".toml") || name == "signature.txt" || name == "store.txt"
        } else {
            in_ids && name != "make-idcard.ps1"
        };
        let to = dest.join(rel);
        if !yours || to.exists() {
            continue;
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| why(&e, dir))?;
        }
        std::fs::copy(&file, &to).map_err(|e| why(&e, &to))?;
        moved += 1;
    }
    std::fs::remove_dir_all(old).map_err(|e| why(&e, old))?;
    Ok(moved)
}

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.push(p);
            }
        }
    }
    out
}

/// An error worth showing, in words.
fn why(e: &io::Error, path: &Path) -> String {
    let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
    match e.raw_os_error() {
        Some(32) | Some(33) => format!("{name} is open in another program (TenEight.exe?). Close it and try again."),
        Some(5) => format!(
            "Windows won't let setup change {}. Close setup, right-click it and choose Run as administrator.",
            path.display()
        ),
        _ => format!("{}: {e}", path.display()),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

/// Runs PowerShell (hidden) with `args`; whether it worked, and its last line of output.
fn powershell(args: &[&str]) -> Result<(bool, String), String> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Couldn't start PowerShell: {e}"))?;
    let (stdout, stderr) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let last = |s: &str| s.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("").to_string();
    if out.status.success() {
        return Ok((true, last(&stdout)));
    }
    // PowerShell's first error line says what went wrong.
    let error = stderr.lines().map(str::trim).find(|l| !l.is_empty()).map(String::from);
    Ok((false, error.unwrap_or_else(|| last(&stdout))))
}

/// A folder of the user's (desktop, Start menu programs).
fn known_folder(id: &windows_sys::core::GUID) -> Option<PathBuf> {
    unsafe {
        let mut p: *mut u16 = std::ptr::null_mut();
        if SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let len = (0..).take_while(|&i| *p.add(i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, len));
        CoTaskMemFree(p as *const c_void);
        Some(PathBuf::from(s))
    }
}

/// Puts TenEight in Settings > Apps > Installed apps, so it can be removed from there.
fn register(dest: &Path) {
    let size_kb: u32 = (FILES.iter().map(|(_, d)| d.len()).sum::<usize>() / 1024) as u32;
    let uninstall = format!("\"{}\" --uninstall", dest.join(SETUP_NAME).display());
    let strings = [
        ("DisplayName", "TenEight".to_string()),
        ("DisplayVersion", format!("v{VERSION}")),
        ("Publisher", "TenEight".to_string()),
        ("InstallLocation", dest.display().to_string()),
        ("DisplayIcon", dest.join("TenEight.exe").display().to_string()),
        ("UninstallString", uninstall),
        ("URLInfoAbout", "https://github.com/uknowgreyson23/teneight".to_string()),
    ];
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        let path = wide(UNINSTALL_KEY);
        let made = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut key,
            std::ptr::null_mut(),
        );
        if made != 0 {
            return;
        }
        for (name, value) in strings {
            let v = wide(&value);
            RegSetValueExW(key, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr() as *const u8, (v.len() * 2) as u32);
        }
        for (name, value) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size_kb)] {
            RegSetValueExW(key, wide(name).as_ptr(), 0, REG_DWORD, &value as *const u32 as *const u8, 4);
        }
        RegCloseKey(key);
    }
}

/// Where TenEight was installed last, if setup put it somewhere.
pub fn installed() -> Option<PathBuf> {
    unsafe {
        let mut buf = [0u16; 1024];
        let mut size = (buf.len() * 2) as u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            wide(UNINSTALL_KEY).as_ptr(),
            wide("InstallLocation").as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr() as *mut c_void,
            &mut size,
        );
        if r != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        let p = PathBuf::from(String::from_utf16_lossy(&buf[..len]));
        p.join("TenEight.exe").is_file().then_some(p)
    }
}

pub fn is_game(dir: &Path) -> bool {
    dir.join(GAME_EXE).is_file()
}

/// The game folder, if it can be found: where TenEight went last time, a folder setup is in, or
/// one of the usual places.
pub fn guess_game() -> Option<PathBuf> {
    if let Some(g) = installed().and_then(|p| p.parent()?.parent().map(Path::to_path_buf)) {
        if is_game(&g) {
            return Some(g);
        }
    }
    if let Ok(me) = std::env::current_exe() {
        if let Some(g) = me.ancestors().find(|a| is_game(a)) {
            return Some(g.to_path_buf());
        }
    }
    let places = [
        r"Games\GTA6\Grand Theft Auto VI",
        r"XboxGames\Grand Theft Auto VI\Content",
        r"XboxGames\Grand Theft Auto VI",
        r"Games\Grand Theft Auto VI",
        r"Grand Theft Auto VI",
        r"GTA6",
        r"GTA VI",
    ];
    for drive in b'C'..=b'H' {
        for p in places {
            let dir = PathBuf::from(format!("{}:\\{p}", drive as char));
            if is_game(&dir) {
                return Some(dir);
            }
        }
    }
    None
}

/// The card textures Make-IdCard.ps1 looks for, and which of them are in `dir`.
pub fn textures_in(dir: &Path) -> Vec<&'static str> {
    [
        ("leonida_drivers_license_generic.png", "Leonida"),
        ("liberty_state_drivers_license_lucia.png", "Liberty State"),
        ("vice_city_police_id.png", "VCPD"),
    ]
    .into_iter()
    .filter(|(f, _)| dir.join(f).is_file())
    .map(|(_, name)| name)
    .collect()
}

/// Takes TenEight out of `dir`. With `keep`, your settings, signature and ID cards stay.
pub fn uninstall(dir: &Path, keep: bool) -> Result<(), String> {
    if !dir.join("TenEight.exe").is_file() && !dir.join(SETUP_NAME).is_file() {
        return Err(format!("There's no TenEight in {}.", dir.display()));
    }
    for folder in [known_folder(&FOLDERID_Desktop), known_folder(&FOLDERID_Programs)].into_iter().flatten() {
        let _ = std::fs::remove_file(folder.join("TenEight.lnk"));
    }
    unsafe {
        RegDeleteTreeW(HKEY_CURRENT_USER, wide(UNINSTALL_KEY).as_ptr());
    }
    let me = std::env::current_exe().ok();
    let is_me = |p: &Path| me.as_deref().is_some_and(|m| same_file(m, p));
    if keep {
        for (rel, _) in FILES.iter().filter(|(rel, _)| !rel.ends_with(".toml")) {
            let p = dir.join(rel);
            if !is_me(&p) {
                let _ = std::fs::remove_file(&p);
            }
        }
    } else {
        for p in files_in(dir) {
            if !is_me(&p) {
                std::fs::remove_file(&p).map_err(|e| why(&e, &p))?;
            }
        }
        // The other parts keep their own small stores next to it (mods\teneight-uniform, ...).
        if let Some(mods) = dir.parent() {
            for e in std::fs::read_dir(mods).into_iter().flatten().flatten() {
                if e.file_name().to_string_lossy().to_lowercase().starts_with("teneight-") && e.path().is_dir() {
                    let _ = std::fs::remove_dir_all(e.path());
                }
            }
        }
    }
    let setup = dir.join(SETUP_NAME);
    if is_me(&setup) {
        // A program can't delete itself: have cmd do it once this one has closed.
        let rd = if keep { format!("rmdir \"{}\"", dir.display()) } else { format!("rmdir /s /q \"{}\"", dir.display()) };
        let cmd = format!("ping 127.0.0.1 -n 3 > nul & del /f /q \"{}\" & {rd}", setup.display());
        let _ = Command::new("cmd.exe").args(["/c", &cmd]).creation_flags(CREATE_NO_WINDOW).spawn();
    } else {
        let _ = std::fs::remove_file(&setup);
        if keep {
            let _ = std::fs::remove_dir(dir);
        } else {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
    Ok(())
}
