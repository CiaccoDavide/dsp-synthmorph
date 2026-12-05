//! The Lexi (talking chip) engine, heard from outside: a held vowel sits on the note's
//! pitch with its formants where the table puts them (and they don't follow the key),
//! Size scales them, words last their frames and Speed shortens them, the "s" is
//! noise, a plosive starts with a burst, Cycle counts through words (and starts again
//! after a pause), Key picks a word by key, the three End behaviours, Rate's band
//! limit, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::speech::INFO;
use synth_core::engines::speech_words::{words, FRAME_RATE, NAMES};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn lexi() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Speech;
    p.macros = EngineKind::Speech.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn word(name: &str) -> f32 {
    NAMES.iter().position(|n| *n == name).unwrap() as f32
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

/// A held "ah" on a clean internal rate.
fn held_ah() -> Settings {
    let mut s = lexi();
    set(&mut s, "word", word("Ah"));
    set(&mut s, "end", 0.0); // Hold
    set(&mut s, "intonation", 0.0);
    set(&mut s, "rate", 16_000.0);
    set(&mut s, "crunch", 16.0);
    set(&mut s, "hiss", 0.0);
    s
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The RMS in 5 ms windows, in dB under the loudest.
fn envelope(x: &[f32]) -> Vec<f32> {
    let w = secs(0.005);
    let r: Vec<f32> = x.chunks(w).map(rms).collect();
    let top = r.iter().cloned().fold(0.0, f32::max);
    r.iter().map(|v| db(v / top)).collect()
}

/// How long `x` stays above -40 dB of its loudest, in seconds.
fn duration(x: &[f32]) -> f32 {
    let e = envelope(x);
    let first = e.iter().position(|&v| v > -40.0).unwrap();
    let last = e.iter().rposition(|&v| v > -40.0).unwrap();
    (last + 1 - first) as f32 * 0.005
}

/// The spectral centroid and flatness between 1 and 7 kHz (an "s" has next to nothing
/// below that, so a wider band measures its quiet bottom, not its noisiness).
fn centroid_and_flatness(x: &[f32]) -> (f32, f32) {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let band = &s[bin(1000.0)..bin(7000.0)];
    let p: Vec<f64> = band.iter().map(|v| f64::from(v * v).max(1e-30)).collect();
    let (mut num, mut den) = (0.0f64, 0.0f64);
    for (i, v) in p.iter().enumerate() {
        num += (bin(1000.0) + i) as f64 * f64::from(SR) / n as f64 * v;
        den += v;
    }
    let geo = (p.iter().map(|v| v.ln()).sum::<f64>() / p.len() as f64).exp();
    ((num / den) as f32, (geo / (den / p.len() as f64)) as f32)
}

/// The best normalized correlation of `a` and `b` over lags of ±`lag` samples.
fn correlation(a: &[f32], b: &[f32], lag: usize) -> f32 {
    let n = a.len().min(b.len()) - 2 * lag;
    (0..=2 * lag)
        .map(|d| {
            let (x, y) = (&a[lag..lag + n], &b[d..d + n]);
            let num: f64 = x.iter().zip(y).map(|(p, q)| f64::from(p * q)).sum();
            let den = (x.iter().map(|p| f64::from(p * p)).sum::<f64>() * y.iter().map(|q| f64::from(q * q)).sum::<f64>()).sqrt();
            (num / den.max(1e-30)) as f32
        })
        .fold(f32::MIN, f32::max)
}

#[test]
fn a_held_ah_sits_on_the_notes_pitch() {
    let out = play(&held_ah(), 57, 1.2);
    let hz = peak_in(&out[secs(0.2)..secs(0.2) + 32_768], 200.0, 240.0);
    let cents = 1200.0 * (hz / 220.0).log2();
    assert!(cents.abs() <= 2.0, "{hz:.3} Hz, {cents:.2} ct");
}

#[test]
fn a_held_sound_follows_the_pitch_bend() {
    // End Hold: the frame and its steps stop moving, the pitch must still follow
    let mut s = held_ah();
    s.parts[0].bend_range = 12.0;
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 57, 1.0), synth_core::Event::new(secs(1.5) as u32, synth_core::Msg::PitchBend { channel: 0, value: 1.0 })];
    let out = render(&mut synth, &s, &events, 3.0);
    let hz = peak_in(&out[secs(2.2)..secs(2.2) + 32_768], 400.0, 480.0);
    let cents = 1200.0 * (hz / 440.0).log2();
    assert!(cents.abs() <= 5.0, "bent up an octave: {hz:.2} Hz");
}

#[test]
fn the_formants_are_the_tables_and_dont_follow_the_key() {
    let mut s = held_ah();
    set(&mut s, "source", 1.0); // Pulse: a flat buzz, so the envelope is the filter's
    for note in [48u8, 57, 60] {
        let out = play(&s, note, 1.0);
        let x = &out[secs(0.4)..secs(0.4) + 16_384];
        for want in [730.0f32, 1090.0] {
            let got = formant_near(x, want);
            assert!((got / want - 1.0).abs() <= 0.1, "note {note}: a formant at {got:.0} Hz, want {want}");
        }
    }
}

#[test]
fn size_scales_the_formants() {
    let at = |size: f32| {
        let mut s = held_ah();
        set(&mut s, "source", 1.0);
        set(&mut s, "size", size);
        let out = play(&s, 48, 1.0);
        let x = out[secs(0.4)..secs(0.4) + 16_384].to_vec();
        [730.0f32, 1090.0].map(|f| formant_near(&x, f * size))
    };
    let (a, b) = (at(1.0), at(1.2));
    for i in 0..2 {
        let ratio = b[i] / a[i];
        assert!((ratio - 1.2).abs() <= 0.04 * 1.2, "F{} moved by {ratio:.3}", i + 1);
    }
}

#[test]
fn a_word_lasts_its_frames_and_speed_shortens_it() {
    let frames = words().frames[word("Two") as usize].len() as f32;
    for speed in [1.0f32, 2.0] {
        let mut s = lexi();
        set(&mut s, "word", word("Two"));
        set(&mut s, "end", 1.0); // Silence
        set(&mut s, "speed", speed);
        let out = play(&s, 57, 1.5);
        let want = frames / FRAME_RATE / speed;
        let got = duration(&out);
        assert!((got - want).abs() <= 1.0 / FRAME_RATE, "Speed {speed}: {got:.3} s, want {want:.3}");
    }
}

#[test]
fn the_s_of_yes_is_noise() {
    let mut s = lexi();
    set(&mut s, "word", word("Yes"));
    set(&mut s, "end", 1.0);
    set(&mut s, "rate", 16_000.0);
    set(&mut s, "crunch", 16.0);
    let out = play(&s, 50, 0.6);
    // frames 3..8 are the vowel, 10..14 the "s"
    let (vc, vf) = centroid_and_flatness(&out[secs(0.08)..secs(0.08) + 4096]);
    let (sc, sf) = centroid_and_flatness(&out[secs(0.255)..secs(0.255) + 4096]);
    assert!(sc > 3000.0, "the s's centroid is {sc:.0} Hz");
    assert!(sf >= 5.0 * vf, "flatness: s {sf:.3}, vowel {vf:.3} (centroid {vc:.0} Hz)");
}

#[test]
fn a_plosive_starts_with_a_burst() {
    let mut s = lexi();
    set(&mut s, "word", word("Two"));
    set(&mut s, "crunch", 16.0);
    let out = play(&s, 57, 0.3);
    // the "t" (frame 0) against the breath after it (frame 1)
    let burst = peak(&out[..secs(0.01)]);
    let breath = peak(&out[secs(0.03)..secs(0.045)]);
    assert!(db(burst / breath) >= 6.0, "burst {:.1} dB over the breath", db(burst / breath));
}

/// Eight detached notes, half a second apart, in Mono.
fn eight(s: &Settings, notes: &[u8; 8], gap_after: Option<usize>) -> (Vec<f32>, Vec<usize>) {
    let mut events = Vec::new();
    let mut starts = Vec::new();
    let mut t = 0usize;
    for (k, &n) in notes.iter().enumerate() {
        starts.push(t);
        events.push(on(t as u32, n, 1.0));
        events.push(off((t + secs(0.4)) as u32, n));
        t += secs(0.5);
        if gap_after == Some(k) {
            t += secs(2.5);
        }
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, s, &events, t as f32 / SR + 0.1);
    (out, starts)
}

fn fixed(name: &str, note: u8) -> Vec<f32> {
    let mut s = lexi();
    s.parts[0].mode = PlayMode::Mono;
    set(&mut s, "word", word(name));
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, note, 1.0), off(secs(0.4) as u32, note)], 0.4)
}

#[test]
fn cycle_counts_through_four_words_and_starts_again_after_a_pause() {
    let mut s = lexi();
    s.parts[0].mode = PlayMode::Mono;
    set(&mut s, "mode", 1.0); // Cycle
    set(&mut s, "word", word("One"));
    set(&mut s, "count", 4.0);
    let notes = [60u8, 62, 64, 67, 60, 62, 64, 67];
    // a 2.5 s pause after the third note: the fourth is "one" again
    let (out, starts) = eight(&s, &notes, Some(2));
    let spoken = ["One", "Two", "Three", "One", "Two", "Three", "Four", "One"];
    for (k, (&t, name)) in starts.iter().zip(spoken).enumerate() {
        let want = fixed(name, notes[k]);
        let c = correlation(&out[t..t + secs(0.35)], &want[..secs(0.35)], 16);
        assert!(c > 0.95, "note {k} should say {name}: correlation {c:.3}");
    }
}

#[test]
fn key_mode_picks_the_word_by_the_keys_place_in_the_octave() {
    let mut s = lexi();
    s.parts[0].mode = PlayMode::Mono;
    set(&mut s, "mode", 2.0); // Key
    for key in [62u8, 74] {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, key, 1.0), off(secs(0.4) as u32, key)], 0.4);
        let c = correlation(&out[..secs(0.35)], &fixed("One", key)[..secs(0.35)], 16);
        assert!(c > 0.95, "key {key} should say One: correlation {c:.3}");
    }
}

#[test]
fn silence_ends_in_zeros_loop_comes_back_and_hold_holds() {
    let name = "No";
    let len = words().frames[word(name) as usize].len() as f32 / FRAME_RATE;
    let run = |end: f32| {
        let mut s = lexi();
        set(&mut s, "word", word(name));
        set(&mut s, "end", end);
        play(&s, 57, len + 2.4)
    };
    let silent = run(1.0);
    let after = secs(len + 2.0 / FRAME_RATE);
    assert!(silent[after..].iter().all(|&v| v == 0.0), "Silence leaves sound after the word");
    let looped = run(2.0);
    let again = rms(&looped[secs(len + 1.0 / FRAME_RATE)..secs(len + 4.0 / FRAME_RATE)]);
    assert!(db(again / rms(&looped[..secs(len)])) > -15.0, "Loop doesn't come back: {:.1} dB", db(again / rms(&looped[..secs(len)])));
    let held = run(0.0);
    let windows: Vec<f32> = (0..10).map(|k| rms(&held[secs(len + 0.1 + 0.2 * k as f32)..secs(len + 0.3 + 0.2 * k as f32)])).collect();
    let (lo, hi) = (windows.iter().cloned().fold(f32::MAX, f32::min), windows.iter().cloned().fold(0.0, f32::max));
    assert!(db(hi / lo) <= 3.0, "Hold wanders {:.1} dB", db(hi / lo));
}

#[test]
fn an_impulse_buzz_carries_no_offset() {
    let mut s = held_ah();
    set(&mut s, "source", 1.0); // Pulse: a train of impulses has a mean
    let out = play(&s, 45, 1.5);
    let x = &out[secs(0.5)..secs(1.5)];
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    assert!(mean.abs() < 0.01 * peak(x), "an offset of {mean:.4} (peak {:.3})", peak(x));
}

#[test]
fn rate_8000_keeps_the_sound_under_4_khz() {
    let mut s = held_ah();
    set(&mut s, "rate", 8000.0);
    let out = play(&s, 57, 1.2);
    let (spec, n) = spectrum(&out[secs(0.3)..secs(0.3) + 32_768]);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let energy = |lo: usize, hi: usize| spec[lo..hi].iter().map(|v| v * v).sum::<f32>();
    let (low, high) = (energy(1, bin(4000.0)), energy(bin(4500.0), spec.len()));
    assert!(db((high / low).sqrt()) <= -40.0, "above 4.5 kHz: {:.1} dB", db((high / low).sqrt()));
}

#[test]
fn lower_crunch_is_rougher() {
    let noise = |bits: f32| {
        let mut s = held_ah();
        set(&mut s, "crunch", bits);
        let out = play(&s, 57, 1.0);
        out[secs(0.3)..secs(0.3) + 32_768].to_vec()
    };
    let (clean, rough) = (noise(16.0), noise(4.0));
    let diff: Vec<f32> = clean.iter().zip(&rough).map(|(a, b)| a - b).collect();
    assert!(db(rms(&diff) / rms(&clean)) > -20.0, "Crunch 4 is only {:.1} dB off", db(rms(&diff) / rms(&clean)));
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for name in ["Hello", "Ah", "Yes", "Synth"] {
        let mut s = lexi();
        set(&mut s, "word", word(name));
        let level = db(peak(&play(&s, 57, 0.8)));
        assert!((-12.0..=0.0).contains(&level), "{name}: {level:.1} dBFS");
    }
}

#[test]
fn every_macro_at_each_end_on_every_word_stays_finite_and_under_full_scale() {
    for (w, name) in NAMES.iter().enumerate() {
        for (i, spec) in INFO.macros.iter().enumerate() {
            for v in [0.0, 1.0] {
                let mut s = lexi();
                set(&mut s, "word", w as f32);
                s.parts[0].macros[i] = v;
                let out = play(&s, 60, 0.5);
                assert!(out.iter().all(|x| x.is_finite() && x.abs() < 1.0), "{name} with {} at {v}", spec.id);
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = lexi();
    assert_eq!(play(&s, 60, 0.5), play(&s, 60, 0.5));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let s = lexi();
    let mut synth = Synth::new(SR, BLOCK);
    let started = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 8.0);
    assert!(db(peak(&out[secs(1.0)..])) < -80.0, "tail at {:.1} dB", db(peak(&out[secs(1.0)..])));
    assert!(started.elapsed().as_secs_f32() < 3.0, "8 s took {:?}", started.elapsed());
    let _ = note_hz(60.0);
}

