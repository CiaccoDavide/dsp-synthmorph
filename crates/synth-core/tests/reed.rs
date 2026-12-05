//! The Bellows (free reed) engine, heard from outside: notes play in tune, each register
//! sounds its reeds an octave down, at pitch or an octave up, the musette reeds beat at
//! the same speed on every key, Pressure makes it louder, brighter and (with Sag) flatter,
//! a reed starts dark and a little flat, Wear detunes reeds the same way every time, high
//! notes don't alias, the Stradella buttons play their bass notes and chords, the bellows
//! dip at each reversal, the harmonica's bending holes bend, and nothing runs away.

mod common;
use common::*;
use synth_core::engines::reed::INFO;
use synth_core::envelope::Adsr;
use synth_core::event::Ctl;
use synth_core::modulation::{Dest, Route, Source};
use synth_core::{note_hz, EngineKind, Event, Msg, Settings, Synth};

fn reed() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Reed;
    p.macros = EngineKind::Reed.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.1 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap()
}

/// One reed at pitch, centred, in tune, no air: the plainest sound.
fn plain() -> Settings {
    let mut s = reed();
    for (id, v) in [("register", 0.0), ("sag", 0.0), ("wear", 0.0), ("air", 0.0), ("width", 0.0), ("speak", 0.005)] {
        set(&mut s, id, v);
    }
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The level of the strongest bin between `lo` and `hi` Hz.
fn level_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    s[bin(lo)..=bin(hi)].iter().copied().fold(0.0, f32::max)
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

/// A steady stretch of `x`: 32768 samples from 0.3 s.
fn steady(x: &[f32]) -> &[f32] {
    &x[secs(0.3)..secs(0.3) + 32_768]
}

#[test]
fn a_note_sounds_at_its_pitch() {
    for note in [45u8, 69, 93] {
        let out = play(&plain(), note, 1.2);
        let f = note_hz(note as f32);
        let c = cents(peak_in(steady(&out), 0.9 * f, 1.1 * f), f);
        assert!(c.abs() < 1.0, "note {note} is {c:+.2} cents off");
    }
}

#[test]
fn one_note_peaks_below_0_dbfs_and_above_minus_12() {
    for kind in 0..3 {
        let mut s = reed();
        set(&mut s, "kind", kind as f32);
        let p = db(peak(&play(&s, 60, 0.5)));
        assert!((-12.0..0.0).contains(&p), "kind {kind}: peak {p:.1} dBFS");
    }
}

#[test]
fn each_register_sounds_its_reeds() {
    let f = note_hz(57.0);
    let with = |register: f32| {
        let mut s = plain();
        set(&mut s, "register", register);
        play(&s, 57, 1.2)
    };
    // Bassoon: the strongest low component is an octave down
    let out = with(1.0);
    let got = peak_in(steady(&out), 0.3 * f, 0.7 * f);
    assert!(cents(got, 0.5 * f).abs() < 1.0, "Bassoon: {got:.2} Hz");
    assert!(level_in(steady(&out), 0.45 * f, 0.55 * f) > 3.0 * level_in(steady(&with(0.0)), 0.45 * f, 0.55 * f));
    // Piccolo: an octave up, and nothing at f0
    let out = with(2.0);
    let x = steady(&out);
    assert!(cents(peak_in(x, 1.8 * f, 2.2 * f), 2.0 * f).abs() < 1.0);
    assert!(level_in(x, 0.97 * f, 1.03 * f) < 0.01 * level_in(x, 1.95 * f, 2.05 * f), "Piccolo sounds at f0");
    // Organ: an octave down and up, within 6 dB of each other
    let out = with(6.0);
    let (lo, hi) = (level_in(steady(&out), 0.48 * f, 0.52 * f), level_in(steady(&out), 1.95 * f, 2.05 * f));
    let gap = db(lo / hi);
    assert!(gap.abs() < 6.0, "Organ: f0/2 and 2 f0 are {gap:+.1} dB apart");
    // Tango: an octave down and at pitch
    let out = with(7.0);
    let (lo, mid) = (level_in(steady(&out), 0.48 * f, 0.52 * f), level_in(steady(&out), 0.98 * f, 1.02 * f));
    assert!(lo > 0.1 * mid && mid > 0.1 * lo, "Tango: f0/2 {lo:.3}, f0 {mid:.3}");
}

/// The rate (Hz) at which the RMS of `x` wavers, from 5 ms frames.
fn beat_hz(x: &[f32]) -> f32 {
    let hop = secs(0.005);
    let track: Vec<f32> = x.chunks_exact(hop).map(rms).collect();
    let mean = track.iter().sum::<f32>() / track.len() as f32;
    let centred: Vec<f32> = track.iter().map(|v| v - mean).collect();
    peak_hz(&centred) * (200.0 / SR)
}

#[test]
fn the_musette_reeds_beat_at_the_same_rate_on_every_key() {
    for note in [57u8, 81] {
        let mut s = plain();
        set(&mut s, "register", 3.0);
        set(&mut s, "musette", 6.0);
        let out = play(&s, note, 6.5);
        let rate = beat_hz(&out[secs(0.5)..]);
        assert!((rate - 6.0).abs() < 0.3, "note {note}: beats at {rate:.2} Hz");
    }
}

#[test]
fn more_pressure_is_louder_and_brighter() {
    let with = |p: f32| {
        let mut s = plain();
        set(&mut s, "pressure", p);
        play(&s, 57, 1.2)
    };
    let (soft, hard) = (with(0.4), with(1.0));
    let gain = db(rms(steady(&hard)) / rms(steady(&soft)));
    assert!(gain >= 6.0, "Pressure 1 is {gain:.1} dB over 0.4");
    let (a, b) = (centroid(steady(&soft)), centroid(steady(&hard)));
    assert!(b >= 1.3 * a, "centroid {a:.0} Hz at 0.4, {b:.0} Hz at 1");
}

#[test]
fn hard_pressure_sags_flat_by_the_sag_amount() {
    let f = note_hz(69.0);
    let pitch = |sag: f32, p: f32| {
        let mut s = plain();
        set(&mut s, "sag", sag);
        set(&mut s, "pressure", p);
        cents(peak_in(steady(&play(&s, 69, 1.2)), 0.8 * f, 1.1 * f), f)
    };
    let drop = pitch(1.0, 0.2) - pitch(1.0, 1.0);
    assert!((25.0..35.0).contains(&drop), "Sag 1: {drop:.1} cents flatter at Pressure 1");
    let drop = pitch(0.0, 0.2) - pitch(0.0, 1.0);
    assert!(drop.abs() < 1.0, "Sag 0: {drop:.2} cents apart");
}

/// How far (Hz) the fundamental near `f` runs from `f` between `a` and `b` s: the slope of
/// its phase, demodulated at `f` and averaged over four cycles.
fn offset_hz(x: &[f32], f: f32, a: f32, b: f32) -> f32 {
    let w = (4.0 * SR / f).round() as usize;
    let phase = |t: f32| {
        let c = secs(t);
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, &v) in x.iter().enumerate().take(c + w / 2).skip(c - w / 2) {
            let th = std::f64::consts::TAU * f as f64 * i as f64 / SR as f64;
            re += v as f64 * th.cos();
            im -= v as f64 * th.sin();
        }
        im.atan2(re)
    };
    let mut d = phase(b) - phase(a);
    d -= std::f64::consts::TAU * (d / std::f64::consts::TAU).round();
    (d / std::f64::consts::TAU / (b - a) as f64) as f32
}

#[test]
fn a_reed_starts_dark_and_a_little_flat() {
    let mut s = plain();
    set(&mut s, "speak", 0.1);
    let out = play(&s, 81, 0.4);
    let (early, late) = (centroid(&out[secs(0.005)..secs(0.015)]), centroid(&out[secs(0.19)..secs(0.21)]));
    assert!(early < late, "centroid {early:.0} Hz at 10 ms, {late:.0} Hz at 200 ms");
    let flat = cents(note_hz(81.0) + offset_hz(&out, note_hz(81.0), 0.006, 0.014), note_hz(81.0));
    assert!((-15.0..-5.0).contains(&flat), "at 10 ms the pitch is {flat:+.1} cents");
}

#[test]
fn a_wheel_on_pressure_swells_without_a_click() {
    let mut s = plain();
    set(&mut s, "pressure", 0.0);
    s.parts[0].matrix[0] = Route { source: Source::Wheel, dest: Dest::Macro(index("pressure") as u8), amount: 1.0 };
    let wheel = |t: f32, v: f32| Event::new(secs(t) as u32, Msg::Control { channel: 0, ctl: Ctl::ModWheel, value: v });
    let mut events = vec![on(0, 57, 1.0)];
    for k in 0..=10 {
        events.push(wheel(0.3 + 0.005 * k as f32, k as f32 / 10.0));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.0);
    assert!(db(rms(&out[secs(0.1)..secs(0.3)])) < -90.0, "Pressure 0 is not silent");
    let across = max_step(&out[secs(0.29)..secs(0.4)]);
    let after = max_step(&out[secs(0.6)..secs(0.9)]);
    assert!(across < 1.5 * after, "steps of {across:.3} during the swell, {after:.3} after");
}

#[test]
fn wear_detunes_each_key_the_same_way_every_time() {
    let tuning = |note: u8| {
        let mut s = plain();
        set(&mut s, "wear", 1.0);
        let f = note_hz(note as f32);
        cents(peak_in(steady(&play(&s, note, 1.2)), 0.9 * f, 1.1 * f), f)
    };
    let (a, b, c) = (tuning(60), tuning(60), tuning(61));
    assert!((a - b).abs() < 0.01, "key 60: {a:+.2} then {b:+.2} cents");
    assert!(a.abs() <= 10.5 && c.abs() <= 10.5, "keys 60 and 61: {a:+.1} and {c:+.1} cents");
    assert!((a - c).abs() > 0.5, "keys 60 and 61 share an offset ({a:+.1}, {c:+.1})");
}

#[test]
fn high_bright_notes_do_not_alias() {
    let mut s = plain();
    set(&mut s, "register", 2.0);
    set(&mut s, "bright", 1.0);
    set(&mut s, "pressure", 1.0);
    let out = play(&s, 96, 1.2);
    let f = 2.0 * note_hz(96.0);
    let x = steady(&out);
    let top = level_in(x, 0.98 * f, 1.02 * f);
    let below = level_in(x, 30.0, 0.95 * f);
    let gap = db(below / top);
    assert!(gap < -50.0, "components below f0 reach {gap:.1} dB");
}

#[test]
fn every_kind_and_register_stays_finite_and_below_0_dbfs() {
    for kind in 0..3 {
        for register in 0..10 {
            for v in [0.0, 1.0] {
                let mut s = reed();
                s.parts[0].macros = [v; 16];
                set(&mut s, "kind", kind as f32);
                set(&mut s, "register", register as f32);
                set(&mut s, "pressure", 1.0);
                // up to key 108: the upper reed of key 103 sounds near an eighth of the rate
                for key in [96u8, 103, 108] {
                    let out = play(&s, key, 0.3);
                    assert!(out.iter().all(|x| x.is_finite()), "kind {kind} register {register} at {v}, key {key}: not finite");
                    assert!(peak(&out) < 1.0, "kind {kind} register {register} at {v}, key {key}: peak {:.2}", peak(&out));
                }
            }
        }
    }
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for i in 0..INFO.macros.len() {
        for v in [0.0, 1.0] {
            let mut s = reed();
            s.parts[0].macros[i] = v;
            for note in [21u8, 108] {
                let out = play(&s, note, 0.3);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {v}, note {note}", INFO.macros[i].id);
            }
        }
    }
}

#[test]
fn no_pressure_is_silence() {
    for kind in 0..3 {
        let mut s = reed();
        set(&mut s, "kind", kind as f32);
        set(&mut s, "air", 1.0);
        set(&mut s, "pressure", 0.0);
        let out = play(&s, 60, 0.5);
        assert!(db(peak(&out)) < -90.0, "kind {kind}: {:.1} dB at Pressure 0", db(peak(&out)));
    }
}

/// The RMS energy of the spectrum between `lo` and `hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    (s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum::<f32>()).sqrt()
}

#[test]
fn a_note_starts_without_a_thump() {
    // the flow through the slot has a mean that the clip level sets: a note that starts
    // (or a harder note) must not leave a low bump behind as it is taken away
    for (kind, speak) in [(0.0, 0.005), (1.0, 0.02), (2.0, 0.1)] {
        let mut s = plain();
        set(&mut s, "kind", kind);
        set(&mut s, "speak", speak);
        set(&mut s, "bright", 1.0);
        let out = play(&s, 71, 0.5);
        let x = &out[..8192];
        let thump = db(band(x, 1.0, 40.0)) - db(band(x, 0.9 * note_hz(71.0), 1.1 * note_hz(71.0)));
        assert!(thump < -65.0, "kind {kind}: below 40 Hz sits {thump:.1} dB under the note");
    }
}

#[test]
fn the_release_falls_silent() {
    let s = reed();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 60, 1.0), off(secs(0.3) as u32, 60)], 1.0);
    assert!(db(peak(&out[secs(0.45)..])) < -80.0);
    // and a long silent tail stays fast: no denormals
    let t = std::time::Instant::now();
    let _ = render(&mut synth, &s, &[], 5.0);
    assert!(t.elapsed().as_secs_f32() < 1.0);
}

#[test]
fn the_stradella_buttons_play_bass_notes_and_chords() {
    let notes = |key: u8| {
        let mut s = plain();
        set(&mut s, "buttons", 1.0);
        set(&mut s, "musette", 0.0);
        play(&s, key, 1.2)
    };
    let at = |x: &[f32], n: f32| level_in(x, note_hz(n) * 0.985, note_hz(n) * 1.015);
    // C bass (key 36): C3 with a reed an octave down, folded from the octave from E2
    let out = notes(36);
    let x = steady(&out);
    assert!(at(x, 48.0) > 0.1 * at(x, 36.0) && at(x, 36.0) > 0.1 * at(x, 48.0), "the bass button sounds C2 and C3");
    // C major (key 48): C4, E3, G3; C minor (key 60): C4, Eb4, G3
    let out = notes(48);
    let x = steady(&out);
    let (e, eb) = (at(x, 52.0), at(x, 63.0).max(at(x, 51.0)));
    for n in [60.0, 52.0, 55.0] {
        assert!(at(x, n) > 0.2 * at(x, 60.0), "the C major button is missing note {n}");
    }
    assert!(e > 10.0 * eb, "the major button sounds a minor third");
    let out = notes(60);
    let x = steady(&out);
    assert!(at(x, 63.0) > 10.0 * at(x, 64.0).max(at(x, 52.0)), "the minor button doesn't sound Eb");
    assert!(at(x, 55.0) > 0.2 * at(x, 60.0));
    // C seventh (key 72): Bb, no G; diminished (key 84): A, no G
    let out = notes(72);
    let x = steady(&out);
    assert!(at(x, 58.0) > 10.0 * at(x, 55.0), "the seventh button has no Bb or has a fifth");
    let out = notes(84);
    let x = steady(&out);
    assert!(at(x, 57.0) > 10.0 * at(x, 55.0), "the diminished button has no sixth or has a fifth");
}

#[test]
fn the_bellows_dip_at_each_reversal() {
    let with = |reversal: f32| {
        let mut s = plain();
        set(&mut s, "reversal", reversal);
        play(&s, 57, 2.5)
    };
    let level = |x: &[f32], t: f32| db(rms(&x[secs(t - 0.01)..secs(t + 0.01)]));
    let out = with(2.0);
    let dip = level(&out, 1.5) - level(&out, 2.0);
    assert!(dip >= 3.0, "Reversal 2 dips by {dip:.1} dB at 2 s");
    let out = with(0.0);
    let dip = level(&out, 1.5) - level(&out, 2.0);
    assert!(dip.abs() < 0.5, "Reversal 0 dips by {dip:.1} dB at 2 s");
}

#[test]
fn the_harmonicas_bending_holes_bend_under_hard_pressure() {
    let pitch = |kind: f32, key: u8| {
        let mut s = plain();
        set(&mut s, "kind", kind);
        set(&mut s, "pressure", 1.0);
        set(&mut s, "holebend", 1.0);
        let f = note_hz(key as f32);
        cents(peak_in(steady(&play(&s, key, 1.2)), 0.75 * f, 1.1 * f), f)
    };
    let bent = pitch(1.0, 71);
    assert!((-310.0..-290.0).contains(&bent), "hole 3 draw bends {bent:+.0} cents");
    let c = pitch(1.0, 72);
    assert!(c.abs() < 1.0, "hole 4 blow bends {c:+.1} cents");
    let c = pitch(0.0, 71);
    assert!(c.abs() < 1.0, "the accordion bends {c:+.1} cents");
}
