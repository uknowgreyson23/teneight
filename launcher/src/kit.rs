//! Which DLLs go into the game, and with what settings.
//!
//! Layout next to the game:
//!
//! ```text
//! <game folder>\
//!   game_scarlett_master.exe
//!   mods\
//!     some_other_mod.dll        linked too, so it keeps running
//!     ten_eight\                where TenEight Setup puts it
//!       TenEight.exe
//!       TenEight.Duty.asi
//!       TenEight.Loadout.asi
//!       TenEight.Loadout.toml   settings for that .asi (optional)
//! ```
//!
//! An `.asi` here is a Z-ROX mod DLL with a different extension, so other loaders leave it alone.

use std::path::{Path, PathBuf};

use zrox_patch::mods::ModFile;
use zrox_rt::config::Config;

/// Our folder: the one TenEight.exe sits in.
pub fn home() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

/// The game folder, if we're in a folder of the game's mods folder (`<game>\mods\ten_eight`).
pub fn game_dir() -> Option<PathBuf> {
    let home = home();
    let mods = home.parent()?;
    let game = mods.parent()?;
    game.join("game_scarlett_master.exe").is_file().then(|| game.to_path_buf())
}

/// Our own mods, in name order.
pub fn ours() -> Result<Vec<ModFile>, String> {
    let dir = home();
    let mut found: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("can't list {}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("asi")))
        .collect();
    found.sort_by_key(|p| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase());
    if found.is_empty() {
        return Err(format!("no .asi files next to TenEight.exe ({})", dir.display()));
    }
    found.iter().map(|p| load(p)).collect()
}

/// Everything to link: other mods in the game's mods folder first, then ours.
pub fn everything() -> Result<Vec<ModFile>, String> {
    let mut all = match game_dir() {
        Some(g) => zrox_patch::mods::scan(&g)?,
        None => Vec::new(),
    };
    all.extend(ours()?);
    Ok(all)
}

fn load(path: &Path) -> Result<ModFile, String> {
    let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let dll = std::fs::read(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    let mut cfg = Config::default();
    let side = path.with_extension("toml");
    if let Ok(text) = std::fs::read_to_string(&side) {
        zrox_patch::easy::merge_config(&mut cfg, &text, &side.display().to_string())?;
    }
    let config = zrox_patch::config_text(&cfg).map_err(|e| format!("{}: {}", side.display(), e.0))?;
    Ok(ModFile { path: path.to_path_buf(), name, dll, config })
}
