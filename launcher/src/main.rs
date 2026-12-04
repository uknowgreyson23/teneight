// Badge305 launcher.
//
// A small window with one button. "Go On Duty" finds the running game, links the Badge305 mods
// (mods\Badge305\*.asi) plus any other mod DLLs in the game's mods folder into it, and hooks them
// in. The mods take it from there: the officer loads, then you're on duty with your kit.
//
// Nothing on disk is changed. The game has to be running already (any VIctory-based build).

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod gui;
#[cfg(windows)]
mod inject;
mod kit;

#[cfg(windows)]
fn main() {
    gui::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Badge305 only runs on Windows.");
}
