//! The Quill (harpsichord) engine, heard from outside: exact tuning of the 8' and 4'
//! strings, the choirs' beating with Spread, the pluck point's notch and the Lute
//! stop, Buff's short dull decay, Sustain and its key scaling, the dampers and the
//! jack's thump, the registers' staggered plucks, Touch, clean slot reuse and a loop
//! that never runs away.

mod common;
use common::*;
use synth_core::engines::harpsi::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

const EIGHT: f32 = 0.0;
const EIGHT_EIGHT: f32 = 1.0;
const FOUR: f32 = 2.0;
const FULL: f32 = 4.0;

/// Part 1 on Quill with its defaults; the amp envelope holds and its release outlasts
/// the dampers and the thump, as the presets' do.
fn quill() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Harpsi;
    p.macros = EngineKind::Harpsi.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.6 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// One plain string: 8' alone, no pluck noise, no soundboard.
fn plain() -> Settings {
    let mut s = quill();
    set(&mut s, "registers", EIGHT);
    set(&mut s, "pnoise", 0.0);
    set(&mut s, "board", 0.0);
    s
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// A note held for `hold` seconds, then let go.
fn tap(s: &Settings, note: u8, hold: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0), off(secs(hold) as u32, note)], seconds)
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// How long the partial at `hz` takes to fall 60 dB, from its level in two windows of
/// `w` samples centred on `from` and `to`.
fn t60(x: &[f32], hz: f32, from: f32, to: f32, w: usize) -> f32 {
    let at = |t: f32| &x[secs(t) - w / 2..secs(t) + w / 2];
    let drop = db(partial(at(from), hz)) - db(partial(at(to), hz));
    60.0 * (to - from) / drop
}

/// The amplitude of `x` at exactly `hz`, through a Hann window.
fn amp_at(x: &[f32], hz: f32) -> f32 {
    let n = x.len() as f32;
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, &v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n).cos();
        let (s, c) = (std::f32::consts::TAU * hz * i as f32 / SR).sin_cos();
        re += w * v * c;
        im += w * v * s;
    }
    4.0 * (re * re + im * im).sqrt() / n
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &a) in s.iter().enumerate() {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

/// The energy of `x` between `lo` and `hi` Hz (a direct DFT, so any length works).
fn band_energy(x: &[f32], lo: f32, hi: f32) -> f32 {
    let n = x.len();
    let res = SR / n as f32;
    let mut e = 0.0;
    let mut k = (lo / res).ceil().max(1.0) as usize;
    while k as f32 * res <= hi {
        let w = std::f32::consts::TAU * k as f32 / n as f32;
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for (i, &v) in x.iter().enumerate() {
            let (s, c) = (w * i as f32).sin_cos();
            re += v * c;
            im -= v * s;
        }
        e += re * re + im * im;
        k += 1;
    }
    e
}

/// The fundamental's level in dB every 10 ms, through 0.25 s windows, from 0.2 s on.
fn envelope(x: &[f32], hz: f32) -> Vec<f32> {
    let w = secs(0.25);
    (0..).map(|k| secs(0.2) + k * secs(0.01)).take_while(|&s| s + w <= x.len()).map(|s| db(amp_at(&x[s..s + w], hz))).collect()
}

/// What is left of `env` after a straight-line fit (the decay).
fn ripple(env: &[f32]) -> Vec<f32> {
    let n = env.len() as f32;
    let mx = (n - 1.0) / 2.0;
    let my = env.iter().sum::<f32>() / n;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (i, &y) in env.iter().enumerate() {
        sxy += (i as f32 - mx) * (y - my);
        sxx += (i as f32 - mx).powi(2);
    }
    let slope = sxy / sxx;
    env.iter().enumerate().map(|(i, &y)| y - (my + slope * (i as f32 - mx))).collect()
}

#[test]
fn every_string_sounds_at_its_pitch() {
    for (registers, note, want) in [(EIGHT, 69u8, 440.0f32), (EIGHT, 96, note_hz(96.0)), (EIGHT, 108, note_hz(108.0)), (FOUR, 69, 880.0)] {
        let mut s = plain();
        set(&mut s, "registers", registers);
        set(&mut s, "spread", 0.0);
        let out = play(&s, note, 1.0, 1.0);
        let got = peak_in(&out[secs(0.05)..secs(0.05) + 32_768], 0.9 * want, 1.1 * want);
        assert!(cents(got, want).abs() < 1.0, "registers {registers}, note {note}: {got:.2} Hz, want {want:.2}");
    }
}

#[test]
fn spread_makes_the_choirs_beat() {
    let env = |spread: f32| {
        let mut s = plain();
        set(&mut s, "registers", EIGHT_EIGHT);
        set(&mut s, "spread", spread);
        set(&mut s, "sustain", 30.0);
        set(&mut s, "damping", 0.0);
        envelope(&play(&s, 69, 1.0, 6.5), 440.0 * (spread / 2400.0).exp2())
    };
    // Spread 4: the minima of the fundamental's level come 1 / 1.017 s apart
    let r = ripple(&env(4.0));
    let mins: Vec<f32> = (1..r.len() - 1)
        .filter(|&i| r[i] < r[i - 1] && r[i] <= r[i + 1] && r[i] < -3.0)
        .map(|i| {
            let (a, b, c) = (r[i - 1], r[i], r[i + 1]);
            i as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)
        })
        .collect();
    assert!(mins.len() >= 4, "only {} beats: {mins:?}", mins.len());
    let rate = (mins.len() - 1) as f32 / ((mins[mins.len() - 1] - mins[0]) * 0.01);
    let want = 440.0 * ((4.0f32 / 1200.0).exp2() - 1.0);
    assert!((rate - want).abs() < 0.1, "beats at {rate:.3} Hz, want {want:.3}");
    // Spread 0: no beat
    let flat = ripple(&env(0.0));
    let swing = flat.iter().fold(0.0f32, |m, &v| m.max(v.abs()));
    assert!(swing < 0.5, "Spread 0 still ripples by {swing:.2} dB");
}

#[test]
fn the_pluck_point_notches_the_eighth_harmonic_and_lute_brightens() {
    let f = note_hz(45.0);
    let pluck = |lute: f32| {
        let mut s = plain();
        set(&mut s, "lute", lute);
        set(&mut s, "damping", 0.0);
        let out = play(&s, 45, 1.0, 0.6);
        let w = &out[secs(0.05)..secs(0.05) + 16_384];
        (1..=20).map(|n| partial(w, n as f32 * f)).collect::<Vec<f32>>()
    };
    let open = pluck(0.0);
    for n in [8usize, 16] {
        let notch = db(open[n - 1]) - 0.5 * (db(open[n - 2]) + db(open[n]));
        assert!(notch < -15.0, "harmonic {n} is only {notch:.1} dB below its neighbours");
    }
    let high = |h: &[f32]| 10.0 * (h[9..20].iter().map(|a| a * a).sum::<f32>() / (h[0] * h[0])).log10();
    let lute = pluck(1.0);
    assert!(high(&lute) > high(&open) + 8.0, "harmonics 10-20 re the fundamental: {:.1} dB open, {:.1} dB with Lute", high(&open), high(&lute));
}

#[test]
fn buff_makes_a_short_dull_pluck() {
    let f = note_hz(57.0);
    let ring = |buff: f32| {
        let mut s = plain();
        set(&mut s, "buff", buff);
        let out = play(&s, 57, 1.0, 3.0);
        let t = if buff > 0.5 { t60(&out, f, 0.1, 0.4, 4096) } else { t60(&out, f, 0.3, 2.5, 4096) };
        (t, centroid(&out[secs(0.05)..secs(0.05) + 4096]))
    };
    let ((open_t, open_c), (buff_t, buff_c)) = (ring(0.0), ring(1.0));
    assert!(buff_t <= open_t / 6.0, "T60 {open_t:.2} s open, {buff_t:.2} s with Buff");
    assert!(buff_c <= 0.7 * open_c, "centroid {open_c:.0} Hz open, {buff_c:.0} Hz with Buff");
}

#[test]
fn sustain_is_set_at_middle_c_and_halves_two_octaves_up() {
    let ring = |note: u8, from: f32, to: f32| {
        let mut s = plain();
        set(&mut s, "damping", 0.0);
        set(&mut s, "sustain", 4.0);
        let out = play(&s, note, 1.0, to + 0.2);
        t60(&out, note_hz(note as f32), from, to, 8192)
    };
    let c4 = ring(60, 0.4, 3.0);
    assert!((c4 / 4.0 - 1.0).abs() < 0.15, "note 60 rang for {c4:.2} s, want 4");
    let c6 = ring(84, 0.3, 1.6);
    assert!((c6 / 2.0 - 1.0).abs() < 0.2, "note 84 rang for {c6:.2} s, want 2");
}

/// When the note falls 60 dB below its level just before the key-up at 1 s.
fn silenced_after(out: &[f32]) -> f32 {
    let frame = secs(0.01);
    let before = peak(&out[secs(0.95)..secs(1.0)]);
    let k = (0..).map(|k| secs(1.0) + k * frame).find(|&s| s + frame > out.len() || peak(&out[s..s + frame]) < before * 1e-3).unwrap();
    (k - secs(1.0)) as f32 / SR
}

#[test]
fn the_dampers_stop_the_note_in_the_damper_time() {
    for damper in [0.08, 0.3] {
        let mut s = plain();
        set(&mut s, "thump", 0.0);
        set(&mut s, "damper", damper);
        s.parts[0].amp.release = 5.0;
        set(&mut s, "damping", 0.0);
        let out = tap(&s, 60, 1.0, 1.8);
        let got = silenced_after(&out);
        assert!((got / damper - 1.0).abs() < 0.2, "Damper {damper}: silent after {got:.3} s");
    }
}

#[test]
fn key_up_tocks() {
    let with = |thump: f32| {
        let mut s = plain();
        set(&mut s, "thump", thump);
        tap(&s, 72, 1.0, 1.3)
    };
    let (none, full) = (with(0.0), with(1.0));
    let same = none[..secs(1.0)].iter().zip(&full[..secs(1.0)]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(db(same) < -80.0, "Thump changes the note before key-up by {:.1} dB", db(same));
    let low = |x: &[f32]| band_energy(&x[secs(1.0)..secs(1.03)], 20.0, 1000.0);
    let lift = 10.0 * (low(&full) / low(&none)).log10();
    assert!(lift > 6.0, "Thump 1 adds only {lift:.1} dB below 1 kHz after key-up");
}

#[test]
fn the_registers_pluck_one_after_another() {
    for (stagger, want) in [(10.0, secs(0.01)), (0.0, 0)] {
        let mut one = plain();
        set(&mut one, "stagger", stagger);
        let mut two = one;
        set(&mut two, "registers", EIGHT_EIGHT);
        let (a, b) = (play(&one, 60, 1.0, 0.1), play(&two, 60, 1.0, 0.1));
        let first = |x: &[f32]| x.iter().position(|v| v.abs() > 1e-6).unwrap();
        let second = a.iter().zip(&b).position(|(x, y)| (x - y).abs() > 1e-6).unwrap();
        assert_eq!(first(&a), first(&b), "Stagger {stagger}: the first string starts on its own sample");
        let gap = second as i64 - first(&a) as i64;
        assert!((gap - want as i64).abs() <= secs(0.0005) as i64, "Stagger {stagger}: the second string starts {gap} samples after the first, want {want}");
    }
}

#[test]
fn touch_sets_whether_velocity_brightens() {
    let bright = |touch: f32, velocity: f32| {
        let mut s = plain();
        set(&mut s, "touch", touch);
        centroid(&play(&s, 57, velocity, 0.3)[secs(0.02)..secs(0.02) + 8192])
    };
    let (soft, hard) = (bright(0.0, 0.3), bright(0.0, 1.0));
    assert!((hard / soft - 1.0).abs() < 0.02, "Touch 0: centroid {soft:.0} Hz soft, {hard:.0} Hz hard");
    let (soft, hard) = (bright(1.0, 0.3), bright(1.0, 1.0));
    assert!(hard > 1.3 * soft, "Touch 1: centroid {soft:.0} Hz soft, {hard:.0} Hz hard");
}

#[test]
fn a_reused_slot_starts_clean() {
    let mut s = plain();
    s.parts[0].amp.release = 0.02;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 45, 1.0), off(secs(0.5) as u32, 45), on(secs(0.8) as u32, 64, 1.0)], 1.2);
    let w = &out[secs(0.81)..secs(0.81) + 16_384];
    let old = db(partial(w, note_hz(45.0)));
    let new = db(partial(w, note_hz(64.0)));
    assert!(old < new - 50.0, "the old note is only {:.1} dB below the new one", new - old);
}

#[test]
fn the_longest_ring_never_runs_away() {
    let mut s = quill();
    set(&mut s, "registers", FULL);
    set(&mut s, "sustain", 30.0);
    set(&mut s, "damping", 0.0);
    set(&mut s, "four", 1.0);
    for note in [24u8, 69] {
        let out = play(&s, note, 1.0, 30.0);
        assert!(out.iter().all(|x| x.is_finite()), "note {note}");
        assert!(db(peak(&out)) < 0.0, "note {note}: peak {:.1} dBFS", db(peak(&out)));
        assert!(rms(&out[secs(29.0)..]) < 0.5 * rms(&out[..secs(1.0)]), "note {note} still decays");
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = quill();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = tap(&s, note, 0.3, 0.6);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for registers in [EIGHT, EIGHT_EIGHT, FOUR, FULL] {
        for note in [40u8, 60, 84] {
            let mut s = quill();
            set(&mut s, "registers", registers);
            let p = db(peak(&play(&s, note, 1.0, 0.5)));
            assert!((-12.0..=0.0).contains(&p), "registers {registers}, note {note}: {p:.1} dBFS");
        }
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let out = tap(&quill(), 48, 0.5, 1.6);
    assert!(db(peak(&out[secs(1.25)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(1.25)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let t = std::time::Instant::now();
    let out = tap(&quill(), 48, 0.2, 5.0);
    assert!(out[secs(1.5)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}


