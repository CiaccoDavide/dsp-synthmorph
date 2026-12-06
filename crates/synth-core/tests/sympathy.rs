//! Sympathy, by ear: a note sounds at its pitch and alone is untouched by Coupling, a
//! fifth blooms on its shared harmonic and not elsewhere, a minor second beats, Buzz
//! brightens, the sound doesn't depend on which slots or what block size the notes get,
//! an ended voice stops driving the others, Damper sets the release, and eight voices
//! on one note never run away.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::sympathy::{Sympathy, INFO};
use synth_core::envelope::Adsr;
use synth_core::voice::SLOTS;
use synth_core::{note_hz, EngineKind, Event, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Sympathy.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note as u8, velocity: 0.8, played_velocity: 0.8, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// Voices on `notes` (slots 0, 1, ...) straight through the engine, as a part renders
/// them: `begin_chunk`, then each voice in `order` through the chunk in 32-sample calls.
/// `release` (s) lets every key go. Returns each voice's left channel.
fn drive(notes: &[f32], set: &[(&str, f32)], seconds: f32, order: &[usize], release: Option<f32>) -> Vec<Vec<f32>> {
    let mut e = Sympathy::default();
    e.reset(SR, 256);
    let cs: Vec<VoiceCtx> = notes.iter().map(|&n| ctx(n, set)).collect();
    for (v, c) in cs.iter().enumerate() {
        e.start(v, c);
    }
    let total = secs(seconds);
    let mut out = vec![Vec::with_capacity(total); notes.len()];
    let mut busy = [false; SLOTS];
    busy[..notes.len()].fill(true);
    let mut pos = 0;
    let mut held = true;
    while pos < total {
        if held && release.is_some_and(|t| pos >= secs(t)) {
            for v in 0..notes.len() {
                e.release(v);
            }
            held = false;
        }
        e.begin_chunk(256, &busy);
        for &v in order {
            for _ in 0..8 {
                let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                e.render(v, &cs[v], &mut l, &mut r);
                out[v].extend_from_slice(&l);
            }
        }
        pos += 256;
    }
    out
}

fn sympathy(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Sympathy;
    p.macros = macros(set);
    p.voices = 16;
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

/// The rack in blocks of `block` samples (the synth sized for it).
fn play_blocks(s: &Settings, events: &[Event], seconds: f32, block: usize) -> Vec<f32> {
    let mut synth = Synth::new(SR, block);
    let total = secs(seconds);
    let mut out = Vec::with_capacity(total);
    let (mut l, mut r) = (vec![0.0f32; block], vec![0.0f32; block]);
    let mut pos = 0;
    while pos < total {
        let n = block.min(total - pos);
        let ev: Vec<Event> = events.iter().filter(|e| (e.time as usize) >= pos && (e.time as usize) < pos + n).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&ev, &mut l[..n], &mut r[..n], s);
        out.extend_from_slice(&l[..n]);
        pos += n;
    }
    out
}

fn play(s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    play_blocks(s, events, seconds, BLOCK)
}

/// The partial nearest `hz` (±`span` as a ratio), refined by a parabola.
fn peak_near(x: &[f32], hz: f32, span: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |f: f32| (f * n as f32 / SR) as usize;
    let k = (bin(hz / (1.0 + span))..=bin(hz * (1.0 + span))).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let x = &drive(&[57.0], &[("stretch", 0.0), ("decay", 8.0)], 1.5, &[0], None)[0];
    let hz = peak_near(&x[secs(0.1)..], 220.0, 0.05);
    let cents = 1200.0 * (hz / 220.0).log2();
    assert!(cents.abs() < 3.0, "{hz:.2} Hz");
}

#[test]
fn one_note_alone_is_not_coupled() {
    let a = &drive(&[57.0], &[("coupling", 0.0)], 1.0, &[0], None)[0];
    let b = &drive(&[57.0], &[("coupling", 1.0)], 1.0, &[0], None)[0];
    assert_eq!(a, b);
}

/// A fifth (C3 + G3) through the rack: levels at `hz` over 1 to 2 s.
fn fifth_level(coupling: f32, hz: f32) -> f32 {
    let s = sympathy(&[("decay", 8.0), ("reach", 15.0), ("coupling", coupling)]);
    let x = play(&s, &[on(0, 48, 0.8), on(0, 55, 0.8)], 2.1);
    db(partial(&x[secs(1.0)..secs(1.0) + 32_768], hz))
}

#[test]
fn a_fifth_blooms_on_its_shared_harmonic_only() {
    let (shared0, shared1) = (fifth_level(0.0, 392.0), fifth_level(1.0, 392.0));
    assert!(shared1 - shared0 >= 6.0, "392 Hz: {shared0:.1} dB uncoupled, {shared1:.1} coupled");
    let (own0, own1) = (fifth_level(0.0, 261.6), fifth_level(1.0, 261.6));
    assert!((own1 - own0).abs() < 1.0, "261.6 Hz: {own0:.1} dB uncoupled, {own1:.1} coupled");
}

/// The strength of the RMS envelope's component near 15.6 Hz (5 ms windows, 1 to 3 s).
fn beat_strength(a: u8, b: u8) -> f32 {
    let s = sympathy(&[("reach", 100.0), ("coupling", 1.0), ("decay", 8.0)]);
    let x = play(&s, &[on(0, a, 0.8), on(0, b, 0.8)], 3.1);
    let env: Vec<f32> = x[secs(1.0)..secs(3.0)].chunks_exact(secs(0.005)).map(rms).collect();
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let rate = 200.0;
    let mut best = 0.0f32;
    let mut f = 13.6;
    while f <= 17.6 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &e) in env.iter().enumerate() {
            let ph = std::f32::consts::TAU * f * i as f32 / rate;
            re += (e - mean) * ph.cos();
            im += (e - mean) * ph.sin();
        }
        best = best.max((re * re + im * im).sqrt() / env.len() as f32);
        f += 0.1;
    }
    db(best / mean)
}

#[test]
fn a_minor_second_beats_and_a_fifth_does_not() {
    let (second, fifth) = (beat_strength(60, 61), beat_strength(60, 67));
    assert!(second - fifth >= 10.0, "15.6 Hz beat: {second:.1} dB for the second, {fifth:.1} for the fifth");
}

/// The energy above 4 kHz, in dB.
fn highs(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let from = (4000.0 * n as f32 / SR) as usize;
    db(s[from..].iter().map(|v| v * v).sum::<f32>().sqrt())
}

#[test]
fn buzz_brightens_a_note() {
    let level = |buzz: f32| {
        let x = &drive(&[45.0], &[("buzz", buzz), ("hardness", 0.8)], 1.0, &[0], None)[0];
        highs(&x[secs(0.05)..secs(0.05) + 32_768])
    };
    let (off, on) = (level(0.0), level(1.0));
    assert!(on - off >= 6.0, "above 4 kHz: {off:.1} dB without Buzz, {on:.1} with");
}

#[test]
fn buzz_adds_no_dc() {
    // the bridge folds only one side of the wave, which would leave an offset
    let x = &drive(&[45.0], &[("buzz", 1.0), ("hardness", 0.8), ("decay", 8.0)], 2.0, &[0], None)[0];
    let x = &x[secs(0.5)..secs(1.5)];
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    assert!(mean.abs() < 0.01 * rms(x), "mean {mean:.5} against RMS {:.4}", rms(x));
}

#[test]
fn the_order_voices_render_in_does_not_matter() {
    let set = [("coupling", 1.0), ("reach", 30.0)];
    let a = drive(&[48.0, 55.0], &set, 20.0 * 256.0 / SR, &[0, 1], None);
    let b = drive(&[48.0, 55.0], &set, 20.0 * 256.0 / SR, &[1, 0], None);
    assert_eq!(a, b);
}

#[test]
fn a_chord_sounds_the_same_whichever_slots_its_notes_get() {
    let s = sympathy(&[("coupling", 1.0), ("decay", 8.0)]);
    let x = play(&s, &[on(0, 48, 0.8), on(0, 55, 0.8)], 1.6);
    let y = play(&s, &[on(0, 55, 0.8), on(0, 48, 0.8)], 1.6);
    for hz in [130.8, 196.0, 261.6, 392.0, 588.0] {
        let (a, b) = (db(partial(&x[secs(1.5) - 4096..secs(1.5) + 4096], hz)), db(partial(&y[secs(1.5) - 4096..secs(1.5) + 4096], hz)));
        assert!((a - b).abs() < 0.2, "{hz} Hz: {a:.2} dB against {b:.2}");
    }
}

#[test]
fn the_block_size_barely_changes_the_bloom() {
    let s = sympathy(&[("coupling", 1.0), ("decay", 8.0)]);
    let ev = [on(0, 48, 0.8), on(0, 55, 0.8)];
    let level = |block: usize| db(partial(&play_blocks(&s, &ev, 2.2, block)[secs(2.0) - 4096..secs(2.0) + 4096], 392.0));
    let (small, large) = (level(64), level(1024));
    assert!((small - large).abs() < 0.5, "392 Hz at 2 s: {small:.2} dB at 64, {large:.2} at 1024");
}

#[test]
fn an_ended_voice_stops_driving_the_others() {
    let mut e = Sympathy::default();
    e.reset(SR, 256);
    let set = [("coupling", 1.0), ("reach", 30.0)];
    let cs = [ctx(48.0, &set), ctx(55.0, &set)];
    e.start(0, &cs[0]);
    e.start(1, &cs[1]);
    let mut busy = [false; SLOTS];
    busy[0] = true;
    busy[1] = true;
    for _ in 0..20 {
        e.begin_chunk(256, &busy);
        for (v, c) in cs.iter().enumerate() {
            for _ in 0..8 {
                let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                e.render(v, c, &mut l, &mut r);
            }
        }
    }
    assert!(e.drive_target(0) > 0.0, "the fifth should couple");
    busy[1] = false;
    e.begin_chunk(256, &busy);
    assert_eq!(e.drive_target(0), 0.0);
}

#[test]
fn damper_sets_the_release() {
    for damper in [0.3, 2.0] {
        let set = [("damper", damper), ("decay", 20.0), ("damping", 0.0)];
        let x = &drive(&[57.0], &set, 0.5 + 0.1 + damper * 0.6 + 0.2, &[0], Some(0.5))[0];
        let window = 4096;
        let a = db(partial(&x[secs(0.6)..secs(0.6) + window], 220.0));
        let gap = damper * 0.5;
        let b = db(partial(&x[secs(0.6 + gap)..secs(0.6 + gap) + window], 220.0));
        let t60 = 60.0 * gap / (a - b);
        assert!((t60 / damper - 1.0).abs() < 0.15, "Damper {damper}: T60 {t60:.3} s");
    }
}

#[test]
fn eight_voices_on_one_note_never_run_away() {
    let set = [("coupling", 1.0), ("reach", 100.0), ("decay", 20.0), ("exciter", 2.0), ("buzz", 1.0)];
    let voices = drive(&[57.0; 8], &set, 20.0, &[0, 1, 2, 3, 4, 5, 6, 7], None);
    let mix: Vec<f32> = (0..voices[0].len()).map(|i| voices.iter().map(|v| v[i]).sum::<f32>() / 8.0).collect();
    assert!(mix.iter().all(|v| v.is_finite()));
    for v in &voices {
        assert!(peak(v) < 1.0, "a voice peaks at {:.2}", peak(v));
    }
    // a 20 s bowed note still swells at 5–10 s even alone, so the spec's comparison
    // with 5–10 s can't hold (D79): by 10–15 s it has settled, and must stay there
    let (mid, end) = (rms(&mix[secs(10.0)..secs(15.0)]), rms(&mix[secs(15.0)..secs(20.0)]));
    assert!(db(end) <= db(mid) + 1.0, "{:.1} dB at 10–15 s, {:.1} at 15–20 s", db(mid), db(end));
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for ex in [0.0, 1.0, 2.0] {
        let level = db(peak(&play(&sympathy(&[("exciter", ex)]), &[on(0, 57, 1.0)], 2.0)));
        assert!((-12.0..=0.0).contains(&level), "exciter {ex}: {level:.1} dBFS");
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = sympathy(&[]);
            s.parts[0].macros[i] = v;
            let x = play(&s, &[on(0, 60, 1.0), on(100, 67, 1.0), on(200, 127, 1.0), on(300, 0, 1.0), on(400, 61, 1.0)], 1.0);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {v}", spec.id);
            assert!(peak(&x) < 4.0, "{} at {v}: peak {}", spec.id, peak(&x));
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let s = sympathy(&[("coupling", 0.8), ("exciter", 2.0)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&s, &ev, 2.0), play(&s, &ev, 2.0));
}

#[test]
fn a_released_note_falls_silent_and_frees_its_voice() {
    let s = sympathy(&[]);
    let x = play(&s, &[on(0, 60, 1.0), off(secs(0.5) as u32, 60)], 3.0);
    assert!(db(peak(&x[secs(0.5 + 0.05 + 0.05)..])) < -80.0);
    let mut synth = Synth::new(SR, BLOCK);
    let s = sympathy(&[("decay", 0.3), ("damper", 0.1)]);
    render(&mut synth, &s, &[on(0, 60, 1.0), off(100, 60)], 3.0);
    assert_eq!(synth.active_voices(0), 0);
    let _ = note_hz(60.0);
}

#[test]
#[ignore]
fn twelve_voices_take_under_8_percent_of_a_core() {
    let s = sympathy(&[("decay", 20.0), ("coupling", 1.0), ("partials", 16.0), ("reach", 50.0)]);
    let ev: Vec<Event> = [36u8, 43, 48, 52, 55, 60, 64, 67, 71, 72, 76, 79].iter().map(|&n| on(0, n, 0.8)).collect();
    let t = std::time::Instant::now();
    play(&s, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    eprintln!("12 voices: {share:.1} % of a core");
    assert!(share < 8.0);
}
