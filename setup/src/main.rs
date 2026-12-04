// TenEight Setup.
//
// A setup wizard with all of TenEight packed inside: pick the game folder, the mods folder (or
// let it make one), and a few extras, and it puts TenEight in <mods>\ten_eight, moves an older
// install over, makes the shortcuts and the ID cards, and adds itself to Installed apps so it can
// take TenEight out again.
//
//   TenEight-Setup.exe                      the wizard
//   TenEight-Setup.exe --uninstall          take it out again (what Installed apps runs)
//   TenEight-Setup.exe --quiet --game <dir> install into <dir>\mods\ten_eight with no window
//                                           (build.ps1 -Install uses this); exit code 1 if it
//                                           failed, and %TEMP%\TenEight-setup.log says why

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod install;
#[allow(dead_code)]
mod merge;
#[cfg(windows)]
#[path = "../../launcher/src/sheet.rs"]
mod sheet;
#[cfg(windows)]
mod wizard;

mod payload {
    include!(concat!(env!("OUT_DIR"), "/payload.rs"));
}

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--quiet") {
        std::process::exit(quiet(&args));
    }
    wizard::run(args.iter().any(|a| a == "--uninstall"));
}

/// The install with no window: everything but the shortcuts and the cards.
#[cfg(windows)]
fn quiet(args: &[String]) -> i32 {
    use std::io::Write;
    let log_path = std::env::temp_dir().join("TenEight-setup.log");
    let mut log = std::fs::File::create(&log_path).ok();
    let mut say = |s: &str| {
        if let Some(f) = log.as_mut() {
            let _ = writeln!(f, "{s}");
        }
    };
    let Some(game) = args.iter().position(|a| a == "--game").and_then(|i| args.get(i + 1)) else {
        say("--quiet needs --game <game folder>");
        return 1;
    };
    let game = std::path::PathBuf::from(game);
    if !install::is_game(&game) {
        say(&format!("no game_scarlett_master.exe in {}", game.display()));
        return 1;
    }
    let plan = install::Plan { mods: game.join("mods"), desktop: false, start_menu: false, textures: None, link_cad: None };
    for step in plan.steps() {
        match plan.run(step) {
            Ok(note) => say(&format!("{}: {note}", step.label())),
            Err(e) => {
                say(&format!("{}: FAILED: {e}", step.label()));
                return 1;
            }
        }
    }
    say(&format!("installed in {}", plan.dest().display()));
    0
}

#[cfg(not(windows))]
fn main() {
    eprintln!("TenEight Setup only runs on Windows.");
}
