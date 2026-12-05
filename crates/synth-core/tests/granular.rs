//! The Grain (granular) engine, heard from outside: lined-up grains play the note in
//! tune as a steady tone, grains start when Density and Scatter say, Position picks the
//! timbre, Spray and Jitter scatter the grains on purpose, no window clicks, the level
//! holds from sparse to dense, high notes don't alias, Synchronous mode makes a pitch of
//! its own with a formant that Formant moves, and every render repeats exactly.

mod common;
use common::*;
use synth_core::engines::granular::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn grain() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Granular;
    p.macros = EngineKind::Granular.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

/// Lined-up grains on Morph's sine: no spray, jitter or scatter, centred.
fn aligned() -> Settings {
    let mut s = grain();
    set(&mut s, "position", 0.0);
    set(&mut s, "spray", 0.0);
    set(&mut s, "jitter", 0.0);
    set(&mut s, "scatter", 0.0);
    set(&mut s, "spread", 0.0);
    set(&mut s, "size", 0.1);
    set(&mut s, "density", 40.0);
    s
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

fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (i, v) in s.iter().enumerate() {
        num += i as f32 * SR / n as f32 * v;
        den += v;
    }
    num / den
}

/// Where each grain begins: the first sample over 1 % of the peak after at least 50
/// under it (the DC blocker leaves a faint tail behind each grain).
fn onsets(x: &[f32]) -> Vec<usize> {
    let floor = 0.01 * peak(x);
    let mut out = Vec::new();
    let mut quiet = 50;
    for (i, v) in x.iter().enumerate() {
        if v.abs() > floor {
            if quiet >= 50 {
                out.push(i);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    out
}

/// The best normalized correlation of `a` and `b` over lags up to `lags` samples.
fn best_correlation(a: &[f32], b: &[f32], lags: usize) -> f32 {
    let n = a.len().min(b.len()) - 2 * lags;
    (0..=2 * lags)
        .map(|lag| {
            let (x, y) = (&a[lags..lags + n], &b[lag..lag + n]);
            let dot: f32 = x.iter().zip(y).map(|(p, q)| p * q).sum();
            let e = (x.iter().map(|p| p * p).sum::<f32>() * y.iter().map(|q| q * q).sum::<f32>()).sqrt();
            dot / e.max(1e-12)
        })
        .fold(f32::MIN, f32::max)
}

#[test]
fn lined_up_grains_play_the_note_in_tune() {
    for note in [45u8, 69, 93] {
        let out = play(&aligned(), note, 1.2);
        let want = note_hz(note as f32);
        let hz = peak_in(steady(&out), want * 0.95, want * 1.05);
        let cents = 1200.0 * (hz / want).log2();
        assert!(cents.abs() < 2.0, "note {note}: {hz:.3} Hz against {want:.3}, {cents:.2} ct");
    }
}

#[test]
fn lined_up_grains_make_a_steady_tone() {
    let out = play(&aligned(), 69, 1.4);
    let levels: Vec<f32> = out[secs(0.3)..secs(1.3)].chunks(secs(0.05)).map(|c| db(rms(c))).collect();
    let (lo, hi) = levels.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(hi - lo < 1.0, "the level moves {:.2} dB", hi - lo);
}

#[test]
fn grains_start_on_time_and_scatter_spreads_them() {
    let gaps = |scatter: f32| {
        let mut s = aligned();
        set(&mut s, "size", 0.005);
        set(&mut s, "density", 20.0);
        set(&mut s, "scatter", scatter);
        let out = play(&s, 69, 1.0);
        let o = onsets(&out);
        let gaps: Vec<f32> = o.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
        (o.len(), gaps)
    };
    let (count, even) = gaps(0.0);
    assert!((19..=21).contains(&count), "{count} grains in a second at Density 20");
    for g in &even {
        assert!((g - 2400.0).abs() <= 1.0, "grains {g} samples apart, not 2400");
    }
    let (_, loose) = gaps(1.0);
    let mean = loose.iter().sum::<f32>() / loose.len() as f32;
    let sd = (loose.iter().map(|g| (g - mean).powi(2)).sum::<f32>() / loose.len() as f32).sqrt();
    assert!(sd >= 0.2 * mean, "Scatter 1: spread {sd:.0} samples on a mean of {mean:.0}");
}

#[test]
fn position_picks_the_timbre() {
    let h2 = |position: f32| {
        let mut s = aligned();
        set(&mut s, "position", position);
        let out = play(&s, 45, 1.2);
        let x = steady(&out);
        let f = note_hz(45.0);
        db(partial(x, 2.0 * f) / partial(x, f))
    };
    let (sine, saw) = (h2(0.0), h2(1.0));
    assert!(sine <= -40.0, "Position 0: the 2nd harmonic at {sine:.1} dB");
    assert!((saw + 6.02).abs() <= 3.0, "Position 1: the 2nd harmonic at {saw:.1} dB, a saw's is -6.0");
}

#[test]
fn spray_makes_grains_differ() {
    let similarity = |spray: f32| {
        let mut s = aligned();
        set(&mut s, "source", 1.0); // Choir: the vowels change along it
        set(&mut s, "position", 0.5);
        set(&mut s, "size", 0.05);
        set(&mut s, "density", 5.0);
        set(&mut s, "spray", spray);
        let out = play(&s, 57, 2.2);
        let o = onsets(&out);
        let grain = |k: usize| &out[o[k]..o[k] + 2400];
        (1..8).map(|k| best_correlation(grain(k), grain(k + 1), 220)).fold(f32::MAX, f32::min)
    };
    let (none, full) = (similarity(0.0), similarity(1.0));
    assert!(none > 0.99, "Spray 0: neighbouring grains correlate {none:.3}");
    assert!(full < 0.8, "Spray 1: neighbouring grains still correlate {full:.3}");
}

#[test]
fn jitter_spreads_the_grains_pitch() {
    let mut s = aligned();
    set(&mut s, "size", 0.05);
    set(&mut s, "density", 5.0);
    set(&mut s, "jitter", 50.0);
    let out = play(&s, 69, 20.5);
    let o = onsets(&out);
    assert!(o.len() >= 100, "{} grains", o.len());
    let cents: Vec<f32> = o[..100].iter().map(|&i| 1200.0 * (crossing_hz(&out[i + 600..i + 1800]) / 440.0).log2()).collect();
    let mean = cents.iter().sum::<f32>() / cents.len() as f32;
    let sd = (cents.iter().map(|c| (c - mean).powi(2)).sum::<f32>() / cents.len() as f32).sqrt();
    assert!(mean.abs() <= 5.0, "the grains centre on {mean:.1} ct");
    assert!((20.0..=60.0).contains(&sd), "a spread of {sd:.1} ct");
}

#[test]
fn short_grains_never_click_on_any_window() {
    for window in 0..5 {
        let mut s = aligned();
        set(&mut s, "size", 0.005);
        set(&mut s, "density", 20.0);
        set(&mut s, "position", 0.3);
        set(&mut s, "window", window as f32);
        let out = play(&s, 57, 1.0);
        let step = max_step(&out);
        assert!(step < 0.1, "window {window}: a step of {step:.3}");
    }
}

#[test]
fn the_level_holds_from_sparse_to_dense() {
    let level = |density: f32, size: f32| {
        let mut s = grain();
        set(&mut s, "density", density);
        set(&mut s, "size", size);
        let out = play(&s, 60, 1.5);
        let x = &out[secs(0.5)..];
        assert!(peak(&out) < 1.0, "Density {density}, Size {size}: peak {}", peak(&out));
        db(rms(x))
    };
    let (sparse, dense) = (level(10.0, 0.05), level(200.0, 0.5));
    assert!((sparse - dense).abs() <= 6.0, "sparse {sparse:.1} dB, dense {dense:.1} dB");
}

#[test]
fn a_bright_source_does_not_alias_on_high_notes() {
    let mut s = aligned();
    set(&mut s, "source", 7.0); // Pulse
    let out = play(&s, 96, 1.2);
    let x = steady(&out);
    let f = note_hz(96.0);
    let below = band_peak(x, 40.0, f - 60.0);
    let rel = db(below / partial(x, f));
    assert!(rel <= -50.0, "the strongest component below f0 at {rel:.1} dB");
}

#[test]
fn synchronous_grains_make_the_notes_pitch() {
    let mut s = grain();
    set(&mut s, "mode", 1.0);
    set(&mut s, "source", 1.0); // Choir
    set(&mut s, "size", 0.006);
    set(&mut s, "spray", 0.0);
    set(&mut s, "spread", 0.0);
    let out = play(&s, 57, 1.2);
    let x = steady(&out);
    let f = note_hz(57.0);
    // the spectrum is a comb on the note's harmonics: nothing between them comes close
    let (spec, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let strongest = spec.iter().cloned().fold(0.0, f32::max);
    let between = spec
        .iter()
        .enumerate()
        .filter(|&(k, _)| hz(k) > 40.0 && (hz(k) - (hz(k) / f).round() * f).abs() > 20.0)
        .map(|(_, v)| *v)
        .fold(0.0, f32::max);
    assert!(db(between / strongest) < -40.0, "between the harmonics: {:.1} dB", db(between / strongest));
}

#[test]
fn synchronous_grains_hold_their_level_wherever_they_read() {
    // each grain is centred on one of the source's pulses, so no Position leaves the
    // grains reading between them
    let levels: Vec<f32> = [0.0, 0.13, 0.31, 0.5, 0.77]
        .iter()
        .map(|&position| {
            let mut s = grain();
            set(&mut s, "mode", 1.0);
            set(&mut s, "source", 1.0);
            set(&mut s, "size", 0.008);
            set(&mut s, "spray", 0.0);
            set(&mut s, "position", position);
            db(peak(steady(&play(&s, 64, 1.2))))
        })
        .collect();
    let (lo, hi) = levels.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    assert!(lo > -20.0 && hi - lo < 12.0, "peaks from {lo:.1} to {hi:.1} dBFS across Position");
}

#[test]
fn formant_moves_the_colour_but_not_the_pitch() {
    let measure = |formant: f32| {
        let mut s = grain();
        set(&mut s, "mode", 1.0);
        set(&mut s, "source", 1.0);
        set(&mut s, "size", 0.006);
        set(&mut s, "spray", 0.0);
        set(&mut s, "formant", formant);
        let out = play(&s, 48, 1.2);
        let x = steady(&out).to_vec();
        let f = note_hz(48.0);
        // the strongest harmonic, whichever it is, sits on the note's comb
        let top = peak_in(&x, 60.0, 4000.0);
        let off = (top / f - (top / f).round()).abs();
        (centroid(&x), off)
    };
    let ((low, off_low), (high, off_high)) = (measure(0.0), measure(12.0));
    assert!(high >= 1.5 * low, "Formant 0: centroid {low:.0} Hz; Formant +12: {high:.0} Hz");
    assert!(off_low < 0.02 && off_high < 0.02, "the peaks left the note's harmonics ({off_low:.3}, {off_high:.3})");
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for note in [36u8, 60, 84] {
        let p = db(peak(&play(&grain(), note, 1.0)));
        assert!((-12.0..0.0).contains(&p), "note {note}: peak {p:.1} dBFS");
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for m in INFO.macros {
        for v in [m.min, m.max] {
            for note in [24u8, 69, 108] {
                let mut s = grain();
                set(&mut s, m.id, v);
                let out = play(&s, note, 0.5);
                assert!(out.iter().all(|x| x.is_finite()), "{} = {v}, note {note}: not finite", m.id);
                assert!(peak(&out) < 1.0, "{} = {v}, note {note}: peak {}", m.id, peak(&out));
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = grain();
    let render2 = || {
        let mut synth = Synth::new(SR, BLOCK);
        render(&mut synth, &s, &[on(0, 60, 0.8), on(secs(0.1) as u32, 67, 0.7)], 0.8)
    };
    assert_eq!(render2(), render2());
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let s = grain();
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 8.0);
    let took = start.elapsed().as_secs_f32();
    let tail = db(peak(&out[secs(2.0)..]));
    assert!(tail < -80.0, "tail at {tail:.0} dB");
    assert!(took < 3.0, "8 s took {took:.2} s to render");
}


