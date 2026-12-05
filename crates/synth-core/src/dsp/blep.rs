//! PolyBLEP and polyBLAMP: two-sample polynomial corrections that remove most of the
//! aliasing from naive saw, pulse and triangle waves. `t` is the phase in cycles
//! (0..1) and `dt` the phase step per sample.

/// The step residual, for a jump of +2 at phase 0 (as in a saw).
#[inline]
pub fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// The ramp residual, for a change of slope at phase 0, scaled for a slope change
/// of 1 per sample.
#[inline]
pub fn blamp(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt - 1.0;
        -x * x * x / 3.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt + 1.0;
        x * x * x / 3.0
    } else {
        0.0
    }
}

/// A rising saw, -1..1.
#[inline]
pub fn saw(t: f32, dt: f32) -> f32 {
    2.0 * t - 1.0 - blep(t, dt)
}

/// A pulse, high for `pw` of the cycle, with its DC removed.
#[inline]
pub fn pulse(t: f32, dt: f32, pw: f32) -> f32 {
    let naive = if t < pw { 1.0 } else { -1.0 };
    let mut t2 = t - pw;
    t2 -= t2.floor();
    naive + blep(t, dt) - blep(t2, dt) - (2.0 * pw - 1.0)
}

/// A triangle, -1 at phase 0, 1 at phase 0.5.
#[inline]
pub fn triangle(t: f32, dt: f32) -> f32 {
    let naive = 1.0 - 4.0 * (t - 0.5).abs();
    // the slope jumps by +8 per cycle at 0 and by -8 at 0.5: 8 * dt per sample
    let mut t2 = t + 0.5;
    t2 -= t2.floor();
    naive + 8.0 * dt * (blamp(t, dt) - blamp(t2, dt))
}

