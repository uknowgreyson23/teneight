//! The bit of maths the cards need. There's no libm in the game, so these are done by hand; they
//! only have to be good enough for drawing.

pub const PI: f32 = core::f32::consts::PI;

pub fn floor(v: f32) -> f32 {
    let t = v as i32 as f32;
    if t > v { t - 1.0 } else { t }
}

pub fn ceil(v: f32) -> f32 {
    let t = v as i32 as f32;
    if t < v { t + 1.0 } else { t }
}

pub fn sqrt(v: f32) -> f32 {
    if v <= 0.0 {
        return 0.0;
    }
    // A first guess from the float's bits, then Newton.
    let mut x = f32::from_bits((v.to_bits() >> 1) + 0x1FBD_1DF5);
    for _ in 0..3 {
        x = 0.5 * (x + v / x);
    }
    x
}

pub fn sin(v: f32) -> f32 {
    // Into -pi..pi, then a Taylor series (to x^11: under 1e-5 off there).
    let t = v - floor(v / (2.0 * PI) + 0.5) * 2.0 * PI;
    let t2 = t * t;
    t * (1.0 - t2 / 6.0 * (1.0 - t2 / 20.0 * (1.0 - t2 / 42.0 * (1.0 - t2 / 72.0 * (1.0 - t2 / 110.0)))))
}

pub fn cos(v: f32) -> f32 {
    sin(v + PI / 2.0)
}

pub fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}
