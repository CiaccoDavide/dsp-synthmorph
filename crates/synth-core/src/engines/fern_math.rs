//! Fern's mathematics: the four seed polylines, the exact Fourier transform of a
//! polyline, and the tables that turn Leaf's fractal interpolation function into a
//! short loop of complex multiply-adds.
//!
//! Leaf draws one cycle as `f = S + dⱼ (f(N t − j) − B(N t − j))` on piece j of N: the
//! seed S, plus a squashed copy of the whole cycle (less its base line B, the line from
//! S(0) to S(1)) scaled by dⱼ. Its transform obeys
//! `F(ω) = Ŝ(ω) + A(ω) (F(ω / N) − B̂(ω / N))` with `A(ω) = (1/N) Σ dⱼ e^(−2πiωj/N)`.
//! For harmonic k the recursion visits ω = k, k/N, k/N², …: Ŝ, B̂ and the two halves of
//! A (even and odd pieces, so Twist can weigh the odd ones) at those points depend only
//! on the seed and N, so [`Tables`] computes them once, in f64, in `reset`. Roughness,
//! Twist and Depth then cost `Depth` complex multiply-adds per harmonic.

/// A complex number (re, im).
pub type C = (f32, f32);

pub const SEEDS: &[&str] = &["Arch", "Ramp", "Zigzag", "Steps"];
/// Each seed's points (t, y) over one cycle, t rising from 0 to 1.
pub const SEED_POINTS: [&[(f64, f64)]; 4] = [
    &[(0.0, 0.0), (0.15, 0.6), (0.35, 0.95), (0.5, 1.0), (0.65, 0.95), (0.85, 0.6), (1.0, 0.0)],
    // a ramp with a bend: a straight one is its own base line, and Leaf would draw nothing on it
    &[(0.0, -1.0), (0.35, 0.0), (0.7, 0.3), (1.0, 1.0)],
    &[(0.0, 0.0), (0.25, 1.0), (0.5, -0.3), (0.75, 0.6), (1.0, 0.0)],
    &[(0.0, -1.0), (0.24, -1.0), (0.26, 0.0), (0.49, 0.0), (0.51, 1.0), (0.74, 1.0), (0.76, 0.0), (1.0, 0.0)],
];
/// Harmonics per Leaf spectrum.
pub const HARMONICS: usize = 64;
/// Recursion levels kept: Depth 8, plus one for Zoom's blend toward Depth + 1.
pub const LEVELS: usize = 9;
/// Branches from 2 to 5.
pub const BRANCH_MIN: usize = 2;
pub const BRANCH_COUNT: usize = 4;

/// `∫₀¹ y(t) e^(−2πiωt) dt` for the polyline through `points`.
pub fn poly_ft(points: &[(f64, f64)], omega: f64) -> (f64, f64) {
    let a = std::f64::consts::TAU * omega;
    let (mut re, mut im) = (0.0, 0.0);
    for w in points.windows(2) {
        let ((t0, y0), (t1, y1)) = (w[0], w[1]);
        let dt = t1 - t0;
        if dt <= 0.0 {
            continue;
        }
        if (a * dt).abs() < 1e-4 {
            // a nearly flat phase across the segment: its area at its middle's phase
            let tm = 0.5 * (t0 + t1);
            let area = 0.5 * (y0 + y1) * dt;
            re += area * (a * tm).cos();
            im -= area * (a * tm).sin();
            continue;
        }
        let s = (y1 - y0) / dt;
        // the antiderivative of y e^(−iat): y e^(−iat) i/a + s e^(−iat) / a²
        let anti = |t: f64, y: f64| {
            let (c, sn) = ((a * t).cos(), (a * t).sin());
            (y * sn / a + s * c / (a * a), y * c / a - s * sn / (a * a))
        };
        let (r1, i1) = anti(t1, y1);
        let (r0, i0) = anti(t0, y0);
        re += r1 - r0;
        im += i1 - i0;
    }
    (re, im)
}

/// The seed's value at `t` (0..1), by linear interpolation.
pub fn poly_at(points: &[(f64, f64)], t: f64) -> f64 {
    for w in points.windows(2) {
        let ((t0, y0), (t1, y1)) = (w[0], w[1]);
        if t <= t1 {
            return if t1 > t0 { y0 + (y1 - y0) * (t - t0).max(0.0) / (t1 - t0) } else { y1 };
        }
    }
    points.last().map_or(0.0, |p| p.1)
}

/// One seed and branch count's tables, per level l (ω = k / N^l) and harmonic k:
/// Ŝ(ω), B̂(ω / N), and A's even and odd halves at ω.
#[derive(Clone)]
pub struct Table {
    s: [[C; HARMONICS]; LEVELS],
    b: [[C; HARMONICS]; LEVELS],
    even: [[C; HARMONICS]; LEVELS],
    odd: [[C; HARMONICS]; LEVELS],
}

fn c32((re, im): (f64, f64)) -> C {
    (re as f32, im as f32)
}

impl Table {
    pub fn new(seed: usize, branches: usize) -> Table {
        let pts = SEED_POINTS[seed];
        let (y0, y1) = (pts[0].1, pts[pts.len() - 1].1);
        let base = [(0.0, y0), (1.0, y1)];
        let n = branches as f64;
        let mut t = Table { s: [[(0.0, 0.0); HARMONICS]; LEVELS], b: [[(0.0, 0.0); HARMONICS]; LEVELS], even: [[(0.0, 0.0); HARMONICS]; LEVELS], odd: [[(0.0, 0.0); HARMONICS]; LEVELS] };
        for l in 0..LEVELS {
            for k in 0..HARMONICS {
                let w = (k + 1) as f64 / n.powi(l as i32);
                t.s[l][k] = c32(poly_ft(pts, w));
                t.b[l][k] = c32(poly_ft(&base, w / n));
                let (mut e, mut o) = ((0.0, 0.0), (0.0, 0.0));
                for j in 0..branches {
                    let ph = -std::f64::consts::TAU * w * j as f64 / n;
                    let z = (ph.cos() / n, ph.sin() / n);
                    if j % 2 == 0 {
                        e = (e.0 + z.0, e.1 + z.1);
                    } else {
                        o = (o.0 + z.0, o.1 + z.1);
                    }
                }
                t.even[l][k] = c32(e);
                t.odd[l][k] = c32(o);
            }
        }
        t
    }

    /// The seed's own harmonic k + 1.
    pub fn seed(&self, k: usize) -> C {
        self.s[0][k]
    }

    /// Leaf's harmonic k + 1 at an integer `depth` (1..=LEVELS): `d` is |dⱼ| and `odd`
    /// the odd pieces' sign (1 to −1, from Twist).
    pub fn leaf(&self, k: usize, depth: usize, d: f32, odd: f32) -> C {
        let depth = depth.clamp(1, LEVELS);
        let mut v = self.s[depth - 1][k];
        for l in (0..depth - 1).rev() {
            let (e, o) = (self.even[l][k], self.odd[l][k]);
            let a = (d * (e.0 + odd * o.0), d * (e.1 + odd * o.1));
            let (x, y) = (v.0 - self.b[l][k].0, v.1 - self.b[l][k].1);
            let s = self.s[l][k];
            v = (s.0 + a.0 * x - a.1 * y, s.1 + a.0 * y + a.1 * x);
        }
        v
    }
}

/// Every seed × branch count.
pub struct Tables(Vec<Table>);

impl Tables {
    pub fn new() -> Tables {
        Tables((0..SEED_POINTS.len() * BRANCH_COUNT).map(|i| Table::new(i / BRANCH_COUNT, BRANCH_MIN + i % BRANCH_COUNT)).collect())
    }

    pub fn get(&self, seed: usize, branches: usize) -> &Table {
        let b = branches.clamp(BRANCH_MIN, BRANCH_MIN + BRANCH_COUNT - 1) - BRANCH_MIN;
        &self.0[seed.min(SEED_POINTS.len() - 1) * BRANCH_COUNT + b]
    }
}

impl Default for Tables {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ∫₀¹ f e^(−2πikt) dt from `m` samples of one cycle (the trapezoid rule over the
    /// cycle: the sample at 0 stands for the mean of the ends).
    fn dft(f: &[f64], end: f64, k: usize) -> (f64, f64) {
        let m = f.len();
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &v) in f.iter().enumerate() {
            let v = if i == 0 { 0.5 * (v + end) } else { v };
            let ph = -std::f64::consts::TAU * (k * i) as f64 / m as f64;
            re += v * ph.cos();
            im += v * ph.sin();
        }
        (re / m as f64, im / m as f64)
    }

    fn db(a: (f64, f64)) -> f64 {
        10.0 * (a.0 * a.0 + a.1 * a.1).log10()
    }

    #[test]
    fn the_polyline_transform_matches_a_fine_dft() {
        for pts in SEED_POINTS {
            let m = 65_536;
            let f: Vec<f64> = (0..m).map(|i| poly_at(pts, i as f64 / m as f64)).collect();
            for k in 1..=32 {
                let (want, got) = (dft(&f, pts[pts.len() - 1].1, k), poly_ft(pts, k as f64));
                if db(want) < -90.0 {
                    continue;
                }
                assert!((db(want) - db(got)).abs() < 0.1, "harmonic {k}: {:.2} dB against {:.2}", db(got), db(want));
            }
        }
    }

    #[test]
    fn leaf_at_depth_1_is_the_seed() {
        let t = Table::new(2, 3);
        for k in 0..32 {
            let (a, b) = (t.leaf(k, 1, 0.7, 1.0), c32(poly_ft(SEED_POINTS[2], (k + 1) as f64)));
            assert!((a.0 - b.0).abs() < 1e-6 && (a.1 - b.1).abs() < 1e-6);
        }
    }

    #[test]
    fn leaf_matches_the_ifs_drawn_on_a_table() {
        // Arch, Branches 3, |d| 0.7, Depth 6: the IFS applied 5 times to the seed on a
        // 3^10-point table (every squashed index lands on a sample), then a DFT
        let (seed, n, d, depth) = (0usize, 3usize, 0.7f64, 6usize);
        let pts = SEED_POINTS[seed];
        let m = 59_049;
        let s: Vec<f64> = (0..m).map(|i| poly_at(pts, i as f64 / m as f64)).collect();
        let (y0, y1) = (pts[0].1, pts[pts.len() - 1].1);
        let base = |i: usize| y0 + (y1 - y0) * i as f64 / m as f64;
        let mut f = s.clone();
        for _ in 1..depth {
            let old = f.clone();
            for i in 0..m {
                let j = (n * i) / m;
                let u = n * i - j * m;
                f[i] = s[i] + d * (old[u] - base(u));
            }
        }
        let t = Table::new(seed, n);
        for k in 1..=32 {
            let want = dft(&f, y1, k);
            let got = t.leaf(k - 1, depth, d as f32, 1.0);
            let got = (got.0 as f64, got.1 as f64);
            if db(want) < -80.0 {
                continue;
            }
            assert!((db(want) - db(got)).abs() < 0.5, "harmonic {k}: {:.2} dB against {:.2}", db(got), db(want));
            let dphi = (got.1.atan2(got.0) - want.1.atan2(want.0) + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
            assert!(dphi.abs() < 0.05, "harmonic {k}: phase off by {dphi:.3} rad");
        }
    }
}
