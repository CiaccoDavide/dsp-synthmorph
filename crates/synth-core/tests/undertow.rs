//! The Undertow (pitched surf) engine, heard from outside: the surf sings the note at
//! the crest at any sample rate, waves come round every Wave period, the crest is bright
//! and the swell dark, Pitch sets how clearly it sings, the foam hisses high, the drag
//! sinks the pitch in the backwash, Start at begins a note mid-wave, Variance and Stagger
//! make waves and notes differ, a released note recedes without a click, and nothing
//! runs away.

mod common;
use common::*;
use synth_core::engines::undertow::{Undertow, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Instrument, Settings, Synth, VoiceCtx, MACROS};

fn surf() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Undertow;
    p.macros = EngineKind::Undertow.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// Regular waves: no variance, no stagger, from the swell.
fn regular(period: f32) -> Settings {
    let mut s = surf();
    for (id, v) in [("period", period), ("variance", 0.0), ("stagger", 0.0), ("start", 0.0)] {
        set(&mut s, id, v);
    }
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

/// The left channel at `sr`.
fn play_at(sr: f32, s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(sr, BLOCK);
    let total = (seconds * sr) as usize;
    let mut out = Vec::with_capacity(total);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut first = true;
    while out.len() < total {
        let n = BLOCK.min(total - out.len());
        let ev = [on(0, note, 1.0)];
        synth.process(if first { &ev } else { &[] }, &mut l[..n], &mut r[..n], s);
        first = false;
        out.extend_from_slice(&l[..n]);
    }
    out
}

/// The strongest partial between `lo` and `hi` Hz at `sr`, by parabolic interpolation.
fn peak_in(x: &[f32], sr: f32, lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / sr) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * sr / n as f32
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate() {
        num += k as f32 * v * v;
        den += v * v;
    }
    num / den * SR / n as f32
}

fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    (s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum::<f32>()).sqrt()
}

/// RMS in `frame`-second frames.
fn envelope(x: &[f32], frame: f32) -> Vec<f32> {
    x.chunks_exact(secs(frame)).map(rms).collect()
}

fn window(x: &[f32], from: f32, to: f32) -> &[f32] {
    &x[secs(from)..secs(to)]
}

/// The crest's time (s) in the first wave, for Steepness `steep` and Wave period `period`.
fn crest_at(steep: f32, period: f32) -> f32 {
    (0.35 + 0.4 * steep) * period
}

#[test]
fn the_surf_sings_the_note_at_the_crest_at_every_rate() {
    let mut s = regular(2.0);
    set(&mut s, "pitch", 0.98);
    let t = crest_at(0.5, 2.0);
    for sr in [44_100.0f32, 48_000.0, 96_000.0] {
        let out = play_at(sr, &s, 57, t + 0.2);
        let x = &out[((t - 0.1) * sr) as usize..((t + 0.1) * sr) as usize];
        let c = cents(peak_in(x, sr, 200.0, 240.0), 220.0);
        assert!(c.abs() < 5.0, "at {sr} Hz the crest sings {c:+.1} cents off");
    }
}

#[test]
fn one_wave_peaks_between_minus_12_and_0_dbfs() {
    let p = db(peak(&play(&regular(4.0), 57, 4.0)));
    assert!((-12.0..0.0).contains(&p), "peak {p:.1} dBFS");
}

#[test]
fn waves_come_round_every_wave_period() {
    let out = play(&regular(4.0), 57, 30.0);
    let env = envelope(&out, 0.02);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let e: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let ac = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| a * b).sum::<f32>();
    let lag = (150..250).max_by(|&a, &b| ac(a).total_cmp(&ac(b))).unwrap();
    let (a, b, c) = (ac(lag - 1), ac(lag), ac(lag + 1));
    let got = (lag as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * 0.02;
    assert!((got - 4.0).abs() < 0.04, "the waves come every {got:.3} s");
}

#[test]
fn the_crest_is_bright_and_the_swell_dark() {
    let mut s = regular(4.0);
    set(&mut s, "crest", 8000.0);
    set(&mut s, "swell", 300.0);
    let t = crest_at(0.5, 4.0);
    let out = play(&s, 57, t + 0.1);
    let (top, low) = (centroid(window(&out, t - 0.05, t + 0.05)), centroid(window(&out, 0.5 * t - 0.05, 0.5 * t + 0.05)));
    assert!(top >= 4.0 * low, "centroid {top:.0} Hz at the crest, {low:.0} Hz mid-swell");
}

/// How far (dB) the bin at `f` stands above the mean of its neighbours within a semitone
/// (leaving out the window's main lobe, ±4 bins),
/// from spectra averaged over 32768-sample chunks of `x` (1.5 Hz bins).
fn prominence(x: &[f32], f: f32) -> f32 {
    let (chunks, _) = x.as_chunks::<32_768>();
    let (s0, n) = spectrum(&chunks[0]);
    let mut avg = vec![0.0f32; s0.len()];
    for c in chunks {
        let (s, _) = spectrum(c);
        for (a, v) in avg.iter_mut().zip(s) {
            *a += v * v;
        }
    }
    let bin = |hz: f32| (hz * n as f32 / SR).round() as usize;
    let (lo, hi, k) = (bin(f * 0.944), bin(f * 1.059), bin(f));
    let top = avg[k - 1..=k + 1].iter().copied().fold(0.0, f32::max);
    let around: Vec<f32> = (lo..=hi).filter(|&i| i + 4 < k || i > k + 4).map(|i| avg[i]).collect();
    let mean = around.iter().sum::<f32>() / around.len() as f32;
    10.0 * (top / mean).log10()
}

#[test]
fn pitch_sets_how_clearly_the_surf_sings() {
    let t = crest_at(0.5, 4.0);
    let at = |p: f32| {
        let mut s = regular(4.0);
        set(&mut s, "pitch", p);
        let out = play(&s, 57, t + 0.6);
        prominence(window(&out, t - 0.6, t + 0.6), 220.0)
    };
    let (none, clear) = (at(0.0), at(0.98));
    assert!(none < 6.0, "Pitch 0: f0 stands {none:.1} dB above its neighbours");
    assert!(clear >= 20.0, "Pitch 0.98: f0 stands {clear:.1} dB above its neighbours");
}

#[test]
fn the_foam_hisses_high_after_the_crest() {
    let t = crest_at(0.5, 4.0);
    let high = |foam: f32| {
        let mut s = regular(4.0);
        set(&mut s, "foam", foam);
        // a darker crest, so the band above 4 kHz is the spray's
        set(&mut s, "crest", 2500.0);
        let out = play(&s, 57, t + 0.7);
        db(band(window(&out, t, t + 0.6), 4000.0, 20_000.0))
    };
    let gain = high(1.0) - high(0.0);
    assert!(gain >= 12.0, "Foam 1 adds {gain:.1} dB above 4 kHz");
}

#[test]
fn the_pitch_sinks_by_the_drag_in_the_backwash() {
    let mut s = regular(4.0);
    set(&mut s, "pitch", 0.98);
    set(&mut s, "drag", 50.0);
    set(&mut s, "backwash", 1.0);
    let f = note_hz(81.0);
    let t = crest_at(0.5, 4.0);
    let out = play(&s, 81, 3.5);
    let crest = peak_in(window(&out, t - 0.1, t + 0.1), SR, 0.9 * f, 1.1 * f);
    let wash = peak_in(window(&out, 3.0, 3.4), SR, 0.9 * f, 1.1 * f);
    let sink = cents(crest, wash);
    assert!((40.0..60.0).contains(&sink), "the backwash is {sink:.1} cents under the crest");
}

#[test]
fn start_at_the_crest_begins_loud() {
    let level = |start: f32| {
        let mut s = regular(4.0);
        set(&mut s, "start", start);
        db(rms(&play(&s, 57, 0.05)))
    };
    let gain = level(0.55) - level(0.0);
    assert!(gain >= 20.0, "starting at the crest is {gain:.1} dB louder");
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let n = a.len().min(b.len());
    let (ma, mb) = (a[..n].iter().sum::<f32>() / n as f32, b[..n].iter().sum::<f32>() / n as f32);
    let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for i in 0..n {
        ab += (a[i] - ma) * (b[i] - mb);
        aa += (a[i] - ma) * (a[i] - ma);
        bb += (b[i] - mb) * (b[i] - mb);
    }
    ab / (aa * bb).sqrt()
}

fn ctx(s: &Settings, key: u8) -> VoiceCtx {
    let mut macros = [0.0; MACROS];
    macros.copy_from_slice(&s.parts[0].macros);
    VoiceCtx { note: key as f32, key, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false }
}

#[test]
fn without_variance_every_wave_is_the_same_and_with_it_they_differ() {
    // the wave's shape, heard on the rush alone: a sharp comb's ring wanders in level
    // on its own, over longer than a frame
    let mut s = regular(2.0);
    set(&mut s, "pitch", 0.0);
    let out = play(&s, 57, 8.0);
    let env = envelope(&out, 0.05);
    let (a, b) = (&env[40..80], &env[80..120]);
    let c = correlation(a, b);
    assert!(c > 0.99, "Variance 0: two waves correlate {c:.3}");
    // Variance 1: ten wave lengths, read from the engine as each wave starts
    let mut s = regular(2.0);
    set(&mut s, "variance", 1.0);
    let cx = ctx(&s, 57);
    let mut e = Undertow::default();
    e.reset(SR, 32);
    e.start(0, &cx);
    let (mut l, mut r) = ([0.0; 32], [0.0; 32]);
    let mut lengths = vec![e.wave(0, 2.0).1];
    let mut last = e.wave(0, 2.0).0;
    while lengths.len() < 10 {
        e.render(0, &cx, &mut l, &mut r);
        let (phi, len) = e.wave(0, 2.0);
        if phi < last {
            lengths.push(len);
        }
        last = phi;
    }
    let mean = lengths.iter().sum::<f32>() / 10.0;
    let sd = (lengths.iter().map(|x| (x - mean) * (x - mean)).sum::<f32>() / 9.0).sqrt();
    assert!(sd >= 0.1 * 2.0, "Variance 1: wave lengths {lengths:?}, sd {sd:.3} s");
}

#[test]
fn stagger_sets_how_far_apart_the_notes_of_a_chord_break() {
    let phases = |stagger: f32, a: u8, b: u8| {
        let mut s = regular(4.0);
        set(&mut s, "stagger", stagger);
        let mut e = Undertow::default();
        e.reset(SR, 32);
        e.start(0, &ctx(&s, a));
        e.start(1, &ctx(&s, b));
        let (mut l, mut r) = ([0.0; 32], [0.0; 32]);
        for _ in 0..100 {
            e.render(0, &ctx(&s, a), &mut l, &mut r);
            e.render(1, &ctx(&s, b), &mut l, &mut r);
        }
        (e.wave(0, 4.0).0, e.wave(1, 4.0).0)
    };
    let (p, q) = phases(0.0, 60, 64);
    assert_eq!(p, q, "Stagger 0: the two notes are at phases {p} and {q}");
    let apart = (1..=10u8)
        .filter(|&k| {
            let (p, q) = phases(1.0, 60, 60 + k);
            let d = (p - q).rem_euclid(1.0);
            d.min(1.0 - d) >= 0.1
        })
        .count();
    assert!(apart >= 9, "Stagger 1: {apart} of 10 pairs break at least 0.1 period apart");
}

#[test]
fn a_released_note_recedes_without_a_click() {
    let mut s = regular(4.0);
    s.parts[0].amp.release = 2.0;
    let t = 0.5;
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(t) as u32, 57)], t + 2.5);
    let high = |a: f32| db(band(window(&out, a, a + 0.1), 3000.0, 20_000.0));
    let loudest = (0..3).map(|k| high(t + 0.1 * k as f32)).fold(-200.0, f32::max);
    let fall = loudest - high(t + 1.5);
    assert!(fall >= 30.0, "above 3 kHz the hiss falls {fall:.1} dB in 1.5 s");
    let across = max_step(window(&out, t - 0.005, t + 0.02));
    let after = max_step(window(&out, t + 0.1, t + 0.5));
    assert!(across < 1.5 * after, "steps of {across:.4} at the release, {after:.4} in the backwash");
    // the backwash ends, then the voice frees itself
    assert_eq!(synth.active_voices(0), 0, "the voice still plays 2.5 s after the release");
}

#[test]
fn steep_waves_break_without_clicks() {
    let mut s = regular(1.0);
    set(&mut s, "steep", 1.0);
    set(&mut s, "calm", 0.0);
    // the foam is crackle by design: here only the waves' own shape is listened to
    set(&mut s, "foam", 0.0);
    let out = play(&s, 57, 5.0);
    let crest = crest_at(1.0, 1.0);
    for k in 0..5 {
        let w = k as f32;
        let full = max_step(window(&out, w + crest - 0.05, w + crest));
        let crash = max_step(window(&out, w + crest + 0.001, w + 0.99));
        assert!(crash < 1.5 * full, "wave {k}: steps of {crash:.4} in the crash, {full:.4} at the crest");
        if k > 0 {
            let turn = max_step(window(&out, w - 0.01, w + 0.01));
            assert!(turn < 0.5 * full, "wave {k}: steps of {turn:.4} as the next wave starts, {full:.4} at the crest");
        }
    }
}

#[test]
fn every_voicing_and_note_stays_finite_and_below_0_dbfs() {
    for voicing in 0..4 {
        for group in 0..8u8 {
            let mut s = surf();
            set(&mut s, "voicing", voicing as f32);
            set(&mut s, "pitch", 1.0);
            set(&mut s, "variance", 1.0);
            set(&mut s, "period", 0.5);
            s.parts[0].level = 0.06;
            let events: Vec<_> = (0..16u8).map(|k| on(0, group * 16 + k, 1.0)).collect();
            let mut synth = Synth::new(SR, BLOCK);
            let out = render(&mut synth, &s, &events, 10.0);
            assert!(out.iter().all(|x| x.is_finite()), "voicing {voicing}, keys from {}: not finite", group * 16);
            assert!(peak(&out) < 1.0, "voicing {voicing}, keys from {}: peak {:.2}", group * 16, peak(&out));
        }
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for i in 0..INFO.macros.len() {
        for v in [0.0, 1.0] {
            let mut s = surf();
            s.parts[0].macros[i] = v;
            for note in [0u8, 60, 127] {
                let out = play(&s, note, 0.5);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {v}, note {note}", INFO.macros[i].id);
            }
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = surf();
    let events = [on(0, 57, 0.8), on(100, 60, 0.7), on(200, 64, 0.9), off(secs(1.5) as u32, 60)];
    let take = || render(&mut Synth::new(SR, BLOCK), &s, &events, 3.0);
    assert!(take() == take(), "two renders differ");
}

#[test]
fn a_long_silent_tail_stays_fast() {
    let s = regular(1.0);
    let mut synth = Synth::new(SR, BLOCK);
    let _ = render(&mut synth, &s, &[on(0, 57, 1.0), off(secs(0.2) as u32, 57)], 2.0);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &s, &[], 5.0);
    assert!(t.elapsed().as_secs_f32() < 1.0);
    assert!(db(peak(&out)) < -90.0);
}

