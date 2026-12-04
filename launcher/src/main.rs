// TenEight launcher.
//
// A patrol sign-in sheet. Fill in who you are (name, rank, badge number, and your signature,
// drawn with the mouse: it all goes on your VCPD ID card), and "Go on duty" finds the running
// game, links the TenEight mods (mods\ten_eight\*.asi) plus any other mod DLLs in the game's mods
// folder into it, and hooks them in. The mods take it from there: the officer loads, then you're
// on duty with your kit.
//
// Nothing of the game's is changed on disk. The game has to be running already (any
// VIctory-based runtime: VIctory, Darner, mandy).

#![cfg_attr(windows, windows_subsystem = "windows")]

extern crate alloc;

#[cfg(windows)]
mod gui;
#[cfg(windows)]
mod inject;
mod kit;
#[cfg(windows)]
mod link;
#[cfg(windows)]
mod picture;
mod profile;
#[cfg(windows)]
mod sheet;

// TenEight.IdCheck's card drawing, so the card in the window is the card in the game.
#[allow(dead_code)]
#[path = "../../mods/idcheck/src/card.rs"]
mod card;
#[allow(dead_code)]
#[path = "../../mods/idcheck/src/font.rs"]
mod font;
#[allow(dead_code)]
#[path = "../../mods/idcheck/src/math.rs"]
mod math;
#[allow(dead_code)]
#[path = "../../mods/idcheck/src/present.rs"]
mod present;
#[allow(dead_code)]
#[path = "../../mods/idcheck/src/sign.rs"]
mod sign;

#[cfg(windows)]
fn main() {
    gui::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!("TenEight only runs on Windows.");
}
