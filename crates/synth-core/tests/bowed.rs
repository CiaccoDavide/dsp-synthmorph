//! The Bow (bowed waveguide string) engine, heard from outside: it plays in tune, the
//! bow drives the sawtooth-like Helmholtz motion with the bow point's missing harmonics,
//! Pressure brightens and Speed louders, the bow rises over Bow-in and the string rings
//! for Ring once it lifts, the bodies colour without retuning, the open strings answer
//! the notes they share, a legato step slides without a click, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::bowed::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn bow() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Bowed;
    p.macros = EngineKind::Bowed.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 3.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn play(s: &Settings, note: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, velocity)], seconds)
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// A steady stretch of a held note: 0.6 s in, about a third of a second long.
fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.6)..secs(0.6) + 16_384]
}

/// The bare string: no body, no open strings, no rosin noise.
fn bare() -> Settings {
    let mut s = bow();
    set(&mut s, "bodymix", 0.0);
    set(&mut s, "sympathy", 0.0);
    set(&mut s, "rosin", 0.0);
    s
}

/// The level of `x` in 10 ms frames.
fn frames(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.01)).map(rms).collect()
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

/// The energy between `lo` and `hi` Hz, in dB.
fn band_db(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    db(s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum::<f32>().sqrt())
}

#[test]
fn the_violin_and_the_bass_play_in_tune() {
    for (body, note) in [(0.0, 69u8), (3.0, 28)] {
        let mut s = bow();
        set(&mut s, "body", body);
        // a long window: 3 cents of 41 Hz is a fifth of a bin of 16k samples. The pitch
        // is read from the strongest of the first four harmonics (a periodic note has
        // them all at k x f): under the bass body's lowest resonance the fundamental
        // itself is weak, as on a real double bass
        let out = play(&s, note, 0.8, 1.6);
        let f = note_hz(note as f32);
        let w = &out[secs(0.8)..secs(0.8) + 32_768];
        let k = (1..=4).max_by(|&a, &b| partial(w, a as f32 * f).total_cmp(&partial(w, b as f32 * f))).unwrap() as f32;
        let got = peak_in(w, (k - 0.1) * f, (k + 0.1) * f) / k;
        let c = cents(got, f);
        assert!(c.abs() < 3.0, "body {body}, note {note}: {got:.2} Hz is {c:+.1} cents off");
    }
}

#[test]
fn the_bowed_string_has_a_sawtooth_spectrum() {
    let out = play(&bare(), 57, 0.8, 1.2);
    let f = note_hz(57.0);
    let h1 = db(partial(steady(&out), f));
    for n in 2..=6 {
        let rel = db(partial(steady(&out), n as f32 * f)) - h1;
        let want = -20.0 * (n as f32).log10();
        assert!((rel - want).abs() < 4.0, "harmonic {n} at {rel:.1} dB, a sawtooth has {want:.1}");
    }
}

#[test]
fn the_bow_point_takes_out_its_harmonics() {
    let mut s = bare();
    set(&mut s, "position", 0.25);
    let out = play(&s, 69, 0.8, 1.2);
    let f = note_hz(69.0);
    let h: Vec<f32> = (1..=9).map(|k| db(partial(steady(&out), k as f32 * f))).collect();
    for n in [4usize, 8] {
        let dip = h[n - 2].max(h[n]) - h[n - 1];
        assert!(dip >= 15.0, "harmonic {n} only {dip:.1} dB under its neighbours: {h:.0?}");
    }
}

#[test]
fn pressure_brightens_the_tone() {
    let c: Vec<f32> = [0.2, 0.5, 0.8]
        .iter()
        .map(|&p| {
            let mut s = bare();
            set(&mut s, "pressure", p);
            centroid(steady(&play(&s, 69, 0.8, 1.2)))
        })
        .collect();
    assert!(c[1] > 1.1 * c[0] && c[2] > 1.1 * c[1], "centroids at Pressure 0.2, 0.5, 0.8: {c:.0?} Hz");
}

#[test]
fn a_faster_bow_plays_louder() {
    let level = |speed: f32| {
        let mut s = bow();
        set(&mut s, "speed", speed);
        db(rms(steady(&play(&s, 62, 0.8, 1.2))))
    };
    let (slow, fast) = (level(0.3), level(0.9));
    assert!(fast > slow + 6.0, "Speed 0.3 at {slow:.1} dB, 0.9 at {fast:.1} dB");
}

#[test]
fn the_bow_gets_up_to_speed_over_bow_in() {
    let mut s = bow();
    set(&mut s, "bowin", 0.3);
    set(&mut s, "bite", 0.0);
    let out = play(&s, 62, 0.8, 2.0);
    let f = frames(&out);
    let full = f[120..180].iter().sum::<f32>() / 60.0;
    let reach = f.iter().position(|&v| v > full * 0.708).unwrap() as f32 * 0.01;
    assert!((0.15..=0.6).contains(&reach), "-3 dB after {reach:.2} s");
}

#[test]
fn the_string_rings_for_ring_once_the_bow_lifts() {
    for ring in [0.5, 1.5] {
        let mut s = bow();
        set(&mut s, "lift", 0.05);
        set(&mut s, "ring", ring);
        set(&mut s, "sympathy", 0.0);
        // the part's release is long: only the string ends the note
        s.parts[0].amp.release = 20.0;
        let mut synth = Synth::new(SR, BLOCK);
        let up = secs(1.0);
        let out = render(&mut synth, &s, &[on(0, 69, 0.8), off(up as u32, 69)], 1.0 + 2.0 * ring + 0.5);
        // the note's own level (its fundamental), in 85 ms windows every 20 ms
        let hz = note_hz(69.0);
        let level = |at: usize| db(partial(&out[at..at + 4096], hz));
        let start = level(up - 4096);
        // (timed from key-up to the middle of the first window 60 dB down)
        let t = (0..).map(|k| up + k * secs(0.02)).take_while(|&at| at + 4096 < out.len()).position(|at| level(at) < start - 60.0).expect("the string never falls 60 dB") as f32 * 0.02
            + 2048.0 / SR; // each window's middle
        let want = 0.05 + ring;
        assert!((t - want).abs() < 0.2 * want, "Ring {ring}: -60 dB after {t:.2} s, want {want:.2} s");
    }
}

#[test]
fn the_cello_body_is_darker_than_the_violin() {
    let bands = |body: f32| {
        let mut s = bow();
        set(&mut s, "body", body);
        set(&mut s, "sympathy", 0.0);
        let out = play(&s, 55, 0.8, 1.2);
        (band_db(steady(&out), 40.0, 300.0), band_db(steady(&out), 2000.0, 10_000.0))
    };
    let (violin, cello) = (bands(0.0), bands(2.0));
    assert!(cello.0 > violin.0 + 3.0, "below 300 Hz: violin {:.1} dB, cello {:.1} dB", violin.0, cello.0);
    assert!(violin.1 > cello.1, "above 2 kHz: violin {:.1} dB, cello {:.1} dB", violin.1, cello.1);
    // and the body never retunes the note
    for body in [0.0, 1.0, 2.0, 3.0] {
        let mut s = bow();
        set(&mut s, "body", body);
        let out = play(&s, 62, 0.8, 1.2);
        let f = note_hz(62.0);
        let c = cents(peak_in(steady(&out), 0.9 * f, 1.1 * f), f);
        assert!(c.abs() < 3.0, "body {body}: {c:+.1} cents");
    }
}

#[test]
fn open_strings_answer_the_notes_they_share() {
    // A4 is the violin's open A string; A#4 is no open string's note
    let tail = |note: u8, sympathy: f32| {
        let mut s = bow();
        set(&mut s, "sympathy", sympathy);
        set(&mut s, "ring", 0.1);
        set(&mut s, "lift", 0.02);
        s.parts[0].amp.release = 20.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, note, 0.8), off(secs(1.0) as u32, note)], 2.0);
        db(rms(&out[secs(1.5)..secs(1.8)]))
    };
    let (shared, other, dry) = (tail(69, 1.0), tail(70, 1.0), tail(69, 0.0));
    assert!(shared > other + 15.0, "0.5 s after the bow lifts: A4 at {shared:.0} dB, A#4 at {other:.0} dB");
    assert!(shared > dry + 20.0, "A4 with Sympathy 1 at {shared:.0} dB, without at {dry:.0} dB");
}

#[test]
fn a_hard_note_bites() {
    let attack = |bite: f32| {
        let mut s = bow();
        set(&mut s, "bite", bite);
        set(&mut s, "bowin", 0.01);
        db(rms(&play(&s, 62, 1.0, 0.1)[..secs(0.04)]))
    };
    let (soft, hard) = (attack(0.0), attack(1.0));
    assert!(hard > soft + 3.0, "the first 40 ms: Bite 0 at {soft:.1} dB, Bite 1 at {hard:.1} dB");
}

#[test]
fn a_legato_step_slides_without_a_click() {
    let mut s = bow();
    s.parts[0].mode = PlayMode::Legato;
    let mut synth = Synth::new(SR, BLOCK);
    let t = secs(1.0);
    let out = render(&mut synth, &s, &[on(0, 64, 0.8), on(t as u32, 66, 0.8), off(t as u32 + 100, 64)], 1.8);
    let before = max_step(&out[secs(0.7)..t]);
    let across = max_step(&out[t - 256..t + secs(0.06)]);
    assert!(across < 1.5 * before, "steps of {across:.3} across the change, {before:.3} before");
    let f = note_hz(66.0);
    let got = peak_in(&out[t + secs(0.06)..t + secs(0.06) + 16_384], 0.9 * f, 1.1 * f);
    let c = cents(got, f);
    assert!(c.abs() < 5.0, "after the step {got:.1} Hz, {c:+.1} cents off");
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for (body, note) in [(0.0, 69u8), (1.0, 62), (2.0, 48), (3.0, 36)] {
        let mut s = bow();
        set(&mut s, "body", body);
        let pk = db(peak(&play(&s, note, 1.0, 1.2)));
        assert!((-12.0..=0.0).contains(&pk), "body {body}, note {note}: peak {pk:.1} dBFS");
    }
}

#[test]
fn every_body_stays_finite_and_centred_bowed_its_hardest() {
    for body in [0.0, 1.0, 2.0, 3.0] {
        for position in [0.02, 0.3] {
            for note in [28u8, 40, 52, 64, 76, 88, 96] {
                let mut s = bow();
                set(&mut s, "body", body);
                for id in ["pressure", "speed", "rosin"] {
                    set(&mut s, id, 1.0);
                }
                set(&mut s, "position", position);
                let out = play(&s, note, 1.0, 10.0);
                let at = format!("body {body}, position {position}, note {note}");
                assert!(out.iter().all(|v| v.is_finite()), "{at}: not finite");
                let pk = peak(&out);
                assert!(pk < 1.0, "{at}: peak {pk}");
                let last = &out[secs(9.0)..];
                let mean = last.iter().sum::<f32>() / last.len() as f32;
                assert!(db(mean.abs()) < -40.0, "{at}: DC {mean}");
            }
        }
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for m in INFO.macros {
        for v in [m.min, m.max] {
            for note in [28u8, 69, 100] {
                let mut s = bow();
                set(&mut s, m.id, v);
                let out = play(&s, note, 1.0, 1.0);
                assert!(out.iter().all(|x| x.is_finite()), "{} = {v}, note {note}: not finite", m.id);
                assert!(peak(&out) < 1.0, "{} = {v}, note {note}: peak {}", m.id, peak(&out));
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = bow();
    assert_eq!(play(&s, 60, 0.8, 0.5), play(&s, 60, 0.8, 0.5));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    let mut s = bow();
    s.parts[0].amp.release = 3.0;
    let mut synth = Synth::new(SR, BLOCK);
    let start = std::time::Instant::now();
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 12.0);
    let took = start.elapsed().as_secs_f32();
    let tail = db(peak(&out[secs(8.0)..]));
    assert!(tail < -80.0, "tail at {tail:.0} dB");
    assert!(took < 4.0, "12 s took {took:.2} s to render");
}
