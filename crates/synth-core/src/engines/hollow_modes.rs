//! Hollow's mode tables: 24 modes for each of three materials, and the morph between
//! them. All three are computed from the physics (rounded):
//!
//! - **wood**, a free bar: `(β_k / β_1)²` with β = 4.730, 7.853, 10.996, 14.137, then
//!   `(2k + 1)π/2`, so 1, 2.757, 5.404, 8.933…;
//! - **glass**, a plate: a simply supported rectangle of aspect 1.47, `m² + (n/1.47)²`,
//!   the 24 lowest, over the lowest;
//! - **metal**, a gong: a free circular plate after Chladni's law, `(m + 2n)²` with
//!   m ≥ 2, the modes that would coincide split by 1.2 % a nodal circle, so they beat.
//!
//! Ring times and levels follow each mode's ratio: wood loses its high modes fast,
//! metal rings long and evenly.
// the tables are computed values; some round to the same digits as 1/π or 1/√2
#![allow(clippy::approx_constant)]

/// Modes per table.
pub const MODES: usize = 24;

/// Mode frequency ratios to the fundamental: wood, glass, metal.
pub const RATIOS: [[f32; MODES]; 3] = [
    // wood
    [1.0, 2.757, 5.404, 8.933, 13.34, 18.64, 24.81, 31.87, 39.81, 48.63, 58.34, 68.93, 80.4, 92.75, 106.0, 120.1, 135.1, 151.0, 167.7, 185.4, 203.9, 223.3, 243.6, 264.8],
    // glass
    [1.0, 1.949, 3.051, 3.531, 4.0, 5.582, 5.745, 6.469, 7.418, 7.796, 8.593, 9.0, 10.64, 11.21, 11.25, 12.07, 12.2, 13.79, 14.06, 14.12, 16.0, 16.19, 17.41, 17.54],
    // metal
    [1.0, 2.25, 4.0, 4.048, 6.25, 6.325, 9.0, 9.108, 9.216, 12.25, 12.4, 12.54, 16.0, 16.19, 16.38, 16.58, 20.25, 20.49, 20.74, 20.98, 25.0, 25.3, 25.6, 25.9],
];
/// Each mode's ring time against the fundamental's (ratio^-1.5, ^-0.6, ^-0.25).
pub const DECAYS: [[f32; MODES]; 3] = [
    // wood
    [1.0, 0.2185, 0.0796, 0.03745, 0.02051, 0.01243, 0.00809, 0.005558, 0.003981, 0.002948, 0.002244, 0.001747, 0.001387, 0.00112, 0.0009165, 0.0007598, 0.0006368, 0.0005391, 0.0004603, 0.0003962, 0.0003434, 0.0002996, 0.000263, 0.0002321],
    // glass
    [1.0, 0.67, 0.5121, 0.4691, 0.4353, 0.3564, 0.3503, 0.3262, 0.3005, 0.2917, 0.2751, 0.2676, 0.242, 0.2345, 0.234, 0.2243, 0.2229, 0.2072, 0.2047, 0.2042, 0.1895, 0.1882, 0.1801, 0.1793],
    // metal
    [1.0, 0.8165, 0.7071, 0.705, 0.6325, 0.6306, 0.5774, 0.5756, 0.5739, 0.5345, 0.5329, 0.5314, 0.5, 0.4985, 0.497, 0.4956, 0.4714, 0.47, 0.4686, 0.4673, 0.4472, 0.4459, 0.4446, 0.4433],
];
/// Each mode's level when struck at the edge (ratio^-0.7, ^-0.4, ^-0.25).
pub const LEVELS: [[f32; MODES]; 3] = [
    // wood
    [1.0, 0.4918, 0.307, 0.2159, 0.163, 0.129, 0.1056, 0.08864, 0.07586, 0.06594, 0.05805, 0.05166, 0.04638, 0.04196, 0.03822, 0.03502, 0.03225, 0.02984, 0.02772, 0.02584, 0.02418, 0.02269, 0.02135, 0.02014],
    // glass
    [1.0, 0.7657, 0.6401, 0.6037, 0.5743, 0.5027, 0.4969, 0.4739, 0.4486, 0.4398, 0.423, 0.4152, 0.3883, 0.3803, 0.3797, 0.3692, 0.3676, 0.3501, 0.3474, 0.3468, 0.3299, 0.3284, 0.3189, 0.318],
    // metal
    [1.0, 0.8165, 0.7071, 0.705, 0.6325, 0.6306, 0.5774, 0.5756, 0.5739, 0.5345, 0.5329, 0.5314, 0.5, 0.4985, 0.497, 0.4956, 0.4714, 0.47, 0.4686, 0.4673, 0.4472, 0.4459, 0.4446, 0.4433],
];

/// One mode at a material: its frequency ratio, ring time (against the fundamental's)
/// and level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mode {
    pub ratio: f32,
    pub decay: f32,
    pub level: f32,
}

/// Mode `k` at `material` (0 wood, 0.5 glass, 1 metal), morphing neighbouring tables
/// in log (ratio, ring time and level all move by constant factors).
pub fn mode(material: f32, k: usize) -> Mode {
    let x = 2.0 * material.clamp(0.0, 1.0);
    let i = (x.floor() as usize).min(1);
    let t = x - i as f32;
    let mix = |a: f32, b: f32| a * (b / a).powf(t);
    Mode { ratio: mix(RATIOS[i][k], RATIOS[i + 1][k]), decay: mix(DECAYS[i][k], DECAYS[i + 1][k]), level: mix(LEVELS[i][k], LEVELS[i + 1][k]) }
}
