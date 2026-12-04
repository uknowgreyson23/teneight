//! The siren and the horn: tones made here, sample by sample, and played through Windows' own
//! sound player (winmm's PlaySound) inside the game process, looping until told to stop.
//!
//! An electronic siren is an oscillator sweeping between two pitches into a horn speaker, which
//! makes it buzzy: a strong fundamental with odd harmonics, clipped a little. The tones are the
//! four every American controller has:
//!
//! - **Wail**: a slow rise and fall, about four and a half seconds round.
//! - **Yelp**: the same sweep, fast: about three a second.
//! - **Phaser** (priority): faster still, a warble.
//! - **Hi-lo**: two pitches, back and forth.
//!
//! And the air horn: a low two-note blast for as long as you hold it.

use alloc::vec::Vec;
use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::math::{cos, floor, sin, PI};

const RATE: u32 = 22_050;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tone {
    Wail,
    Yelp,
    Phaser,
    HiLo,
    Horn,
}

impl Tone {
    pub const SIRENS: [Tone; 4] = [Tone::Wail, Tone::Yelp, Tone::Phaser, Tone::HiLo];

    pub fn name(self) -> &'static str {
        match self {
            Tone::Wail => "WAIL",
            Tone::Yelp => "YELP",
            Tone::Phaser => "PHASER",
            Tone::HiLo => "HI-LO",
            Tone::Horn => "HORN",
        }
    }

    /// How long one loop of it is (seconds), and its pitch (Hz) `t` seconds in.
    fn shape(self) -> (f32, fn(f32) -> f32) {
        match self {
            Tone::Wail => (4.6, |t| 620.0 + 880.0 * (0.5 - 0.5 * cos(2.0 * PI * t / 4.6))),
            Tone::Yelp => (3.6, |t| 640.0 + 860.0 * (0.5 - 0.5 * cos(2.0 * PI * t / 0.36))),
            Tone::Phaser => (2.7, |t| 700.0 + 780.0 * (0.5 - 0.5 * cos(2.0 * PI * t / 0.09))),
            Tone::HiLo => (2.2, |t| if floor(t / 0.55) as i32 % 2 == 0 { 960.0 } else { 770.0 }),
            Tone::Horn => (1.0, |t| 330.0 * (1.0 + 0.004 * sin(2.0 * PI * 7.0 * t))),
        }
    }
}

/// One loop of `tone` as a WAV file (16-bit mono), at `volume` (0 to 1).
pub fn make(tone: Tone, volume: f32) -> Vec<u8> {
    let (secs, pitch) = tone.shape();
    let n = (secs * RATE as f32) as usize;
    // Stretch the pitch a hair so the loop ends on a whole cycle: no click where it starts over.
    let mut cycles = 0.0f32;
    for i in 0..n {
        cycles += pitch(i as f32 / RATE as f32) / RATE as f32;
    }
    // (The horn's second note runs 5/4 as fast: a multiple of 4 cycles keeps it whole too.)
    let step = if tone == Tone::Horn { 4.0 } else { 1.0 };
    let stretch = (floor(cycles / step + 0.5) * step).max(step) / cycles;

    let amp = 30_000.0 * volume.clamp(0.0, 1.0);
    let mut samples: Vec<i16> = Vec::with_capacity(n);
    let mut phase = 0.0f32;
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        phase += pitch(t) * stretch / RATE as f32;
        phase -= floor(phase);
        let p = 2.0 * PI * phase;
        let v = if tone == Tone::Horn {
            // Two notes a major third apart, rich and rough like an air horn.
            let q = 2.0 * PI * (phase * 1.25 - floor(phase * 1.25));
            let buzz = |x: f32| sin(x) + 0.5 * sin(2.0 * x) + 0.33 * sin(3.0 * x) + 0.25 * sin(4.0 * x);
            0.55 * (buzz(p) + 0.8 * buzz(q))
        } else {
            // A horn speaker: odd harmonics, then a soft clip.
            let raw = sin(p) + 0.33 * sin(3.0 * p) + 0.2 * sin(5.0 * p) + 0.12 * sin(7.0 * p);
            soft(raw * 1.4)
        };
        samples.push((v.clamp(-1.0, 1.0) * amp) as i16);
    }
    wav(&samples)
}

fn soft(x: f32) -> f32 {
    // x / (1 + |x|), scaled so a full swing still reaches about 1.
    1.6 * x / (1.0 + x.abs())
}

fn wav(samples: &[i16]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    let mut put = |b: &[u8]| out.extend_from_slice(b);
    put(b"RIFF");
    put(&(36 + data).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    put(&1u16.to_le_bytes()); // PCM
    put(&1u16.to_le_bytes()); // mono
    put(&RATE.to_le_bytes());
    put(&(RATE * 2).to_le_bytes());
    put(&2u16.to_le_bytes());
    put(&16u16.to_le_bytes());
    put(b"data");
    put(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

// --- Playing ---------------------------------------------------------------------------------

type PlaySoundW = unsafe extern "system" fn(*const u16, *mut c_void, u32) -> i32;
type LoadLibraryW = unsafe extern "system" fn(*const u16) -> *mut c_void;

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;
const SND_LOOP: u32 = 0x0008;

/// PlaySoundW, once found (0: not looked for yet, 1: not there).
static PLAY: AtomicUsize = AtomicUsize::new(0);

fn player() -> Option<PlaySoundW> {
    let mut p = PLAY.load(Ordering::Relaxed);
    if p == 0 {
        p = find().map_or(1, |f| f as usize);
        PLAY.store(p, Ordering::Relaxed);
        zrox::log!("siren: {}", if p == 1 { "no sound player (winmm) in this game process" } else { "sound player found" });
    }
    // SAFETY: anything but 0 and 1 is the PlaySoundW address found above.
    (p > 1).then(|| unsafe { core::mem::transmute::<usize, PlaySoundW>(p) })
}

fn find() -> Option<PlaySoundW> {
    // SAFETY: the game runs as a Windows x64 process; these are the documented exports.
    unsafe {
        let p = zrox::host::resolve_proc("winmm.dll", "PlaySoundW").or_else(|| {
            let load = zrox::host::resolve_proc("kernel32.dll", "LoadLibraryW")?;
            let load: LoadLibraryW = core::mem::transmute(load);
            let name: Vec<u16> = "winmm.dll".encode_utf16().chain(Some(0)).collect();
            if load(name.as_ptr()).is_null() {
                return None;
            }
            zrox::host::resolve_proc("winmm.dll", "PlaySoundW")
        })?;
        Some(core::mem::transmute::<*const c_void, PlaySoundW>(p))
    }
}

/// Plays `wav` over and over until `stop` (or another `play`). `wav` must stay alive (and
/// unmoved) while it plays: keep it in the state.
pub fn play(wav: &[u8]) -> bool {
    let Some(f) = player() else { return false };
    // SAFETY: a complete WAV image in memory, kept alive by the caller.
    unsafe { f(wav.as_ptr() as *const u16, core::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_LOOP | SND_NODEFAULT) != 0 }
}

pub fn stop() {
    if let Some(f) = player() {
        // SAFETY: a null sound stops whatever is playing.
        unsafe {
            f(core::ptr::null(), core::ptr::null_mut(), 0);
        }
    }
}
