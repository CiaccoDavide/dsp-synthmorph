//! The Breath (blown waveguide) engine, heard from outside: each model plays in tune with
//! its own harmonic family (the clarinet's and the stopped pan pipe's odd harmonics), a
//! too-soft breath only gives air, Overblow jumps a register, the breath envelope rises
//! and falls in its set times, Air and Tongue add noise where they should, a legato step
//! slides without a click, and nothing runs away at any setting.

mod common;
use common::*;
use synth_core::engines::wind::INFO;
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn breath() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Wind;
    p.macros = EngineKind::Wind.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.5 };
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

/// A steady stretch of a held note: 0.5 s in, about a third of a second long.
fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.5)..secs(0.5) + 16_384]
}

/// The level of `x` in 10 ms frames.
fn frames(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.01)).map(rms).collect()
}

/// The mean spectral level between `lo` and `hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let b = &s[bin(lo)..=bin(hi)];
    (b.iter().map(|v| v * v).sum::<f32>() / b.len() as f32).sqrt()
}

const MODEL_NAMES: [&str; 3] = ["flute", "clarinet", "pan pipe"];

#[test]
fn each_model_plays_in_tune() {
    for (model, note) in [(0.0, 72u8), (1.0, 50), (2.0, 67)] {
        let mut s = breath();
        set(&mut s, "model", model);
        let out = play(&s, note, 0.8, 1.0);
        let f = note_hz(note as f32);
        let got = peak_in(steady(&out), 0.9 * f, 1.1 * f);
        let c = cents(got, f);
        assert!(c.abs() < 5.0, "{} note {note}: {got:.2} Hz is {c:+.1} cents off", MODEL_NAMES[model as usize]);
    }
}

#[test]
fn the_clarinet_and_the_pan_pipe_play_odd_harmonics() {
    for (model, note) in [(1.0, 50u8), (2.0, 60)] {
        let mut s = breath();
        set(&mut s, "model", model);
        set(&mut s, "air", 0.0);
        let out = play(&s, note, 0.8, 1.0);
        let f = note_hz(note as f32);
        let h: Vec<f32> = (1..=3).map(|k| db(partial(steady(&out), k as f32 * f))).collect();
        let name = MODEL_NAMES[model as usize];
        assert!(h[1] < h[0] - 15.0 && h[1] < h[2] - 15.0, "{name}: h1 {:.0}, h2 {:.0}, h3 {:.0} dB", h[0], h[1], h[2]);
    }
}

#[test]
fn the_flute_has_a_strong_second_harmonic() {
    let mut s = breath();
    set(&mut s, "air", 0.0);
    let out = play(&s, 72, 0.8, 1.0);
    let f = note_hz(72.0);
    let (h1, h2) = (db(partial(steady(&out), f)), db(partial(steady(&out), 2.0 * f)));
    assert!(h2 > h1 - 20.0, "h1 {h1:.0} dB, h2 {h2:.0} dB");
}

#[test]
fn too_little_breath_gives_almost_no_tone() {
    for model in [0.0, 1.0, 2.0] {
        let level = |b: f32| {
            let mut s = breath();
            set(&mut s, "model", model);
            set(&mut s, "breath", b);
            set(&mut s, "air", 0.0);
            set(&mut s, "tongue", 0.0);
            db(rms(steady(&play(&s, 60, 0.8, 1.0))))
        };
        let (soft, normal) = (level(0.05), level(0.6));
        assert!(soft < normal - 40.0, "{}: Breath 0.05 at {soft:.0} dB, 0.6 at {normal:.0} dB", MODEL_NAMES[model as usize]);
    }
}

#[test]
fn overblowing_jumps_a_register() {
    // the flute's octave, the clarinet's twelfth, the stopped pipe's third harmonic
    for (model, k) in [(0.0, 2.0), (1.0, 3.0), (2.0, 3.0)] {
        for note in [55u8, 67] {
            let mut s = breath();
            set(&mut s, "model", model);
            set(&mut s, "overblow", 1.0);
            let out = play(&s, note, 0.8, 1.0);
            let f = note_hz(note as f32);
            let top = peak_in(steady(&out), 0.4 * f, 4.0 * f);
            let c = cents(top, k * f);
            assert!(c.abs() < 15.0, "{} note {note}: the strongest partial {top:.1} Hz is {c:+.0} cents from {k} x f", MODEL_NAMES[model as usize]);
        }
    }
}

#[test]
fn the_breath_rises_over_blow_in() {
    for model in [0.0, 1.0, 2.0] {
        let mut s = breath();
        set(&mut s, "model", model);
        set(&mut s, "blowin", 0.1);
        set(&mut s, "tongue", 0.0);
        set(&mut s, "air", 0.0);
        let out = play(&s, 60, 0.5, 1.5);
        let f = frames(&out);
        let full = f[100..140].iter().sum::<f32>() / 40.0;
        let reach = f.iter().position(|&v| v > full * 0.708).unwrap();
        let ms = reach as f32 * 10.0;
        assert!((50.0..=400.0).contains(&ms), "{}: -3 dB after {ms} ms", MODEL_NAMES[model as usize]);
    }
}

#[test]
fn the_breath_stops_over_blow_off() {
    for model in [0.0, 1.0, 2.0] {
        let tail = |blowoff: f32| {
            let mut s = breath();
            set(&mut s, "model", model);
            set(&mut s, "blowoff", blowoff);
            // the part's release is long: only the breath can stop the note
            s.parts[0].amp.release = 3.0;
            let mut synth = Synth::new(SR, BLOCK);
            let out = render(&mut synth, &s, &[on(0, 60, 0.8), off(secs(1.0) as u32, 60)], 1.6);
            let held = rms(&out[secs(0.8)..secs(1.0)]);
            let at = secs(1.0 + blowoff + 0.1);
            db(rms(&out[at..at + secs(0.02)]) / held)
        };
        let name = MODEL_NAMES[model as usize];
        let quick = tail(0.08);
        assert!(quick < -60.0, "{name}: {quick:.0} dB 180 ms after key-up with Blow-off 0.08 s");
        // a long Blow-off is still sounding at that point
        let mut s = breath();
        set(&mut s, "model", model);
        set(&mut s, "blowoff", 0.6);
        s.parts[0].amp.release = 3.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 60, 0.8), off(secs(1.0) as u32, 60)], 1.4);
        let ratio = db(rms(&out[secs(1.18)..secs(1.2)]) / rms(&out[secs(0.8)..secs(1.0)]));
        assert!(ratio > -30.0, "{name}: Blow-off 0.6 s is already at {ratio:.0} dB after 180 ms");
    }
}

#[test]
fn air_adds_noise_between_the_harmonics() {
    for model in [0.0, 1.0, 2.0] {
        let between = |air: f32| {
            let mut s = breath();
            set(&mut s, "model", model);
            set(&mut s, "air", air);
            let out = play(&s, 60, 0.8, 1.0);
            let f = note_hz(60.0);
            db(band(steady(&out), 2.3 * f, 2.7 * f))
        };
        let (clean, airy) = (between(0.0), between(1.0));
        assert!(airy > clean + 20.0, "{}: between h2 and h3, Air 0 {clean:.0} dB, Air 1 {airy:.0} dB", MODEL_NAMES[model as usize]);
    }
}

#[test]
fn tongue_chiffs_the_start_of_the_note() {
    let chiff = |tongue: f32| {
        let mut s = breath();
        set(&mut s, "tongue", tongue);
        set(&mut s, "air", 0.0);
        let out = play(&s, 60, 1.0, 0.2);
        db(band(&out[..secs(0.02)], 2000.0, 3500.0))
    };
    let (none, hard) = (chiff(0.0), chiff(1.0));
    assert!(hard > none + 10.0, "2-3.5 kHz in the first 20 ms: Tongue 0 {none:.0} dB, Tongue 1 {hard:.0} dB");
}

#[test]
fn a_legato_step_slides_without_a_click() {
    for model in [0.0, 1.0, 2.0] {
        let mut s = breath();
        set(&mut s, "model", model);
        set(&mut s, "air", 0.0);
        s.parts[0].mode = PlayMode::Legato;
        let mut synth = Synth::new(SR, BLOCK);
        let t = secs(0.8);
        let out = render(&mut synth, &s, &[on(0, 72, 0.8), on(t as u32, 74, 0.8), off(t as u32 + 100, 72)], 1.6);
        let name = MODEL_NAMES[model as usize];
        let before = max_step(&out[secs(0.6)..t]);
        let across = max_step(&out[t - 256..t + secs(0.05)]);
        assert!(across < 1.5 * before, "{name}: steps of {across:.3} across the change, {before:.3} before");
        // within 50 ms the new note sounds
        let f = note_hz(74.0);
        let got = peak_in(&out[t + secs(0.05)..t + secs(0.05) + 16_384], 0.9 * f, 1.1 * f);
        let c = cents(got, f);
        assert!(c.abs() < 5.0, "{name}: after the step {got:.1} Hz, {c:+.1} cents off");
        let level = db(rms(&out[t + secs(0.05)..t + secs(0.15)]) / rms(&out[secs(0.6)..t]));
        assert!(level > -6.0, "{name}: the slurred note is {level:.1} dB down");
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for model in [0.0, 1.0, 2.0] {
        let mut s = breath();
        set(&mut s, "model", model);
        let out = play(&s, 60, 1.0, 1.0);
        let pk = db(peak(&out));
        assert!((-12.0..=0.0).contains(&pk), "{}: peak {pk:.1} dBFS", MODEL_NAMES[model as usize]);
    }
}

#[test]
fn every_model_stays_finite_and_centred_blown_its_hardest() {
    for model in [0.0, 1.0, 2.0] {
        for lip in [0.0, 1.0] {
            for note in [36u8, 48, 60, 72, 84, 96] {
                let mut s = breath();
                set(&mut s, "model", model);
                for id in ["breath", "overblow", "air"] {
                    set(&mut s, id, 1.0);
                }
                set(&mut s, "lip", lip);
                let out = play(&s, note, 1.0, 10.0);
                let name = MODEL_NAMES[model as usize];
                assert!(out.iter().all(|v| v.is_finite()), "{name} Lip {lip}, note {note}: not finite");
                let pk = peak(&out);
                assert!(pk < 1.0, "{name} Lip {lip}, note {note}: peak {pk}");
                let last = &out[secs(9.0)..];
                let mean = last.iter().sum::<f32>() / last.len() as f32;
                assert!(db(mean.abs()) < -40.0, "{name} Lip {lip}, note {note}: DC {mean}");
            }
        }
    }
}

#[test]
fn every_macro_at_each_end_stays_finite() {
    for model in [0.0, 1.0, 2.0] {
        for m in INFO.macros.iter().skip(1) {
            for v in [m.min, m.max] {
                let mut s = breath();
                set(&mut s, "model", model);
                set(&mut s, m.id, v);
                let out = play(&s, 60, 1.0, 1.0);
                assert!(out.iter().all(|x| x.is_finite()), "{} {} = {v}: not finite", MODEL_NAMES[model as usize], m.id);
            }
        }
    }
}

#[test]
fn the_same_notes_render_the_same() {
    let s = breath();
    assert_eq!(play(&s, 60, 0.8, 0.5), play(&s, 60, 0.8, 0.5));
}

#[test]
fn the_tail_falls_silent_and_stays_fast() {
    for model in [0.0, 1.0, 2.0] {
        let mut s = breath();
        set(&mut s, "model", model);
        let mut synth = Synth::new(SR, BLOCK);
        let start = std::time::Instant::now();
        let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 6.0);
        let took = start.elapsed().as_secs_f32();
        let tail = db(peak(&out[secs(1.5)..]));
        let name = MODEL_NAMES[model as usize];
        assert!(tail < -80.0, "{name}: tail at {tail:.0} dB");
        assert!(took < 3.0, "{name}: 6 s took {took:.2} s to render");
    }
}
