//! Who you're aiming at, and the DETAIN prompt that shows while you aim at a person.
//!
//! The game's own prompts (JACK, LOCAL ...) sit at the bottom right; the DETAIN one goes just
//! above them, drawn the same way: the word in white capitals and the key in a ring.

use alloc::format;

use zrox::textures::{hash, ImageRect, RuntimeTexture};
use zrox::commands::Args;
use zrox::{Game, Ped, Result, ScriptHandle, Vec3};

use crate::card::{self, Image, Slot, Style};
use crate::game_commands;

pub const PROMPT_ID: u32 = 0xD7_A140;
/// How far away you can aim at someone and stop them.
pub const AIM_REACH: f32 = 30.0;
/// How far off the middle of the screen (degrees) someone can be and still count as aimed at,
/// when the game's own answer isn't there.
const AIM_CONE_DEG: f32 = 5.0;

const W: u32 = 300;
const H: u32 = 56;

/// `GET_ENTITY_PLAYER_IS_FREE_AIMING_AT(int player, Entity* entity)`.
const GET_ENTITY_PLAYER_IS_FREE_AIMING_AT: u64 = 0xF47C_F152_597E_83EE;
/// `GET_PLAYER_INDEX()`.
const GET_PLAYER_INDEX: u64 = 0x26A8_372B_B81C_7A4F;

/// The person you're aiming a gun at, if any (within [`AIM_REACH`], on foot, alive, human).
pub fn target<'g>(g: &'g Game<'_>) -> Option<Ped<'g>> {
    if !g.is_aiming() {
        return None;
    }
    let me = g.player().ok()?;
    if me.vehicle().ok().flatten().is_some() {
        return None;
    }
    let here = me.position().ok()?;
    let ok = |p: &Ped<'_>| {
        p.is_alive()
            && p.vehicle().ok().flatten().is_none()
            && p.position().map_or(false, |at| at.distance(here) <= AIM_REACH)
            && game_commands::is_human(g, p)
    };

    // The game's answer first.
    if let Some(p) = game_target(g).and_then(|h| g.ped_from_handle(h)) {
        if p.handle().ok() != me.handle().ok() && ok(&p) {
            return Some(p);
        }
    }

    // Otherwise: whoever is closest to the middle of the screen.
    let cam = g.gameplay_camera();
    let dir = zrox::look_direction(cam.rotation);
    let cos_cone = crate::math::cos(AIM_CONE_DEG * crate::math::PI / 180.0);
    let mut best: Option<(f32, Ped<'g>)> = None;
    for p in g.peds_near(here, AIM_REACH) {
        if !ok(&p) {
            continue;
        }
        let Ok(at) = p.position() else { continue };
        let to = at + Vec3::new(0.0, 0.0, 0.4) - cam.position;
        let len = to.length();
        if len < 0.5 {
            continue;
        }
        let c = (to.x * dir.x + to.y * dir.y + to.z * dir.z) / len;
        if c >= cos_cone && best.as_ref().map_or(true, |(b, _)| c > *b) {
            best = Some((c, p));
        }
    }
    best.map(|(_, p)| p)
}

/// The entity the game says the player is aiming at.
fn game_target(g: &Game<'_>) -> Option<ScriptHandle> {
    // SAFETY: GET_PLAYER_INDEX takes nothing and gives an int.
    let player = unsafe { g.call_by_hash(GET_PLAYER_INDEX, &Args::new(), 1) }?.i32();
    // Room for a handle (two slots) and then some, in case the game writes more.
    let mut out = [0u64; 4];
    let mut a = Args::new();
    a.i32(player).ptr(out.as_mut_ptr());
    // SAFETY: (int player, Entity* out): `out` outlives the call and is bigger than a handle.
    let r = unsafe { g.call_by_hash(GET_ENTITY_PLAYER_IS_FREE_AIMING_AT, &a, 1) }?;
    if !r.bool() || (out[0] == 0 && out[1] == 0) {
        return None;
    }
    Some(ScriptHandle([out[0], out[1]]))
}

/// The DETAIN prompt: made once, shown while `show`.
#[derive(Default)]
pub struct Prompt {
    tex: Option<(RuntimeTexture, u32)>,
    shown: bool,
    key: &'static str,
}

impl Prompt {
    pub fn new(key: &'static str) -> Self {
        Self { tex: None, shown: false, key }
    }

    pub fn update(&mut self, g: &Game<'_>, show: bool) -> Result<()> {
        if self.tex.is_none() {
            if !show {
                return Ok(());
            }
            let img = draw(self.key);
            let name = format!("teneight_detain_prompt_{}", self.key.len());
            let tex = g.create_texture(&name, img.width, img.height, &img.rgba)?;
            self.tex = Some((tex, hash(&name)));
        }
        let Some((tex, h)) = self.tex else { return Ok(()) };
        if show && !self.shown {
            if !tex.is_ready(g) {
                return Ok(());
            }
            if let Some(d) = tex.dict(g) {
                g.show_image(PROMPT_ID, d, h, rect())?;
                self.shown = true;
            }
        } else if !show && self.shown {
            g.hide_image(PROMPT_ID);
            self.shown = false;
        }
        Ok(())
    }

    pub fn release(&mut self, g: &Game<'_>) {
        g.hide_image(PROMPT_ID);
        if let Some((t, _)) = self.tex.take() {
            t.release(g);
        }
        self.shown = false;
    }
}

/// Bottom right, just above the game's own prompts (in 1920 x 1080 UI units).
fn rect() -> ImageRect {
    ImageRect { x: 1884.0 - W as f32, y: 856.0, width: W as f32, height: H as f32 }
}

/// "DETAIN" right-aligned in white with a soft shadow, then the key in a white ring.
fn draw(key: &str) -> Image {
    let mut img = Image::new(W, H);
    let ring_r = 20.0f32;
    let (cx, cy) = (W as f32 - ring_r - 4.0, H as f32 * 0.5);

    // The word, a shadow first.
    let word = |img: &mut Image, dx: f32, dy: f32, rgb: [u8; 3]| {
        let mut s = Slot::text(cx - ring_r - 14.0 + dx, cy - 12.0 + dy, 24.0, Style::Bold);
        s.right = true;
        s.spacing = 0.06;
        card::print(img, &s, "DETAIN", rgb);
    };
    word(&mut img, 1.5, 1.5, [0, 0, 0]);
    soften(&mut img, 0.45);
    word(&mut img, 0.0, 0.0, [255, 255, 255]);

    // The ring: dark inside, white edge.
    for y in 0..H {
        for x in 0..W {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = crate::math::sqrt(dx * dx + dy * dy);
            let edge = (ring_r + 0.5 - d).clamp(0.0, 1.0);
            if edge <= 0.0 {
                continue;
            }
            let inner = (ring_r - 2.5 + 0.5 - d).clamp(0.0, 1.0);
            let o = ((y * W + x) * 4) as usize;
            let (rgb, a) = if inner > 0.0 { ([20u8, 20, 20], 0.55 * inner + (1.0 - inner)) } else { ([255u8, 255, 255], 1.0) };
            let rgb = if inner > 0.0 && inner < 1.0 { [255u8, 255, 255] } else { rgb };
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = (a * edge * 255.0) as u8;
        }
    }
    let mut k = Slot::text(cx, cy - 10.0, 20.0, Style::Bold);
    k.center = true;
    k.w = ring_r * 2.0;
    card::print(&mut img, &k, key, [255, 255, 255]);
    img
}

/// Scales the alpha of everything drawn so far (for the shadow).
fn soften(img: &mut Image, by: f32) {
    for px in img.rgba.chunks_exact_mut(4) {
        px[3] = (px[3] as f32 * by) as u8;
    }
}
