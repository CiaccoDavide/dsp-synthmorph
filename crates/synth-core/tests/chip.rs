//! The Pixel (8-bit chip) engine, heard from outside: it plays in tune and clean with
//! the crusher off, the duties notch the harmonics they should, the triangle has its 16
//! stairs, the noise loops at 93 clocks in Short mode and not in Long, sync keeps the
//! pitch while it brightens, ring makes sum and difference tones, the arpeggio and the
//! sweep land where they should, Bits and Rate crush as they say, every noise hit is
//! the same, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::chip::INFO;
use synth_core::envelope::Adsr;
use synth_core::modulation::{Dest, LfoShape, Route, Source};
use synth_core::{note_hz, EngineKind, Settings, Synth};

/// The chip's own delay (the band-limited corrections), in samples.
const DELAY: usize = 8;

fn pixel() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Chip;
    p.macros = EngineKind::Chip.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap()
}

/// The crusher off: Bits 16, Rate at the top.
fn clean() -> Settings {
    let mut s = pixel();
    set(&mut s, "bits", 16.0);
    set(&mut s, "rate", 48_000.0);
    s
}

fn wave(s: &mut Settings, name: &str) {
    let w = ["Pulse", "Triangle", "Saw", "Noise"].iter().position(|n| *n == name).unwrap();
    set(s, "wave", w as f32);
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.3)..secs(0.3) + 32_768]
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The strongest component that is not a harmonic of `f`, in dB under the strongest
/// harmonic, and where it is.
fn worst_inharmonic(x: &[f32], f: f32) -> (f32, f32) {
    let (spec, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let strongest = spec.iter().cloned().fold(0.0, f32::max);
    let mut worst = (f32::MIN, 0.0);
    for (k, v) in spec.iter().enumerate() {
        let h = hz(k);
        if h < 40.0 || (h - (h / f).round() * f).abs() < 40.0 {
            continue;
        }
        let rel = db(v / strongest);
        if rel > worst.0 {
            worst = (rel, h);
        }
    }
    worst
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate() {
        num += k as f32 * SR / n as f32 * v * v;
        den += v * v;
    }
    num / den
}

#[test]
fn notes_play_at_their_pitch_with_the_crusher_off() {
    for note in [45u8, 69, 96] {
        let mut s = clean();
        set(&mut s, "duty", 2.0); // 50 %
        let out = play(&s, note, 1.2);
        let f = note_hz(f32::from(note));
        let hz = peak_in(steady(&out), 0.9 * f, 1.1 * f);
        let c = cents(hz, f);
        assert!(c.abs() < 1.0, "note {note}: {hz:.3} Hz, {c:.2} ct");
    }
}

#[test]
fn each_duty_notches_the_harmonics_it_should() {
    let f = note_hz(45.0);
    let h = |x: &[f32], k: usize| db(partial(x, f * k as f32));
    // 25 %: every 4th harmonic is missing
    let mut s = clean();
    set(&mut s, "duty", 1.0);
    let out = play(&s, 45, 1.2);
    let x = steady(&out);
    for k in [4usize, 8] {
        let gap = h(x, k - 1).min(h(x, k + 1)) - h(x, k);
        assert!(gap >= 30.0, "25 %: harmonic {k} only {gap:.1} dB under its neighbours");
    }
    // 12.5 %: the 8th is
    set(&mut s, "duty", 0.0);
    let out = play(&s, 45, 1.2);
    let x = steady(&out);
    let gap = h(x, 7).min(h(x, 9)) - h(x, 8);
    assert!(gap >= 30.0, "12.5 %: harmonic 8 only {gap:.1} dB under its neighbours");
}

#[test]
fn free_width_at_a_quarter_sounds_like_the_25_percent_duty() {
    let mut a = clean();
    set(&mut a, "duty", 1.0);
    let mut b = clean();
    set(&mut b, "duty", 4.0); // Free
    set(&mut b, "width", 0.25);
    let (x, y) = (play(&a, 57, 0.5), play(&b, 57, 0.5));
    let diff = x.iter().zip(&y).map(|(p, q)| (p - q).abs()).fold(0.0, f32::max);
    assert!(diff < 1e-3, "the two differ by {diff}");
}

#[test]
fn a_width_swept_by_an_lfo_does_not_click() {
    let mut s = clean();
    set(&mut s, "duty", 4.0);
    set(&mut s, "width", 0.5);
    s.parts[0].lfo[0].shape = LfoShape::Triangle;
    s.parts[0].lfo[0].rate = 3.0;
    s.parts[0].matrix[0] = Route { source: Source::Lfo1, dest: Dest::Macro(index("width") as u8), amount: 0.8 };
    let out = play(&s, 48, 1.5);
    let swept = max_step(&out[secs(0.05)..]);
    // a still pulse's own steepest edge
    let own = max_step(steady(&play(&clean(), 48, 1.0)));
    assert!(swept < 1.1 * own + 0.02, "swept max step {swept:.3}, a still pulse's {own:.3}");
}

#[test]
fn the_triangle_has_sixteen_stairs_and_a_triangles_third_harmonic() {
    let mut s = clean();
    wave(&mut s, "Triangle");
    let out = play(&s, 36, 1.5);
    let f = note_hz(36.0);
    // the middle of each stair across one cycle, a second in: halfway between the
    // jumps (the steepest steps)
    let cycle = (SR / f).ceil() as usize;
    let x = &out[secs(1.0)..secs(1.0) + 2 * cycle + 2];
    let d: Vec<f32> = x.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
    // above the ringing round each jump
    let floor = 0.4 * d.iter().cloned().fold(0.0, f32::max);
    let jumps: Vec<usize> = (1..d.len() - 1).filter(|&i| d[i] > floor && d[i] >= d[i - 1] && d[i] > d[i + 1]).collect();
    let mids: Vec<f32> = jumps.windows(2).filter(|j| j[1] - j[0] > 4).map(|j| x[(j[0] + j[1]) / 2 + 1]).collect();
    // each half of the cycle walks through all 16 levels, evenly spaced (the levels
    // down and up differ by a hair: the DC blocker tilts them a little)
    let spacing = (mids.iter().cloned().fold(f32::MIN, f32::max) - mids.iter().cloned().fold(f32::MAX, f32::min)) / 15.0;
    for falling in [true, false] {
        let mut best = 0;
        let mut run = 1;
        for w in mids.windows(2) {
            let d = if falling { w[0] - w[1] } else { w[1] - w[0] };
            run = if (0.7 * spacing..=1.3 * spacing).contains(&d) { run + 1 } else { 1 };
            best = best.max(run);
        }
        assert_eq!(best, 16, "falling {falling}: stair middles {mids:?}");
    }
    let x = steady(&out);
    let third = db(partial(x, 3.0 * f) / partial(x, f));
    assert!((third + 19.08).abs() <= 1.0, "the 3rd harmonic at {third:.2} dB (an ideal triangle's is -19.08)");
    // the stairs show at 32 f0 +- f0, far above an ideal triangle's 31st and 33rd
    for k in [31.0f32, 33.0] {
        let rel = db(partial(x, k * f) / partial(x, f));
        assert!(rel > -20.0 * k.log10() * 2.0 + 20.0, "harmonic {k}: {rel:.1} dB, no stair image");
    }
}

/// The normalized autocorrelation of `x` at `lag`.
fn autocorr(x: &[f32], lag: usize) -> f32 {
    let n = x.len() - lag;
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    let (mut num, mut a, mut b) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let (p, q) = (f64::from(x[i] - mean), f64::from(x[i + lag] - mean));
        num += p * q;
        a += p * p;
        b += q * q;
    }
    (num / (a * b).sqrt()) as f32
}

/// The spectral flatness (geometric over arithmetic mean of the power) from 100 Hz to
/// 15 kHz.
fn flatness(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let p: Vec<f64> = s[bin(100.0)..bin(15_000.0)].iter().map(|v| f64::from(v * v).max(1e-30)).collect();
    let geo = (p.iter().map(|v| v.ln()).sum::<f64>() / p.len() as f64).exp();
    let arith = p.iter().sum::<f64>() / p.len() as f64;
    (geo / arith) as f32
}

#[test]
fn short_noise_loops_every_93_clocks_and_long_noise_does_not() {
    let clock = 8.0 * note_hz(69.0) / SR; // clocks a sample
    let lag = 93.0 / clock;
    let noise = |mode: f32| {
        let mut s = clean();
        wave(&mut s, "Noise");
        set(&mut s, "noisemode", mode);
        play(&s, 69, 1.5)
    };
    let short = noise(1.0);
    let x = &short[secs(0.2)..secs(1.2)];
    let best = (100..3000).max_by(|&a, &b| autocorr(x, a).total_cmp(&autocorr(x, b))).unwrap();
    assert!((best as f32 - lag).abs() <= 1.0, "Short peaks at a lag of {best} samples, want {lag:.1}");
    let long = noise(0.0);
    let y = &long[secs(0.2)..secs(1.2)];
    let worst = ((2.0 / clock) as usize..(1000.0 / clock) as usize).step_by(3).map(|l| autocorr(y, l).abs()).fold(0.0, f32::max);
    assert!(worst < 0.1, "Long correlates {worst:.3} with itself");
    let (fs, fl) = (flatness(&x[..32_768]), flatness(&y[..32_768]));
    assert!(fs * 3.0 <= fl, "Short's flatness {fs:.3}, Long's {fl:.3}");
}

#[test]
fn every_noise_hit_is_the_same() {
    let mut s = clean();
    wave(&mut s, "Noise");
    let mut synth = Synth::new(SR, BLOCK);
    let second = secs(1.0) as u32;
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.3) as u32, 60), on(second, 60, 1.0)], 1.3);
    let n = secs(0.1);
    let (a, b) = (&out[..n], &out[second as usize..second as usize + n]);
    let diff = a.iter().zip(b).map(|(p, q)| (p - q).abs()).fold(0.0, f32::max);
    assert!(diff < 1e-6, "the hits differ by {diff}");
}

#[test]
fn sync_keeps_the_pitch_while_mod_pitch_brightens_it() {
    let f = 440.0;
    let tone = |mp: f32| {
        let mut s = clean();
        wave(&mut s, "Saw");
        set(&mut s, "sync", 1.0);
        set(&mut s, "modpitch", mp);
        play(&s, 69, 1.2)
    };
    let base = tone(0.0);
    let c0 = centroid(steady(&base));
    // whole octaves hide the fundamental (an octave-up saw), so the top is just under
    for mp in [0.0, 7.0, 11.0] {
        let out = tone(mp);
        let x = steady(&out);
        let c = cents(peak_in(x, 400.0, 480.0), f);
        assert!(c.abs() <= 2.0, "Mod pitch {mp}: {c:.2} ct");
        let (rel, at) = worst_inharmonic(x, f);
        assert!(rel <= -50.0, "Mod pitch {mp}: an inharmonic component at {at:.0} Hz, {rel:.1} dB");
    }
    let c11 = centroid(steady(&tone(11.0)));
    assert!(c11 >= 1.5 * c0, "the centroid went from {c0:.0} to {c11:.0} Hz");
}

#[test]
fn a_synced_wave_carries_no_offset_from_its_first_cycle() {
    // a synced wave ends each cycle part-way through its own: that would leave an
    // offset, which the amp envelope turns into a thump at every note
    for name in ["Saw", "Pulse", "Triangle"] {
        let mut s = clean();
        wave(&mut s, name);
        set(&mut s, "sync", 1.0);
        set(&mut s, "modpitch", 5.0);
        let out = play(&s, 57, 0.3);
        let period = (SR / note_hz(57.0)).round() as usize;
        // whole cycles of the note from the start, before the DC blocker could act
        let x = &out[DELAY..DELAY + 10 * period];
        let mean = x.iter().sum::<f32>() / x.len() as f32;
        assert!(mean.abs() < 0.01 * peak(x), "{name}: an offset of {mean:.4} (peak {:.3})", peak(x));
    }
}

#[test]
fn ring_makes_sum_and_difference_tones_and_drops_the_fundamental() {
    let (f1, f2) = (440.0, 440.0 * (7.0f32 / 12.0).exp2());
    let tone = |ring: f32| {
        let mut s = clean();
        wave(&mut s, "Triangle");
        set(&mut s, "ring", ring);
        set(&mut s, "modpitch", 7.0);
        play(&s, 69, 1.2)
    };
    let (dry, wet) = (tone(0.0), tone(1.0));
    let (x, y) = (steady(&dry), steady(&wet));
    let strongest = spectrum(y).0.iter().cloned().fold(0.0, f32::max);
    for want in [f2 + f1, f2 - f1] {
        let hz = peak_in(y, 0.95 * want, 1.05 * want);
        assert!((hz / want - 1.0).abs() < 0.01, "a component at {hz:.1} Hz, want {want:.1}");
        let rel = db(partial(y, hz) / strongest);
        assert!(rel > -20.0, "the {want:.0} Hz component is {rel:.1} dB down");
    }
    let drop = db(partial(x, f1)) - db(partial(y, f1));
    assert!(drop >= 20.0, "440 Hz dropped {drop:.1} dB");
}

#[test]
fn the_major_arpeggio_steps_every_20_ms_from_the_first_sample() {
    let mut s = clean();
    set(&mut s, "duty", 2.0);
    set(&mut s, "arp", 3.0); // Major
    set(&mut s, "arprate", 50.0);
    let out = play(&s, 60, 0.5);
    let block = secs(0.02);
    for (j, step) in [0.0f32, 4.0, 7.0, 0.0, 4.0, 7.0, 0.0].iter().enumerate() {
        let start = j * block + DELAY;
        let hz = crossing_hz(&out[start + 60..start + block - 60]);
        let c = cents(hz, note_hz(60.0 + step));
        assert!(c.abs() <= 10.0, "block {j}: {hz:.1} Hz, {c:.1} ct from note {}", 60.0 + step);
    }
}

#[test]
fn the_sweep_starts_an_octave_up_and_lands_on_the_note() {
    let mut s = clean();
    set(&mut s, "duty", 2.0);
    set(&mut s, "sweep", 12.0);
    set(&mut s, "sweeptime", 0.2);
    let out = play(&s, 60, 0.6);
    let early = crossing_hz(&out[secs(0.002) + DELAY..secs(0.008) + DELAY]);
    let semis = 12.0 * (early / note_hz(60.0)).log2();
    assert!((semis - 12.0).abs() <= 1.0, "at 5 ms the pitch is {semis:.2} semitones up");
    let late = crossing_hz(&out[secs(0.3)..secs(0.55)]);
    let c = cents(late, note_hz(60.0));
    assert!(c.abs() <= 3.0, "at 300 ms the pitch is {c:.2} ct off");
}

#[test]
fn four_bits_leave_at_most_16_values() {
    let mut s = pixel();
    wave(&mut s, "Saw");
    set(&mut s, "bits", 4.0);
    set(&mut s, "rate", 48_000.0);
    let out = play(&s, 57, 1.2);
    let mut v: Vec<u32> = out[secs(0.2)..].iter().map(|x| x.to_bits()).collect();
    v.sort_unstable();
    v.dedup();
    assert!(v.len() <= 16, "{} distinct values", v.len());
    assert!(v.len() >= 8, "only {} distinct values: the saw should use most of them", v.len());
}

#[test]
fn a_rate_of_4_khz_holds_each_value_for_12_samples() {
    let mut s = clean();
    wave(&mut s, "Saw");
    set(&mut s, "rate", 4000.0);
    let out = play(&s, 69, 1.0);
    let x = &out[secs(0.2)..];
    let mut runs = Vec::new();
    let mut n = 1;
    for w in x.windows(2) {
        if w[1] == w[0] {
            n += 1;
        } else {
            runs.push(n);
            n = 1;
        }
    }
    let inside = runs.iter().filter(|&&r| (11..=13).contains(&r)).count();
    assert!(inside as f32 >= 0.95 * runs.len() as f32, "{inside} of {} runs are 11 to 13 samples", runs.len());
}

#[test]
fn high_notes_stay_clean_with_the_crusher_off() {
    let f = note_hz(96.0);
    for (name, sync) in [("Pulse", 0.0), ("Triangle", 0.0), ("Saw", 1.0)] {
        let mut s = clean();
        wave(&mut s, name);
        set(&mut s, "sync", sync);
        let out = play(&s, 96, 1.2);
        let (rel, at) = worst_inharmonic(steady(&out), f);
        assert!(rel <= -50.0, "{name} (sync {sync}): an inharmonic component at {at:.0} Hz, {rel:.1} dB");
    }
}

#[test]
fn detune_adds_a_copy_that_many_cents_up() {
    let mut s = clean();
    set(&mut s, "duty", 2.0);
    set(&mut s, "detune", 50.0);
    let out = play(&s, 69, 1.8);
    let x = &out[secs(0.3)..secs(0.3) + 65_536];
    let up = 440.0 * (50.0f32 / 1200.0).exp2();
    let rel = db(partial(x, up) / partial(x, 440.0));
    assert!(rel.abs() <= 1.0, "the copy is {rel:.1} dB against the note");
}

#[test]
fn turning_detune_up_while_a_note_holds_does_not_click() {
    let mut s = clean();
    set(&mut s, "duty", 2.0);
    s.parts[0].lfo[0].shape = LfoShape::Triangle;
    s.parts[0].lfo[0].rate = 1.0;
    s.parts[0].matrix[0] = Route { source: Source::Lfo1, dest: Dest::Macro(index("detune") as u8), amount: 0.5 };
    let out = play(&s, 57, 1.5);
    let own = max_step(steady(&play(&clean(), 57, 1.0)));
    let swept = max_step(&out[secs(0.05)..]);
    assert!(swept < 1.1 * own + 0.02, "max step {swept:.3}, a still pulse's {own:.3}");
}

#[test]
fn fast_repeats_start_without_a_click() {
    let mut s = clean();
    s.parts[0].amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.01 };
    let mut events = Vec::new();
    for k in 0..16u32 {
        events.push(on(k * 2400, 60, 1.0));
        events.push(off(k * 2400 + 1800, 60));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.0);
    let own = max_step(&play(&s, 60, 0.5)[secs(0.02)..]);
    let rep = max_step(&out);
    assert!(rep < 1.1 * own + 0.02, "repeats step {rep:.3}, a held note {own:.3}");
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for name in ["Pulse", "Triangle", "Saw", "Noise"] {
        let mut s = pixel();
        wave(&mut s, name);
        let level = db(peak(&play(&s, 60, 0.6)));
        assert!((-12.0..=0.0).contains(&level), "{name}: {level:.1} dBFS");
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = pixel();
            s.parts[0].macros[i] = v;
            for note in [0u8, 127] {
                let out = play(&s, note, 0.3);
                assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "{} at {v}, note {note}", spec.id);
            }
        }
    }
}

#[test]
fn everything_at_full_stays_finite_and_under_full_scale() {
    for w in ["Pulse", "Triangle", "Saw", "Noise"] {
        let mut s = clean();
        wave(&mut s, w);
        set(&mut s, "ring", 1.0);
        set(&mut s, "sync", 1.0);
        set(&mut s, "modpitch", 24.0);
        set(&mut s, "sweep", 48.0);
        set(&mut s, "detune", 50.0);
        set(&mut s, "arp", 9.0);
        set(&mut s, "arprate", 60.0);
        let mut synth = Synth::new(SR, BLOCK);
        let events: Vec<_> = (0..8u8).map(|k| on(0, 60 + 7 * k, 1.0)).collect();
        let out = render(&mut synth, &s, &events, 0.8);
        assert!(out.iter().all(|x| x.is_finite()), "{w}");
        assert!(peak(&out) < 4.0, "{w}: peak {}", peak(&out));
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let mut s = pixel();
    set(&mut s, "detune", 12.0);
    set(&mut s, "arp", 4.0);
    assert_eq!(play(&s, 60, 0.4), play(&s, 60, 0.4));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let s = pixel();
    let mut synth = Synth::new(SR, BLOCK);
    let started = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 8.0);
    let tail = &out[secs(2.0)..];
    assert!(db(peak(tail)) < -80.0, "the tail at {:.1} dB", db(peak(tail)));
    assert!(started.elapsed().as_secs_f32() < 3.0, "8 s took {:?}", started.elapsed());
}




