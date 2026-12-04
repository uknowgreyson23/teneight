//! Who you're aiming at, and the DETAIN prompt that shows while you aim at a person.
//!
//! The game's own prompts (JACK, LOCAL ...) sit at the bottom right; the DETAIN one goes just
//! above them, drawn the same way: the word in white capitals, the controller button on a white
//! disc, a thin line under the row. The button is a real one: the game control action set in
//! `aim_button` (D-pad right by default), read from the controller.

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

const W: u32 = 320;
const H: u32 = 60;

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

/// The button the prompt shows, as the game draws its own: a white disc with the button on it.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Glyph {
    /// D-pad right (the default: `INPUT_CONTEXT`).
    #[default]
    DpadRight,
    /// A face button or shoulder button, by its letters (A, B, X, Y, RB, LB ...).
    Letters(&'static str),
}

impl Glyph {
    pub fn named(s: &str) -> Glyph {
        match s.trim().to_ascii_uppercase().as_str() {
            "A" => Glyph::Letters("A"),
            "B" => Glyph::Letters("B"),
            "X" => Glyph::Letters("X"),
            "Y" => Glyph::Letters("Y"),
            "RB" => Glyph::Letters("RB"),
            "LB" => Glyph::Letters("LB"),
            "RT" => Glyph::Letters("RT"),
            "LT" => Glyph::Letters("LT"),
            "RS" | "R3" => Glyph::Letters("RS"),
            "LS" | "L3" => Glyph::Letters("LS"),
            _ => Glyph::DpadRight,
        }
    }
    fn tag(self) -> &'static str {
        match self {
            Glyph::DpadRight => "dr",
            Glyph::Letters(l) => l,
        }
    }
}

/// The DETAIN prompt: made once, shown while `show`.
#[derive(Default)]
pub struct Prompt {
    tex: Option<(RuntimeTexture, u32)>,
    shown: bool,
    glyph: Glyph,
}

impl Prompt {
    pub fn new(glyph: Glyph) -> Self {
        Self { tex: None, shown: false, glyph }
    }

    pub fn update(&mut self, g: &Game<'_>, show: bool) -> Result<()> {
        if self.tex.is_none() {
            if !show {
                return Ok(());
            }
            let img = draw(self.glyph);
            // The game time in the name: a texture made by an earlier load of the mods in this game
            // keeps its name, and a second one of that name is refused.
            let name = format!("teneight_detain_prompt_{}_{:x}", self.glyph.tag(), g.now_ms());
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

/// Bottom right, in the game's own prompt column, one row above its prompts (JACK, LOCAL ...),
/// in 1920 x 1080 UI units. The game's rows are about 69 apart, their button discs centred
/// about 52 in from the right edge.
fn rect() -> ImageRect {
    ImageRect { x: 1920.0 - 34.0 - W as f32, y: 851.0, width: W as f32, height: H as f32 }
}

/// Like the game's own: "DETAIN" right-aligned in white capitals with a faint shadow, the button
/// as a white disc with the button drawn dark on it, and the thin line under the row that fades
/// out to the left.
fn draw(glyph: Glyph) -> Image {
    let mut img = Image::new(W, H);
    let r = 17.0f32;
    let (cx, cy) = (W as f32 - r - 2.0, H as f32 * 0.5 - 2.0);

    // The word, a shadow first.
    let word = |img: &mut Image, dx: f32, dy: f32, rgb: [u8; 3]| {
        let mut s = Slot::text(cx - r - 14.0 + dx, cy - 10.0 + dy, 21.0, Style::Bold);
        s.right = true;
        s.spacing = 0.05;
        card::print(img, &s, "DETAIN", rgb);
    };
    word(&mut img, 1.0, 1.0, [0, 0, 0]);
    soften(&mut img, 0.35);
    word(&mut img, 0.0, 0.0, [255, 255, 255]);

    // The divider under the row: white, fading out to the left.
    let ly = H - 2;
    let span = 150.0f32;
    for x in 0..W {
        let t = ((x as f32 - (W as f32 - span)) / span).clamp(0.0, 1.0);
        if t <= 0.0 {
            continue;
        }
        let o = ((ly * W + x) * 4) as usize;
        img.rgba[o..o + 3].copy_from_slice(&[255, 255, 255]);
        img.rgba[o + 3] = (t * 0.55 * 255.0) as u8;
    }

    // The disc.
    let dark = [24u8, 24, 24];
    disc(&mut img, cx, cy, r, [255, 255, 255], 1.0);
    match glyph {
        Glyph::Letters(l) => {
            let size = if l.len() > 1 { 13.0 } else { 19.0 };
            let mut k = Slot::text(cx - r, cy - size * 0.5, size, Style::Bold);
            k.center = true;
            k.w = r * 2.0;
            card::print(&mut img, &k, l, dark);
        }
        Glyph::DpadRight => {
            // A plus, the right arm dark and the others grey.
            let (arm, thick) = (r * 0.62, r * 0.36);
            let grey = [150u8, 150, 150];
            rect_fill(&mut img, cx - arm, cy - thick * 0.5, arm * 2.0, thick, grey);
            rect_fill(&mut img, cx - thick * 0.5, cy - arm, thick, arm * 2.0, grey);
            rect_fill(&mut img, cx + thick * 0.5, cy - thick * 0.5, arm - thick * 0.5, thick, dark);
        }
    }
    img
}

fn disc(img: &mut Image, cx: f32, cy: f32, r: f32, rgb: [u8; 3], alpha: f32) {
    for y in 0..H {
        for x in 0..W {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let d = crate::math::sqrt(dx * dx + dy * dy);
            let edge = (r + 0.5 - d).clamp(0.0, 1.0);
            if edge <= 0.0 {
                continue;
            }
            let o = ((y * W + x) * 4) as usize;
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = (alpha * edge * 255.0) as u8;
        }
    }
}

fn rect_fill(img: &mut Image, x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3]) {
    let (x0, y0) = (x.max(0.0) as u32, y.max(0.0) as u32);
    let (x1, y1) = (((x + w) as u32).min(W), ((y + h) as u32).min(H));
    for yy in y0..y1 {
        for xx in x0..x1 {
            let o = ((yy * W + xx) * 4) as usize;
            img.rgba[o..o + 3].copy_from_slice(&rgb);
            img.rgba[o + 3] = 255;
        }
    }
}

/// Scales the alpha of everything drawn so far (for the shadow).
fn soften(img: &mut Image, by: f32) {
    for px in img.rgba.chunks_exact_mut(4) {
        px[3] = (px[3] as f32 * by) as u8;
    }
}
