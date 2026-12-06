//! Just, by ear: one note stays at equal temperament; a held chord settles into pure
//! ratios from its lowest note, its root or a fixed key, by Strength; the beating of a
//! major third stops; held notes glide in with Retune while new ones start in tune; a
//! progression never drifts; a stolen voice leaves the chord; Mono and legato tune from
//! the key; the glides don't click; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::just::{Just, INFO};
use synth_core::envelope::Adsr;
use synth_core::voice::SLOTS;
use synth_core::{note_hz, EngineKind, PlayMode, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Just.default_macros();
    // a pure sine, open, unless a test asks otherwise
    m[index("timbre")] = 0.0;
    m[index("tone")] = 1.0;
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

const LOWEST: f32 = 0.0;
const ROOT: f32 = 1.0;
const KEY: f32 = 2.0;

/// The engine alone, played chunk by chunk as a part plays it: `begin_chunk`, then each
/// sounding slot in 32-sample calls. Each slot's output is kept apart.
struct Rig {
    e: Just,
    macros: [f32; MACROS],
    keys: [Option<u8>; SLOTS],
    out: Vec<Vec<f32>>,
}

impl Rig {
    fn new(set: &[(&str, f32)]) -> Self {
        let mut e = Just::default();
        e.reset(SR, 256);
        Self { e, macros: macros(set), keys: [None; SLOTS], out: vec![Vec::new(); SLOTS] }
    }

    fn ctx(&self, key: u8) -> VoiceCtx {
        VoiceCtx { note: key as f32, key, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: self.macros, sample_rate: SR, sustain: false, soft: false }
    }

    /// Start `key` on `slot`.
    fn play(&mut self, slot: usize, key: u8) {
        let c = self.ctx(key);
        self.e.start(slot, &c);
        self.keys[slot] = Some(key);
    }

    fn stop(&mut self, slot: usize) {
        self.e.release(slot);
        self.keys[slot] = None;
    }

    /// The slot playing `key`.
    fn slot_of(&self, key: u8) -> usize {
        self.keys.iter().position(|&k| k == Some(key)).unwrap_or_else(|| panic!("{key} isn't held"))
    }

    /// Play a chord, keeping the notes it shares with the one held (common tones).
    fn chord(&mut self, keys: &[u8]) {
        for s in 0..SLOTS {
            if let Some(k) = self.keys[s] {
                if !keys.contains(&k) {
                    self.stop(s);
                }
            }
        }
        for &k in keys {
            if !self.keys.contains(&Some(k)) {
                let free = self.keys.iter().position(|k| k.is_none()).unwrap();
                self.play(free, k);
            }
        }
    }

    fn run(&mut self, seconds: f32) {
        let chunks = secs(seconds) / 128;
        for _ in 0..chunks {
            let busy: [bool; SLOTS] = std::array::from_fn(|v| self.keys[v].is_some());
            self.e.begin_chunk(128, &busy);
            for v in 0..SLOTS {
                if let Some(k) = self.keys[v] {
                    let c = self.ctx(k);
                    for _ in 0..4 {
                        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
                        self.e.render(v, &c, &mut l, &mut r);
                        self.out[v].extend_from_slice(&l);
                    }
                }
            }
        }
    }

    /// Cents from equal temperament of `key`'s last `seconds`, from its own output.
    fn cents(&self, key: u8, seconds: f32) -> f32 {
        let x = &self.out[self.slot_of(key)];
        let hz = crossing_hz(&x[x.len() - secs(seconds)..]);
        1200.0 * (hz / note_hz(key as f32)).log2()
    }

    fn offset(&self, key: u8) -> f32 {
        self.e.offset(self.slot_of(key))
    }
}

/// Hold `keys`, settle 1 s, and read each one's cents over the next second.
fn settle(set: &[(&str, f32)], keys: &[u8]) -> Vec<f32> {
    let mut rig = Rig::new(set);
    rig.chord(keys);
    rig.run(2.0);
    keys.iter().map(|&k| rig.cents(k, 1.0)).collect()
}

fn near(got: f32, want: f32, tol: f32, what: &str) {
    assert!((got - want).abs() <= tol, "{what}: {got:.2} ct, {want:.2} expected");
}

#[test]
fn one_note_stays_at_equal_temperament() {
    for reference in [LOWEST, ROOT] {
        near(settle(&[("reference", reference)], &[69])[0], 0.0, 1.0, "A4");
    }
}

#[test]
fn a_major_triad_tunes_from_its_lowest_note() {
    let c = settle(&[("reference", LOWEST)], &[60, 64, 67]);
    near(c[0], 0.0, 0.5, "C");
    near(c[1], -13.69, 1.0, "E");
    near(c[2], 1.96, 1.0, "G");
}

#[test]
fn half_strength_goes_half_way() {
    near(settle(&[("reference", LOWEST), ("strength", 0.5)], &[60, 64, 67])[1], -6.85, 1.0, "E");
}

#[test]
fn root_reads_a_first_inversion_from_c() {
    let c = settle(&[("reference", ROOT)], &[52, 55, 60]);
    near(c[2], 0.0, 0.5, "C");
    near(c[0], -13.69, 1.0, "E");
    near(c[1], 1.96, 1.0, "G");
    near(settle(&[("reference", LOWEST)], &[52, 55, 60])[0], 0.0, 0.5, "E, with Lowest");
}

#[test]
fn key_tunes_from_the_tonic_whatever_else_is_held() {
    let set = [("reference", KEY), ("key", 2.0)];
    let mut rig = Rig::new(&set);
    rig.chord(&[66]);
    rig.run(2.0);
    let alone = rig.cents(66, 1.0);
    near(alone, -13.69, 1.0, "F# alone, in D");
    rig.chord(&[57, 66, 72]);
    rig.run(2.0);
    near(rig.cents(66, 1.0), alone, 0.1, "F# with A and C");
}

#[test]
fn seven_limit_flattens_the_minor_seventh() {
    near(settle(&[("reference", LOWEST), ("limit", 1.0)], &[60, 70])[1], -31.17, 1.0, "B flat");
}

#[test]
fn retune_glides_a_held_note_into_place() {
    let mut rig = Rig::new(&[("reference", LOWEST), ("retune", 0.5)]);
    rig.chord(&[57]);
    rig.run(1.0);
    rig.chord(&[53, 57]);
    rig.run(0.5);
    near(rig.offset(57), -8.65, 1.0, "A at 0.5 s");
    rig.run(2.5);
    near(rig.offset(57), -13.69, 1.0, "A at 3 s");
}

#[test]
fn a_new_note_starts_in_tune() {
    let mut rig = Rig::new(&[("reference", LOWEST), ("retune", 2.0)]);
    rig.chord(&[60, 67]);
    rig.run(1.0);
    rig.chord(&[60, 64, 67]);
    rig.run(0.05);
    near(rig.cents(64, 0.045), -13.69, 2.0, "E in its first 50 ms");
}

/// The comma pump, C – Am – Dm – G – C, common tones held.
const CADENCE: [[u8; 4]; 5] = [[48, 64, 67, 72], [45, 64, 69, 72], [50, 65, 69, 74], [43, 67, 71, 74], [48, 64, 67, 72]];

#[test]
fn ten_rounds_of_the_comma_pump_do_not_drift() {
    for reference in [LOWEST, ROOT] {
        let mut rig = Rig::new(&[("reference", reference), ("retune", 0.05)]);
        rig.chord(&CADENCE[0]);
        rig.run(1.0);
        let first: Vec<f32> = CADENCE[0].iter().map(|&k| rig.offset(k)).collect();
        for _ in 0..10 {
            for chord in &CADENCE[1..] {
                rig.chord(chord);
                rig.run(1.0);
            }
        }
        for (i, &k) in CADENCE[0].iter().enumerate() {
            near(rig.offset(k), first[i], 0.1, &format!("key {k}, reference {reference}"));
        }
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Just;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.005, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

/// The frequency of the component near `hz` (within ±40 cents): the peak of a
/// Hann-windowed single-bin DFT, found by golden-section search.
fn tone_hz(x: &[f32], hz: f32) -> f32 {
    let mag = |f: f64| {
        let w = std::f64::consts::TAU * f / SR as f64;
        let n = x.len();
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in x.iter().enumerate() {
            let h = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
            re += v as f64 * h * (w * i as f64).cos();
            im += v as f64 * h * (w * i as f64).sin();
        }
        re * re + im * im
    };
    let (mut a, mut b) = (hz as f64 * 0.977, hz as f64 * 1.023);
    let g = 0.618_034f64;
    for _ in 0..40 {
        let (c, d) = (b - g * (b - a), a + g * (b - a));
        if mag(c) > mag(d) {
            b = d;
        } else {
            a = c;
        }
    }
    (0.5 * (a + b)) as f32
}

fn cents_of(hz: f32, key: u8) -> f32 {
    1200.0 * (hz / note_hz(key as f32)).log2()
}

/// The band around 1310 Hz (C's 5th harmonic, E's 4th) as a complex envelope, in dB,
/// every 10 ms over 40 ms Hann frames.
fn band_swing(x: &[f32]) -> f32 {
    let (frame, hop) = (secs(0.04), secs(0.01));
    let w = std::f32::consts::TAU * 1313.0 / SR;
    let mut levels = Vec::new();
    let mut at = 0;
    while at + frame <= x.len() {
        let (mut re, mut im) = (0.0f32, 0.0f32);
        for i in 0..frame {
            let h = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / frame as f32).cos();
            let t = (at + i) as f32;
            re += x[at + i] * h * (w * t).cos();
            im += x[at + i] * h * (w * t).sin();
        }
        levels.push(db((re * re + im * im).sqrt()));
        at += hop;
    }
    let (lo, hi) = levels.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    hi - lo
}

/// The local maxima of the spectrum between 1290 and 1330 Hz within 20 dB of the top.
fn band_peaks(x: &[f32]) -> Vec<f32> {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let (lo, hi) = (bin(1290.0), bin(1330.0));
    let top = s[lo..=hi].iter().fold(0.0f32, |m, &v| m.max(v));
    (lo + 1..hi).filter(|&k| s[k] > s[k - 1] && s[k] >= s[k + 1] && s[k] > 0.1 * top).map(|k| k as f32 * SR / n as f32).collect()
}

#[test]
fn the_beating_of_the_third_stops() {
    let ev = [on(0, 60, 0.8), on(0, 64, 0.8), on(0, 67, 0.8)];
    let tempered = play(&s(&[("timbre", 1.0), ("strength", 0.0), ("reference", LOWEST)]), &ev, 5.0);
    let just = play(&s(&[("timbre", 1.0), ("strength", 1.0), ("reference", LOWEST)]), &ev, 5.0);
    let (t, j) = (&tempered[secs(1.0)..], &just[secs(1.0)..]);
    let peaks = band_peaks(t);
    assert_eq!(peaks.len(), 2, "tempered: {peaks:?}");
    assert!((peaks[1] - peaks[0] - 10.4).abs() <= 0.5, "tempered: {peaks:?}");
    assert!(band_swing(t) >= 6.0, "tempered swings {:.1} dB", band_swing(t));
    let peaks = band_peaks(j);
    assert_eq!(peaks.len(), 1, "just: {peaks:?}");
    assert!(band_swing(j) < 1.0, "just swings {:.2} dB", band_swing(j));
}

#[test]
fn a_stolen_voice_leaves_the_chord() {
    let mut st = s(&[]);
    st.parts[0].voices = 2;
    let x = play(&st, &[on(0, 60, 0.8), on(0, 64, 0.8), on(secs(1.0) as u32, 67, 0.8)], 3.0);
    let g = cents_of(tone_hz(&x[secs(2.0)..], note_hz(67.0)), 67);
    near(g, 15.64, 1.0, "G, a minor third above E");
}

#[test]
fn mono_plays_equal_temperament_and_legato_tunes_from_the_key() {
    let mut st = s(&[("reference", LOWEST)]);
    st.parts[0].mode = PlayMode::Mono;
    let x = play(&st, &[on(0, 60, 0.8), off(secs(1.5) as u32, 60), on(secs(1.5) as u32, 64, 0.8)], 3.0);
    near(cents_of(tone_hz(&x[secs(0.5)..secs(1.5)], note_hz(60.0)), 60), 0.0, 0.5, "C");
    near(cents_of(tone_hz(&x[secs(2.0)..], note_hz(64.0)), 64), 0.0, 0.5, "E");
    let mut st = s(&[("reference", KEY), ("key", 0.0)]);
    st.parts[0].mode = PlayMode::Legato;
    let x = play(&st, &[on(0, 60, 0.8), on(secs(1.0) as u32, 64, 0.8), off(secs(1.0) as u32 + 10, 60)], 3.0);
    near(cents_of(tone_hz(&x[secs(2.0)..], note_hz(64.0)), 64), -13.69, 1.0, "E after a legato move");
}

fn cadence_events() -> Vec<synth_core::Event> {
    let mut ev = Vec::new();
    let mut held: Vec<u8> = Vec::new();
    for (k, chord) in CADENCE.iter().chain(CADENCE[1..].iter()).enumerate() {
        let t = secs(0.75 * k as f32) as u32;
        for &n in held.iter().filter(|n| !chord.contains(n)) {
            ev.push(off(t, n));
        }
        for &n in chord.iter().filter(|n| !held.contains(n)) {
            ev.push(on(t, n, 0.7));
        }
        held = chord.to_vec();
    }
    let end = secs(0.75 * 9.0) as u32;
    for &n in &held {
        ev.push(off(end, n));
    }
    ev
}

#[test]
fn fast_retune_glides_do_not_click() {
    let ev = cadence_events();
    let glide = play(&s(&[("retune", 0.005), ("reference", ROOT)]), &ev, 7.5);
    let still = play(&s(&[("retune", 0.005), ("strength", 0.0)]), &ev, 7.5);
    let (a, b) = (max_step(&glide), max_step(&still));
    assert!(a <= 1.1 * b + 0.005, "{a:.4} with glides, {b:.4} without");
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("timbre", 0.7)]);
    let ev = cadence_events();
    assert_eq!(play(&st, &ev, 7.0), play(&st, &ev, 7.0));
}

#[test]
fn a_note_starts_on_its_sample_without_a_click() {
    let mut st = s(&[("timbre", 1.0)]);
    st.parts[0].amp.attack = 0.0;
    let x = play(&st, &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
    assert!(max_step(&x[990..1010]) < 0.1, "{:.3}", max_step(&x[990..1010]));
}

#[test]
fn a_released_note_falls_silent() {
    let x = play(&s(&[]), &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 1.2);
    let tail = &x[secs(0.5 + 0.3 + 0.05)..];
    assert!(db(peak(tail)) < -80.0, "{:.1} dB", db(peak(tail)));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[]);
            st.parts[0].macros[i] = v;
            for note in [0u8, 60, 127] {
                let x = play(&st, &[on(0, note, 1.0)], 10.0);
                assert!(x.iter().all(|v| v.is_finite()), "{} at {v}, note {note}", spec.id);
                assert!(peak(&x) < 1.0, "{} at {v}, note {note}: peak {:.2}", spec.id, peak(&x));
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    let level = db(peak(&play(&s(&[("timbre", 0.5)]), &[on(0, 57, 1.0)], 2.0)));
    assert!((-12.0..=0.0).contains(&level), "{level:.1} dBFS");
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}
