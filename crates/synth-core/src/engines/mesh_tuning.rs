//! Mesh's tuning maths: the grid for each Size and Shape, the exact modes of the
//! discrete sheet, solving the wave speed λ and stiffness μ so that mode (1, 1) lands on
//! the note, the stability (CFL) bound and the oversampling that keeps within it, and
//! Warp's uneven tension with its tuning correction (Rayleigh–Ritz, tabled). Pure, no
//! allocation.
//!
//! The scheme is `u⁺ = 2u − u⁻ + λ² c² ⊙ Lu − μ² L(Lu)` on an Nx × Ny grid with clamped
//! edges (and Lu = 0 on them, so L² shares L's eigenvectors). Mode (m, n) then obeys
//! `4 sin²(θ / 2) = λ² s + μ² s²`, θ its phase step per substep, with
//! `s = 4 sin²(mπ / 2(Nx + 1)) + 4 sin²(nπ / 2(Ny + 1))`.

use std::f64::consts::PI;

/// Nodes per layer, at most (Size 12, Long: 9 × 17).
pub const MAX_NODES: usize = 160;
/// The CFL margin: `8 λ² max(c²) + 64 μ² ≤ CFL` (4 is the limit).
pub const CFL: f64 = 3.8;
/// Substeps per sample to choose from.
pub const OVERSAMPLE: [usize; 4] = [1, 2, 4, 8];
/// Headroom above the note the oversampling must cover (st).
pub const HEADROOM: f64 = 12.0;
/// Warp at ±1 makes the centre this much tighter than 1 (and the corners this much
/// looser), or the reverse.
pub const WARP: f64 = 0.8;

/// (Nx, Ny) for `size` (4..12) and `shape` (0 Square, 1 Oblong ≈ 2:3, 2 Long ≈ 1:2).
pub fn geometry(size: usize, shape: usize) -> (usize, usize) {
    let n = size.clamp(4, 12) as f64;
    let (a, b) = match shape {
        1 => (0.82, 1.22),
        2 => (0.71, 1.41),
        _ => (1.0, 1.0),
    };
    (((n * a).round() as usize).max(2), ((n * b).round() as usize).max(2))
}

/// The Laplacian eigenvalue of mode (m, n) on an `nx` × `ny` grid.
pub fn s(m: usize, n: usize, nx: usize, ny: usize) -> f64 {
    let a = (m as f64 * PI / (2.0 * (nx + 1) as f64)).sin();
    let b = (n as f64 * PI / (2.0 * (ny + 1) as f64)).sin();
    4.0 * a * a + 4.0 * b * b
}

/// `4 sin²(θ / 2)` for `hz` at `rate` substeps a second.
pub fn r(hz: f64, rate: f64) -> f64 {
    let half = (PI * hz / rate).min(PI / 2.0);
    4.0 * half.sin().powi(2)
}

/// The phase step θ of a mode with Laplacian eigenvalue `s` under (λ², μ²), with the
/// fundamental's tension scaled by `rho` (1 without Warp).
pub fn theta(s: f64, l2: f64, m2: f64) -> f64 {
    2.0 * ((l2 * s + m2 * s * s).max(0.0).sqrt() / 2.0).min(1.0).asin()
}

/// (λ², μ²) putting mode (1, 1) on `r` (see [`r`]): `stiff` (0..1) is the share of its
/// restoring force from bending, and `rho` the Warp correction (the fundamental's mean
/// tension, see [`rho`]).
pub fn solve(r: f64, stiff: f64, s11: f64, rho: f64) -> (f64, f64) {
    ((1.0 - stiff) * r / (s11 * rho), stiff * r / (s11 * s11))
}

/// The CFL sum, which must stay under [`CFL`].
pub fn cfl(l2: f64, m2: f64, cmax: f64) -> f64 {
    8.0 * l2 * cmax + 64.0 * m2
}

/// The relative tension c² at node (i, j) (1-based) for `warp` (−1..1).
pub fn tension(i: usize, j: usize, nx: usize, ny: usize, warp: f64) -> f64 {
    let x = 2.0 * i as f64 / (nx + 1) as f64 - 1.0;
    let y = 2.0 * j as f64 / (ny + 1) as f64 - 1.0;
    let r2 = 0.5 * (x * x + y * y);
    1.0 + warp * WARP * (1.0 - 2.0 * r2)
}

/// The largest c² `warp` gives.
pub fn cmax(warp: f64) -> f64 {
    1.0 + WARP * warp.abs()
}

/// Warp values the tuning table holds, evenly from −1 to 1.
pub const WARP_STEPS: usize = 17;

/// The warped fundamental's Laplacian eigenvalue over the unwarped one's: by
/// Rayleigh–Ritz over the 16 lowest symmetric (odd, odd) modes, solving
/// `K y = s M y` with K = diag(s) and M the modes' products weighted by 1 / c². The
/// first-order estimate (the mean c² under mode (1, 1)) was 160 cents off at Warp −1.
/// Allocates: for [`rho`]'s table only.
pub fn ritz(nx: usize, ny: usize, warp: f64) -> f64 {
    let ms: Vec<usize> = (1..=nx).step_by(2).take(4).collect();
    let ns: Vec<usize> = (1..=ny).step_by(2).take(4).collect();
    let modes: Vec<(usize, usize)> = ms.iter().flat_map(|&m| ns.iter().map(move |&n| (m, n))).collect();
    let k = modes.len();
    let shape = |(m, n): (usize, usize), i: usize, j: usize| (m as f64 * PI * i as f64 / (nx + 1) as f64).sin() * (n as f64 * PI * j as f64 / (ny + 1) as f64).sin();
    let mut mass = vec![0.0; k * k];
    for j in 1..=ny {
        for i in 1..=nx {
            let w = 1.0 / tension(i, j, nx, ny, warp);
            for a in 0..k {
                let pa = shape(modes[a], i, j);
                for b in a..k {
                    let v = w * pa * shape(modes[b], i, j);
                    mass[a * k + b] += v;
                    if b != a {
                        mass[b * k + a] += v;
                    }
                }
            }
        }
    }
    // the modes are orthogonal with norm (nx + 1)(ny + 1) / 4 under the unweighted sum
    let norm = ((nx + 1) * (ny + 1)) as f64 / 4.0;
    let stiff: Vec<f64> = modes.iter().map(|&(m, n)| s(m, n, nx, ny) * norm).collect();
    // M = C Cᵀ (Cholesky), then the symmetric C⁻¹ K C⁻ᵀ
    let mut c = vec![0.0; k * k];
    for i in 0..k {
        for j in 0..=i {
            let mut sum = mass[i * k + j];
            for p in 0..j {
                sum -= c[i * k + p] * c[j * k + p];
            }
            c[i * k + j] = if i == j { sum.max(1e-300).sqrt() } else { sum / c[j * k + j] };
        }
    }
    // X = C⁻¹ diag(stiff)^½, so X Xᵀ = C⁻¹ K C⁻ᵀ
    let mut x = vec![0.0; k * k];
    for col in 0..k {
        // forward-solve C y = e_col √stiff[col]
        for i in 0..k {
            let mut sum = if i == col { stiff[col].sqrt() } else { 0.0 };
            for p in 0..i {
                sum -= c[i * k + p] * x[p * k + col];
            }
            x[i * k + col] = sum / c[i * k + i];
        }
    }
    let mut a = vec![0.0; k * k];
    for i in 0..k {
        for j in 0..k {
            a[i * k + j] = (0..k).map(|p| x[i * k + p] * x[j * k + p]).sum();
        }
    }
    jacobi(a, k)[0] / s(1, 1, nx, ny)
}

/// The eigenvalues of a symmetric matrix (row-major, n × n), smallest first, by cyclic
/// Jacobi. Allocates.
pub fn jacobi(mut a: Vec<f64>, n: usize) -> Vec<f64> {
    for _ in 0..100 {
        let mut off = 0.0;
        for p in 0..n {
            for q in p + 1..n {
                off += a[p * n + q].powi(2);
            }
        }
        if off < 1e-22 {
            break;
        }
        for p in 0..n {
            for q in p + 1..n {
                let apq = a[p * n + q];
                if apq.abs() < 1e-300 {
                    continue;
                }
                let th = (a[q * n + q] - a[p * n + p]) / (2.0 * apq);
                let t = if th == 0.0 { 1.0 } else { th.signum() / (th.abs() + (th * th + 1.0).sqrt()) };
                let cs = 1.0 / (t * t + 1.0).sqrt();
                let sn = t * cs;
                for kk in 0..n {
                    let (akp, akq) = (a[kk * n + p], a[kk * n + q]);
                    a[kk * n + p] = cs * akp - sn * akq;
                    a[kk * n + q] = sn * akp + cs * akq;
                }
                for kk in 0..n {
                    let (apk, aqk) = (a[p * n + kk], a[q * n + kk]);
                    a[p * n + kk] = cs * apk - sn * aqk;
                    a[q * n + kk] = sn * apk + cs * aqk;
                }
            }
        }
    }
    let mut e: Vec<f64> = (0..n).map(|i| a[i * n + i]).collect();
    e.sort_by(f64::total_cmp);
    e
}

/// [`ritz`] for every Size and Shape at [`WARP_STEPS`] warps, built once per process
/// (D36) on the first `reset`.
fn table() -> &'static [[f64; WARP_STEPS]] {
    static TABLE: std::sync::OnceLock<Vec<[f64; WARP_STEPS]>> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = Vec::with_capacity(27);
        for size in 4..=12 {
            for shape in 0..3 {
                let (nx, ny) = geometry(size, shape);
                let mut row = [1.0; WARP_STEPS];
                for (k, v) in row.iter_mut().enumerate() {
                    let w = -1.0 + 2.0 * k as f64 / (WARP_STEPS - 1) as f64;
                    *v = if w == 0.0 { 1.0 } else { ritz(nx, ny, w) };
                }
                t.push(row);
            }
        }
        t
    })
}

/// Build the tuning table now (call from `reset`, off the audio thread).
pub fn prepare() {
    table();
}

/// The warped fundamental's eigenvalue over the unwarped one's, for the grid of `size`
/// and `shape` at `warp`, interpolated from the table: 1 at Warp 0. No allocation once
/// [`prepare`]d.
pub fn rho(size: usize, shape: usize, warp: f64) -> f64 {
    let row = &table()[(size.clamp(4, 12) - 4) * 3 + shape.min(2)];
    let x = (warp.clamp(-1.0, 1.0) + 1.0) / 2.0 * (WARP_STEPS - 1) as f64;
    let k = (x.floor() as usize).min(WARP_STEPS - 2);
    let f = x - k as f64;
    row[k] + (row[k + 1] - row[k]) * f
}

/// The substeps a sample and the Stiffness to use for a note at `hz`: the fewest
/// substeps whose CFL sum holds for `hz` + [`HEADROOM`] at `stiff`; at 8 substeps, the
/// most Stiffness that still holds (λ is clamped beyond that, at render time).
pub fn choose(hz: f64, sample_rate: f64, size: usize, shape: usize, stiff: f64, warp: f64) -> (usize, f64) {
    let (nx, ny) = geometry(size, shape);
    let top = hz * (HEADROOM / 12.0).exp2();
    let (s11, rh, cm) = (s(1, 1, nx, ny), rho(size, shape, warp), cmax(warp));
    let fits = |os: usize, st: f64| {
        let (l2, m2) = solve(r(top, sample_rate * os as f64), st, s11, rh);
        cfl(l2, m2, cm) <= CFL
    };
    for os in OVERSAMPLE {
        if fits(os, stiff) {
            return (os, stiff);
        }
    }
    // 8 substeps aren't enough: back the Stiffness off until they are
    let mut st = stiff;
    while st > 0.0 && !fits(8, st) {
        st = (st - 0.05).max(0.0);
    }
    (8, st)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// −L on an nx × ny grid with clamped edges, symmetrised with tension weights:
    /// C^½ (−L) C^½, whose eigenvalues are those of C (−L).
    pub fn operator(nx: usize, ny: usize, warp: f64) -> Vec<f64> {
        let n = nx * ny;
        let idx = |i: usize, j: usize| (j - 1) * nx + (i - 1);
        let mut a = vec![0.0; n * n];
        for j in 1..=ny {
            for i in 1..=nx {
                let k = idx(i, j);
                let ck = tension(i, j, nx, ny, warp).sqrt();
                a[k * n + k] = 4.0 * ck * ck;
                let mut link = |i2: usize, j2: usize| {
                    if i2 >= 1 && i2 <= nx && j2 >= 1 && j2 <= ny {
                        let k2 = idx(i2, j2);
                        a[k * n + k2] = -ck * tension(i2, j2, nx, ny, warp).sqrt();
                    }
                };
                link(i + 1, j);
                link(i - 1, j);
                link(i, j + 1);
                link(i, j - 1);
            }
        }
        a
    }

    #[test]
    fn the_mode_formula_matches_the_laplacians_eigenvalues() {
        for (nx, ny) in [(4, 4), (3, 5)] {
            let e = jacobi(operator(nx, ny, 0.0), nx * ny);
            let mut want: Vec<f64> = (1..=nx).flat_map(|m| (1..=ny).map(move |n| s(m, n, nx, ny))).collect();
            want.sort_by(f64::total_cmp);
            for (a, b) in e.iter().zip(&want) {
                assert!((a - b).abs() < 1e-9, "{nx}×{ny}: {a} against {b}");
            }
        }
    }

    #[test]
    fn the_solve_puts_mode_1_1_on_the_note() {
        for (size, shape) in [(4, 0), (8, 1), (12, 2)] {
            let (nx, ny) = geometry(size, shape);
            for stiff in [0.0, 0.5, 0.9] {
                let rate = 48_000.0;
                let want = r(440.0, rate);
                let (l2, m2) = solve(want, stiff, s(1, 1, nx, ny), 1.0);
                let got = theta(s(1, 1, nx, ny), l2, m2) * rate / (2.0 * PI);
                assert!((got / 440.0 - 1.0).abs() < 1e-9, "{size}/{shape}/{stiff}: {got}");
            }
        }
    }

    #[test]
    fn every_grid_fits_its_nodes() {
        for size in 4..=12 {
            for shape in 0..3 {
                let (nx, ny) = geometry(size, shape);
                assert!(nx * ny <= MAX_NODES && nx >= 2 && ny >= 2, "{size}/{shape}: {nx}×{ny}");
            }
        }
    }

    #[test]
    fn the_cfl_bound_holds_everywhere() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for size in 4..=12 {
                for shape in 0..3 {
                    let (nx, ny) = geometry(size, shape);
                    for stiff in [0.0, 0.45, 0.9] {
                        for warp in [-1.0, 0.0, 1.0] {
                            for note in 0..128 {
                                let hz = 440.0 * ((note as f64 - 69.0) / 12.0).exp2();
                                let (os, st) = choose(hz, rate, size, shape, stiff, warp);
                                // the note and a full 24-semitone bend, clamped as render does
                                for bend in [0.0, 12.0, 24.0] {
                                    let (l2, m2) = solve(r(hz * (bend / 12.0f64).exp2(), rate * os as f64), st, s(1, 1, nx, ny), rho(size, shape, warp));
                                    let c = cfl(l2, m2, cmax(warp));
                                    let k = if c > CFL { CFL / c } else { 1.0 };
                                    assert!(cfl(l2 * k, m2 * k, cmax(warp)) <= CFL + 1e-9);
                                    if bend <= HEADROOM {
                                        assert!(c <= CFL + 1e-9 || os == 8, "note {note} + {bend} st, {size}/{shape}/{stiff}/{warp} at {rate}: {c} with {os}×");
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_membrane_on_8_by_8_needs_no_oversampling_up_to_note_87() {
        // note 87 + 12 st of headroom (2.49 kHz) is the last within 3.8 at one step
        let hz = |n: f64| 440.0 * ((n - 69.0) / 12.0f64).exp2();
        assert_eq!(choose(hz(87.0), 48_000.0, 8, 0, 0.0, 0.0).0, 1);
        assert_eq!(choose(hz(88.0), 48_000.0, 8, 0, 0.0, 0.0).0, 2);
    }

    #[test]
    fn the_rayleigh_correction_tunes_a_warped_sheet_within_20_cents() {
        for (nx, ny) in [(6, 6), (8, 8), (5, 7)] {
        for warp in [-1.0, -0.5, 0.5, 1.0] {
            let true_s = jacobi(operator(nx, ny, warp), nx * ny)[0];
            let est = s(1, 1, nx, ny) * ritz(nx, ny, warp);
            // at a low frequency θ ∝ √s, so the pitch error is half the ratio's log
            let cents = 1200.0 * 0.5 * (est / true_s).log2();
            assert!(cents.abs() < 20.0, "{nx}×{ny}, warp {warp}: {cents:.1} cents");
        }
        }
    }

    #[test]
    fn the_table_matches_ritz_on_its_points() {
        let (nx, ny) = geometry(8, 1);
        assert!((rho(8, 1, 0.5) - ritz(nx, ny, 0.5)).abs() < 1e-12);
        assert_eq!(rho(8, 1, 0.0), 1.0);
    }
}
