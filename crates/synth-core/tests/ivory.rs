//! Ivory, by ear and by physics: every key plays its note, its partials sit where a
//! stiff string puts them, and the stretch matches the tuner's curve; the felt hammer's
//! contact shortens and its sound brightens as it strikes faster, over a wide dynamic
//! range; each partial decays at its own rate and the fundamental rings for the
//! table's T60; dampers stop the note except at the top; the unisons, coupled at the
//! bridge, decay twice over when mistuned and once when in tune, and the soft pedal
//! misses a string; the body rings at its modes, each mic hears the bass and treble on
//! its own sides, Soundboard lengthens the ring and the lid brightens it, and the body
//! adds no delay and rings on after the voices, then stops; the pedal holds and lifts
//! the dampers by its depth, the dampers land by the release speed and slower in the
//! bass, held and pedalled strings ring in sympathy, and a restruck string keeps its
//! motion; Knock adds phantom partials that grow faster than the note, Mechanics the
//! keybed, damper and pedal noises, and Character each key's own tuning; and the call size, a second render and the macros' extremes
//! change nothing they shouldn't.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::ivory::{strings_for, Ivory, KeyModel, BRIDGE_LOSS, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Ivory.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, velocity: f32, set: &[(&str, f32)]) -> VoiceCtx {
    let soft = set.iter().any(|&(id, v)| id == "soft" && v > 0.5);
    let set: Vec<_> = set.iter().copied().filter(|&(id, _)| id != "soft").collect();
    let set = &set[..];
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft }
}

/// One voice of a fresh engine, in calls of `call` samples, before the body: the bridge
/// force (both zones summed), and the engine (for its test hooks).
fn run_calls(set: &[(&str, f32)], note: f32, velocity: f32, seconds: f32, call: usize) -> (Vec<f32>, Ivory) {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let c = ctx(note, velocity, set);
    e.start(0, &c);
    let total = secs(seconds);
    let mut l = Vec::with_capacity(total);
    let (mut x, mut y) = (vec![0.0f32; call], vec![0.0f32; call]);
    while l.len() < total {
        e.render(0, &c, &mut x, &mut y);
        l.extend(x.iter().zip(&y).map(|(a, b)| a + b));
    }
    l.truncate(total);
    (l, e)
}

fn run(set: &[(&str, f32)], note: f32, velocity: f32, seconds: f32) -> Vec<f32> {
    run_calls(set, note, velocity, seconds, 32).0
}

/// One voice through the strings and then the body: the mics' left and right.
fn run_body(set: &[(&str, f32)], note: f32, velocity: f32, seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let c = ctx(note, velocity, set);
    e.start(0, &c);
    let (mut l, mut r) = (vec![0.0f32; secs(seconds)], vec![0.0f32; secs(seconds)]);
    for (a, b) in l.chunks_mut(32).zip(r.chunks_mut(32)) {
        e.render(0, &c, a, b);
    }
    e.body_run(&c.macros, &mut l, &mut r);
    (l, r)
}

/// The frequency of the strongest component within 3 % of `hz`, interpolated between
/// bins (Hz).
fn peak_near(x: &[f32], hz: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = hz * n as f32 / SR;
    let (lo, hi) = (((bin * 0.97) as usize).max(1), ((bin * 1.03) as usize + 1).min(s.len() - 2));
    let k = (lo..=hi).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    let d = 0.5 * (a - c) / (a - 2.0 * b + c);
    (k as f32 + d) * SR / n as f32
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// A partial's amplitude over one second from `t`.
fn amp_at(x: &[f32], t: f32, hz: f32) -> f32 {
    partial(&x[secs(t)..secs(t + 1.0)], hz)
}

/// One voice through the engine alone, released after `hold` seconds.
fn run_released(set: &[(&str, f32)], note: f32, velocity: f32, hold: f32, seconds: f32) -> (Vec<f32>, Ivory) {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let c = ctx(note, velocity, set);
    e.start(0, &c);
    let mut l = Vec::new();
    let (mut x, mut y) = ([0.0f32; 32], [0.0f32; 32]);
    while l.len() < secs(seconds) {
        if l.len() == secs(hold) / 32 * 32 {
            e.release(0);
        }
        e.render(0, &c, &mut x, &mut y);
        l.extend(x.iter().zip(&y).map(|(a, b)| a + b));
    }
    (l, e)
}

#[test]
fn every_a_plays_its_note_with_no_stretch() {
    for key in (21..=105).step_by(12) {
        let x = run(&[("stretch", 0.0), ("unison", 0.0), ("character", 0.0)], key as f32, 0.6, 5.5);
        let want = note_hz(key as f32);
        let got = peak_near(&x, want);
        assert!(cents(got, want).abs() < 1.0, "key {key}: {got:.3} Hz, {:.2} cents", cents(got, want));
    }
}

#[test]
fn the_partials_sit_where_a_stiff_string_puts_them() {
    let x = run(&[("stretch", 0.0), ("unison", 0.0), ("phantom", 0.0)], 33.0, 1.0, 3.0);
    let (f0, key) = (note_hz(33.0), KeyModel::new(0, 33.0));
    for n in 1..=30 {
        let want = f0 * key.ratio(n);
        let got = peak_near(&x, want);
        assert!(cents(got, want).abs() < 3.0, "partial {n}: {got:.2} Hz, want {want:.2}");
    }
    // and they really are stretched: partial 30 lies well above 30 f0
    assert!(cents(f0 * key.ratio(30), 30.0 * f0) > 30.0);
}

#[test]
fn the_stretch_follows_the_tuners_curve() {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    assert!(e.stretch_cents(0, 108) > 15.0 && e.stretch_cents(0, 21) < -10.0);
    for key in [21u8, 45, 93, 108] {
        let x = run(&[("unison", 0.0), ("character", 0.0)], key as f32, 0.6, 5.5);
        let want = note_hz(key as f32 + e.stretch_cents(0, key) / 100.0);
        let got = peak_near(&x, want);
        assert!(cents(got, want).abs() < 1.0, "key {key}: {:.2} cents off the curve", cents(got, want));
    }
}

#[test]
fn a_faster_hammer_makes_a_shorter_contact_and_a_brighter_note() {
    let (f0, key) = (note_hz(60.0), KeyModel::new(0, 60.0));
    let mut last = (u32::MAX, f32::MIN);
    let mut first = 0.0;
    for vel in [0.2f32, 0.6, 1.0] {
        let (x, e) = run_calls(&[], 60.0, vel, 0.4, 32);
        let (count, len) = e.contacts(0);
        assert_eq!(count, 1, "velocity {vel}: one blow, not a bounce");
        let w = &x[..secs(0.3)];
        let bright = db(partial(w, f0 * key.ratio(16)) / partial(w, f0));
        assert!(len < last.0 && bright > last.1, "velocity {vel}: contact {len}, partial 16 at {bright:.1} dB");
        if vel == 0.2 {
            first = bright;
        }
        last = (len, bright);
    }
    assert!(last.1 - first > 15.0, "partial 16 rises {:.1} dB", last.1 - first);
}

#[test]
fn velocity_spans_a_wide_dynamic_range_set_by_dynamics() {
    let range = |d: f32| {
        let soft = peak(&run(&[("dynamics", d)], 60.0, 0.1, 0.3));
        let loud = peak(&run(&[("dynamics", d)], 60.0, 1.0, 0.3));
        db(loud / soft)
    };
    let (narrow, normal, wide) = (range(0.0), range(0.6), range(1.0));
    assert!(normal > 14.0 && wide > 28.0, "{normal:.1} / {wide:.1} dB");
    assert!(narrow < normal - 4.0 && wide > normal + 4.0, "{narrow:.1} / {normal:.1} / {wide:.1} dB");
}

#[test]
fn every_key_peaks_near_minus_6_dbfs_at_full_velocity() {
    for key in (21..=108).step_by(7) {
        let x = run(&[], key as f32, 1.0, 0.5);
        let p = db(peak(&x));
        assert!((-10.0..=-3.0).contains(&p), "key {key}: {p:.1} dBFS");
    }
}

#[test]
fn the_fundamental_rings_as_long_as_the_table_says() {
    for key in [33.0f32, 60.0, 84.0] {
        // in tune, a key's strings move as one and the bridge takes its share from each
        let t60 = KeyModel::new(0, key).t60 / (1.0 + BRIDGE_LOSS * (strings_for(key) - 1) as f32);
        let (t1, t2) = (0.5, 0.5 + (t60 / 3.0).min(4.0));
        let x = run(&[("stretch", 0.0), ("unison", 0.0)], key, 0.6, t2 + 1.0);
        let f0 = note_hz(key);
        let fall = db(amp_at(&x, t1, f0) / amp_at(&x, t2, f0));
        let got = 60.0 * (t2 - t1) / fall;
        assert!((got / t60 - 1.0).abs() < 0.2, "key {key}: T60 {got:.2} s, table {t60:.2} s");
    }
    // and Sustain scales it
    let x = run(&[("stretch", 0.0), ("unison", 0.0), ("decay", 2.0)], 24.0, 0.6, 6.0);
    let f0 = note_hz(24.0);
    let got = 60.0 * 4.0 / db(amp_at(&x, 0.5, f0) / amp_at(&x, 4.5, f0));
    let t60 = 2.0 * KeyModel::new(0, 24.0).t60;
    assert!((got / t60 - 1.0).abs() < 0.2, "Sustain 2: T60 {got:.2} s, want {t60:.2} s");
}

#[test]
fn high_partials_die_faster_than_the_fundamental() {
    let x = run(&[("stretch", 0.0), ("unison", 0.0)], 45.0, 1.0, 3.0);
    let (f0, key) = (note_hz(45.0), KeyModel::new(0, 45.0));
    let fall = |n: usize| db(amp_at(&x, 0.3, f0 * key.ratio(n)) / amp_at(&x, 1.8, f0 * key.ratio(n)));
    // (by less than on one string: the bridge takes the same share from every partial)
    assert!(fall(12) > 1.5 * fall(1), "partial 12 falls {:.1} dB, partial 1 {:.1} dB", fall(12), fall(1));
}

#[test]
fn a_released_key_is_damped_but_the_top_octaves_ring_on() {
    let before = |x: &[f32]| rms(&x[secs(0.4)..secs(0.5)]);
    let after = |x: &[f32]| rms(&x[secs(0.9)..secs(1.0)]);
    let (x, e) = run_released(&[], 60.0, 0.8, 0.5, 1.5);
    assert!(db(after(&x) / before(&x)) < -50.0, "C4 falls {:.1} dB", db(after(&x) / before(&x)));
    assert!(e.finished(0));
    // a firmer damper stops it sooner
    let quick = |d: f32| {
        let (x, _) = run_released(&[("damper", d)], 60.0, 0.8, 0.5, 0.7);
        db(rms(&x[secs(0.6)..secs(0.65)]) / before(&x))
    };
    assert!(quick(1.0) < quick(0.0) - 10.0, "Damper 1 {:.1} dB, Damper 0 {:.1} dB", quick(1.0), quick(0.0));
    // keys from 89 up have no damper
    let (held, _) = run_calls(&[], 96.0, 0.8, 1.5, 32);
    let (released, _) = run_released(&[], 96.0, 0.8, 0.5, 1.5);
    assert_eq!(held, released);
}

#[test]
fn the_note_starts_on_its_first_sample_without_a_click() {
    let x = run(&[], 60.0, 1.0, 0.05);
    assert!(x[0] != 0.0, "the hammer meets the string at once");
    assert!(x[0].abs() < 0.01, "{}", x[0]);
    assert!(max_step(&x) < 0.1, "{}", max_step(&x));
}

#[test]
fn the_call_size_changes_nothing() {
    let (a, _) = run_calls(&[], 45.0, 0.9, 1.0, 32);
    for call in [1, 7, 100] {
        let (b, _) = run_calls(&[], 45.0, 0.9, 1.0, call);
        let diff = a.iter().zip(&b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(diff < 1e-6, "calls of {call}: {diff:e}");
    }
}

#[test]
fn a_reused_voice_sounds_like_a_fresh_one() {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let (old, new) = (ctx(30.0, 1.0, &[]), ctx(72.0, 0.7, &[]));
    let (mut x, mut y) = ([0.0f32; 32], [0.0f32; 32]);
    e.start(0, &old);
    for _ in 0..200 {
        e.render(0, &old, &mut x, &mut y);
    }
    e.start(0, &new);
    let mut again = Vec::new();
    while again.len() < secs(0.5) {
        e.render(0, &new, &mut x, &mut y);
        again.extend(x.iter().zip(&y).map(|(a, b)| a + b));
    }
    let fresh = run(&[], 72.0, 0.7, 0.5);
    assert_eq!(again[..fresh.len()], fresh[..]);
}

#[test]
fn the_part_leaves_loudness_to_the_engine() {
    let st = s(&[]);
    let loud = peak(&play(&st, &[on(0, 60, 1.0)], 0.3));
    let soft = peak(&play(&st, &[on(0, 60, 0.3)], 0.3));
    let own = db(peak(&run_body(&[], 60.0, 1.0, 0.3).0) / peak(&run_body(&[], 60.0, 0.3, 0.3).0));
    assert!((db(loud / soft) - own).abs() < 0.5, "part {:.1} dB, engine {own:.1} dB", db(loud / soft));
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[]);
            st.parts[0].macros[i] = v;
            for note in [21u8, 60, 108, 127] {
                let x = play(&st, &[on(0, note, 1.0)], 1.0);
                assert!(x.iter().all(|v| v.is_finite()), "{} at {v}, note {note}", spec.id);
                assert!(peak(&x) < 1.0, "{} at {v}, note {note}: peak {:.2}", spec.id, peak(&x));
            }
        }
    }
}

#[test]
fn a_dying_string_settles_to_exact_silence() {
    let (_, e) = run_released(&[], 40.0, 1.0, 0.3, 3.0);
    assert!(e.finished(0));
    let (x, _) = run_calls(&[], 100.0, 1.0, 20.0, 32);
    assert!(x[secs(19.0)..].iter().all(|v| v.abs() < 1e-6));
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Ivory;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 4.0 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

/// The fundamental's fall (dB per second) between `a` and `b` seconds, from quarter-
/// second windows.
fn fall_rate(x: &[f32], hz: f32, a: f32, b: f32) -> f32 {
    let at = |t: f32| partial(&x[secs(t)..secs(t + 0.25)], hz);
    db(at(a) / at(b)) / (b - a)
}

#[test]
fn keys_have_one_two_or_three_strings_and_the_soft_pedal_misses_one() {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    for (key, want) in [(24.0, (1, 1)), (40.0, (2, 2)), (60.0, (3, 3))] {
        e.start(0, &ctx(key, 0.5, &[]));
        assert_eq!(e.strings(0), want, "key {key}");
    }
    e.start(0, &ctx(60.0, 0.5, &[("soft", 1.0)]));
    assert_eq!(e.strings(0), (3, 2));
    e.start(0, &ctx(24.0, 0.5, &[("soft", 1.0)]));
    assert_eq!(e.strings(0), (1, 1), "one string can't be missed");
}

#[test]
fn mistuned_unisons_decay_twice_over() {
    let f0 = note_hz(60.0);
    let x = run(&[("stretch", 0.0), ("unison", 1.0)], 60.0, 0.8, 5.5);
    let (prompt, after) = (fall_rate(&x, f0, 0.05, 0.55), fall_rate(&x, f0, 2.0, 5.0));
    assert!(prompt > 2.0 * after, "prompt {prompt:.1} dB/s, aftersound {after:.1} dB/s");
    // in tune, the strings move as one: one rate throughout
    let x = run(&[("stretch", 0.0), ("unison", 0.0)], 60.0, 0.8, 5.5);
    let (prompt, after) = (fall_rate(&x, f0, 0.05, 0.55), fall_rate(&x, f0, 2.0, 5.0));
    assert!((prompt / after - 1.0).abs() < 0.15, "prompt {prompt:.1} dB/s, aftersound {after:.1} dB/s");
}

#[test]
fn wider_unisons_leave_a_longer_aftersound() {
    let late = |u: f32| rms(&run(&[("unison", u)], 60.0, 0.8, 5.0)[secs(4.0)..]);
    assert!(db(late(2.0) / late(0.0)) > 6.0, "{:.1} dB", db(late(2.0) / late(0.0)));
}

#[test]
fn a_single_string_has_no_unison() {
    assert_eq!(run(&[("unison", 0.0)], 24.0, 0.8, 1.0), run(&[("unison", 3.0)], 24.0, 0.8, 1.0));
}

#[test]
fn the_soft_pedal_is_quieter_and_darker() {
    let (f0, key) = (note_hz(60.0), KeyModel::new(0, 60.0));
    let tone = |x: &[f32]| db(partial(&x[..secs(0.3)], f0 * key.ratio(12)) / partial(&x[..secs(0.3)], f0));
    let open = run(&[("unison", 0.0)], 60.0, 0.8, 0.5);
    let soft = run(&[("unison", 0.0), ("soft", 1.0)], 60.0, 0.8, 0.5);
    assert!(db(peak(&soft) / peak(&open)) < -1.0, "{:.1} dB", db(peak(&soft) / peak(&open)));
    assert!(tone(&soft) < tone(&open) - 2.0, "partial 12: {:.1} -> {:.1} dB", tone(&open), tone(&soft));
}

#[test]
fn every_key_stays_bounded_at_the_widest_unison() {
    for key in 21..=108 {
        let x = run(&[("unison", 3.0)], key as f32, 1.0, 0.5);
        assert!(x.iter().all(|v| v.is_finite()) && peak(&x) < 1.0, "key {key}: {:.2}", peak(&x));
    }
}

/// The frequency of the strongest bin between `lo` and `hi` Hz.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    k as f32 * SR / n as f32
}

/// The body alone, answering a force impulse at the bass bridge: left and right.
fn body_impulse(set: &[(&str, f32)], seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let (mut l, mut r) = (vec![0.0f32; secs(seconds)], vec![0.0f32; secs(seconds)]);
    l[0] = 1.0;
    // the body alone: no sympathetic strings
    let mut m = macros(set);
    m[index("resonance")] = 0.0;
    e.body_run(&m, &mut l, &mut r);
    (l, r)
}

#[test]
fn the_body_rings_at_its_modes() {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    for model in [0.0f32, 2.0] {
        let modes = e.body_modes(model as usize).to_vec();
        assert!(modes.len() > 25, "{} modes", modes.len());
        let (l, _) = body_impulse(&[("model", model), ("body", 1.0)], 2.0);
        // after the direct click, the lowest band rings at one of the board's modes
        let hz = peak_in(&l[secs(0.05)..], 30.0, 200.0);
        let near = modes.iter().map(|m| (hz / m).ln().abs()).fold(f32::MAX, f32::min);
        assert!(near < 0.02, "piano {model}: rings at {hz:.1} Hz, the modes are {:?}", &modes[..6]);
    }
}

#[test]
fn each_mic_hears_the_bass_and_the_treble_on_its_own_sides() {
    let side = |mic: f32, keys: &[f32]| {
        let mut sum = 0.0;
        for &key in keys {
            let (l, r) = run_body(&[("mic", mic)], key, 0.8, 0.5);
            sum += db(rms(&l) / rms(&r));
        }
        sum / keys.len() as f32
    };
    let (bass, treble) = ([21.0, 26.0, 31.0, 36.0], [96.0, 100.0, 104.0, 108.0]);
    for mic in [0.0, 1.0] {
        assert!(side(mic, &bass) > 3.0 && side(mic, &treble) < -3.0, "mic {mic}: bass {:.1} dB, treble {:.1} dB", side(mic, &bass), side(mic, &treble));
    }
    // the audience sees the piano from the other side
    assert!(side(2.0, &bass) < -1.0 && side(2.0, &treble) > 1.0, "audience: bass {:.1} dB, treble {:.1} dB", side(2.0, &bass), side(2.0, &treble));
}

#[test]
fn the_soundboard_lengthens_the_ring() {
    let tail = |sb: f32| {
        let (l, r) = body_impulse(&[("body", sb)], 1.0);
        rms(&l[secs(0.2)..secs(0.6)]) + rms(&r[secs(0.2)..secs(0.6)])
    };
    assert!(db(tail(1.0) / tail(0.0)) > 10.0, "{:.1} dB", db(tail(1.0) / tail(0.0)));
}

#[test]
fn the_open_lid_is_brighter_and_louder() {
    let (f0, key) = (note_hz(48.0), KeyModel::new(0, 48.0));
    let set = |lid: f32| [("lid", lid), ("stretch", 0.0), ("unison", 0.0)];
    let (closed, _) = run_body(&set(0.0), 48.0, 0.8, 0.5);
    let (open, _) = run_body(&set(2.0), 48.0, 0.8, 0.5);
    let high = |x: &[f32]| db(partial(x, f0 * key.ratio(20)) / partial(x, f0));
    assert!(high(&open) > high(&closed) + 5.0, "partial 20: closed {:.1}, open {:.1} dB", high(&closed), high(&open));
    assert!(peak(&open) > peak(&closed));
}

#[test]
fn every_key_peaks_near_minus_6_dbfs_through_the_body() {
    for key in (21..=108).step_by(7) {
        let (l, r) = run_body(&[], key as f32, 1.0, 0.5);
        let p = db(peak(&l).max(peak(&r)));
        assert!((-11.0..=-2.0).contains(&p), "key {key}: {p:.1} dBFS");
    }
}

#[test]
fn the_body_adds_no_delay() {
    let x = play(&s(&[]), &[on(0, 60, 1.0)], 0.01);
    assert!(x[0] != 0.0);
}

#[test]
fn the_body_rings_on_after_the_voices_then_stops() {
    let mut st = s(&[("body", 1.0)]);
    st.parts[0].amp.release = 0.005;
    let x = play(&st, &[on(0, 40, 1.0), off(secs(0.2) as u32, 40)], 8.0);
    // the damper stops the strings; the board (and the undamped top strings) ring on
    let after = rms(&x[secs(0.25)..secs(0.3)]);
    assert!(db(after) > -90.0, "{:.1} dB", db(after));
    // and then the part stops calling it: exact silence
    assert!(x[secs(7.0)..].iter().all(|&v| v == 0.0));
}

#[test]
fn changing_the_mic_does_not_click() {
    let mut synth = Synth::new(SR, BLOCK);
    let a = render(&mut synth, &s(&[("mic", 0.0)]), &[on(0, 50, 1.0)], 0.5);
    let b = render(&mut synth, &s(&[("mic", 1.0)]), &[], 0.1);
    let tail = &a[a.len() - 64..];
    let jump = (b[0] - tail[63]).abs();
    assert!(jump < 4.0 * max_step(tail) + 1e-3, "jump {jump:.4}, steps {:.4}", max_step(tail));
}

fn pedal_at(t: f32, depth: f32) -> synth_core::Event {
    synth_core::Event::new(secs(t) as u32, synth_core::Msg::Sustain { channel: 0, depth })
}

fn off_at(t: f32, note: u8, velocity: f32) -> synth_core::Event {
    synth_core::Event::new(secs(t) as u32, synth_core::Msg::NoteOff { channel: 0, note, velocity })
}

#[test]
fn the_pedal_holds_a_released_note_and_letting_it_up_damps_it() {
    let x = play(&s(&[]), &[pedal_at(0.0, 1.0), on(0, 60, 0.8), off_at(0.3, 60, 0.5), pedal_at(1.0, 0.0)], 1.6);
    let held = play(&s(&[]), &[on(0, 60, 0.8)], 1.0);
    let at = |x: &[f32], a: f32| rms(&x[secs(a)..secs(a + 0.1)]);
    // the key is up but the pedal holds it like a held key
    assert!(db(at(&x, 0.9) / at(&held, 0.9)).abs() < 1.5, "{:.1} dB", db(at(&x, 0.9) / at(&held, 0.9)));
    assert!(db(at(&x, 1.4) / at(&x, 0.9)) < -40.0, "damped: {:.1} dB", db(at(&x, 1.4) / at(&x, 0.9)));
}

#[test]
fn half_pedalling_damps_part_way() {
    let after = |d: f32| {
        let x = play(&s(&[]), &[pedal_at(0.0, d), on(0, 60, 0.8), off_at(0.3, 60, 0.5)], 0.8);
        db(rms(&x[secs(0.6)..secs(0.7)]) / rms(&x[secs(0.2)..secs(0.3)]))
    };
    let (up, half, down) = (after(0.0), after(0.5), after(1.0));
    assert!(up < half - 6.0 && half < down - 10.0, "up {up:.1}, half {half:.1}, down {down:.1} dB");
}

#[test]
fn bass_dampers_take_longer_than_treble_ones() {
    let fall = |key: u8| {
        let x = play(&s(&[]), &[on(0, key, 0.8), off_at(0.5, key, 0.5)], 0.8);
        db(rms(&x[secs(0.45)..secs(0.5)]) / rms(&x[secs(0.65)..secs(0.7)]))
    };
    assert!(fall(36) < fall(72) - 10.0, "36: {:.1} dB, 72: {:.1} dB", fall(36), fall(72));
}

#[test]
fn a_quick_release_lands_the_damper_sooner() {
    let soon = |v: f32| {
        let x = play(&s(&[]), &[on(0, 60, 0.8), off_at(0.5, 60, v)], 0.6);
        db(rms(&x[secs(0.53)..secs(0.54)]) / rms(&x[secs(0.48)..secs(0.5)]))
    };
    assert!(soon(1.0) < soon(0.1) - 2.0, "fast {:.1} dB, slow {:.1} dB", soon(1.0), soon(0.1));
}

#[test]
fn a_silently_held_key_rings_in_sympathy() {
    // pressed too slowly to throw its hammer, a key makes no sound of its own (with the
    // action's noises off: the key still bumps the keybed)
    let silent = play(&s(&[("mechanics", 0.0)]), &[on(0, 48, 0.01)], 0.5);
    assert_eq!(peak(&silent), 0.0);
    // but its strings, free of their damper, answer C4 at C3's second partial
    let f = note_hz(60.0);
    let after = |held: bool| {
        let mut ev = vec![on(secs(0.1) as u32, 60, 1.0), off_at(0.4, 60, 0.5)];
        if held {
            ev.push(on(0, 48, 0.01));
        }
        let x = play(&s(&[]), &ev, 1.3);
        band_peak(&x[secs(0.8)..secs(1.3)], f * 0.98, f * 1.05)
    };
    assert!(db(after(true) / after(false).max(1e-12)) > 20.0, "{:.1} dB", db(after(true) / after(false).max(1e-12)));
}

#[test]
fn the_pedal_adds_a_halo_as_large_as_resonance() {
    let halo = |res: f32| {
        // (no Mechanics: the pedal's own thump is not the halo)
        let set = s(&[("resonance", res), ("mechanics", 0.0)]);
        let held = play(&set, &[on(0, 60, 0.8)], 2.0);
        let pedal = play(&set, &[pedal_at(0.0, 1.0), on(0, 60, 0.8)], 2.0);
        db(rms(&pedal[secs(1.0)..]) / rms(&held[secs(1.0)..]))
    };
    assert_eq!(halo(0.0), 0.0);
    assert!(halo(1.0) > 1.5 && halo(1.0) > halo(0.5) + 0.5, "Resonance 0.5: {:.2} dB, 1: {:.2} dB", halo(0.5), halo(1.0));
}

#[test]
fn a_restruck_string_keeps_its_motion_without_a_click() {
    let again = play(&s(&[]), &[on(0, 60, 0.6), on(secs(0.5) as u32, 60, 0.6)], 0.8);
    let fresh = play(&s(&[]), &[on(0, 60, 0.6)], 0.3);
    let step = max_step(&again[secs(0.5) - 2..secs(0.5) + 200]);
    assert!(step < 2.0 * max_step(&fresh[..200]), "step {step:.4}");
    // one set of strings, already moving: no quieter than a fresh strike, and no double
    let (a, f) = (rms(&again[secs(0.5)..secs(0.7)]), rms(&fresh[..secs(0.2)]));
    assert!(db(a / f) > -1.0 && db(a / f) < 4.0, "{:.1} dB", db(a / f));
}

#[test]
fn the_knock_adds_a_phantom_partial_that_grows_faster_than_the_note() {
    // the string's stretch pulls on itself along its length: the square of the motion,
    // heard through the longitudinal resonance, puts energy at sums of partials (2 f8
    // here, which no transverse partial shares)
    let (f0, key) = (note_hz(33.0), KeyModel::new(0, 33.0));
    let phantom = 2.0 * f0 * key.ratio(8);
    let at = |knock: f32, velocity: f32| {
        let x = run(&[("stretch", 0.0), ("unison", 0.0), ("character", 0.0), ("phantom", knock)], 33.0, velocity, 0.6);
        let w = &x[secs(0.05)..secs(0.55)];
        (partial(w, phantom), partial(w, f0))
    };
    let (none, _) = at(0.0, 1.0);
    let (loud, note_loud) = at(1.0, 1.0);
    let (soft, note_soft) = at(1.0, 0.4);
    assert!(db(loud / none) > 12.0, "Knock adds {:.1} dB at 2 f8", db(loud / none));
    let growth = db(loud / soft) / db(note_loud / note_soft);
    assert!(growth > 1.7, "the phantom grows {growth:.2} dB per dB of the note");
}

/// The Mechanics noises alone: the same events at Mechanics 1, less Mechanics 0.
fn mechanics_alone(events: &[synth_core::Event], seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let quiet = play(&s(&[("mechanics", 0.0)]), events, seconds);
    let noisy = play(&s(&[("mechanics", 1.0)]), events, seconds);
    let noise = quiet.iter().zip(&noisy).map(|(a, b)| b - a).collect();
    (quiet, noise)
}

#[test]
fn a_key_knocks_on_the_keybed_and_its_damper_lands_with_a_brush() {
    let (note, noise) = mechanics_alone(&[on(0, 60, 0.2), off_at(0.5, 60, 1.0)], 0.8);
    let onset = secs(0.04);
    let thump = db(peak(&noise[..onset]) / peak(&note[..onset]));
    assert!((-35.0..-15.0).contains(&thump), "the keybed {thump:.1} dB under a soft note");
    assert!(band_peak(&noise[..onset], 50.0, 250.0) > 4.0 * band_peak(&noise[..onset], 1000.0, 8000.0), "and low");
    let (a, b) = (secs(0.5), secs(0.58));
    let brush = db(rms(&noise[a..b]) / rms(&note[a..b]));
    assert!(brush > -25.0, "the damper's felt {brush:.1} dB under the dying note");
    assert!(band_peak(&noise[a..b], 1500.0, 4000.0) > band_peak(&noise[a..b], 50.0, 500.0), "and bright");
    assert!(rms(&noise[secs(0.1)..secs(0.45)]) < 1e-3 * rms(&note[secs(0.1)..secs(0.45)]), "nothing while the key is held");
}

#[test]
fn the_pedal_thumps_only_with_mechanics() {
    let events = [pedal_at(0.1, 1.0), pedal_at(0.6, 0.0)];
    let silent = play(&s(&[("mechanics", 0.0)]), &events, 1.0);
    assert!(silent.iter().all(|&x| x == 0.0), "no Mechanics, no sound");
    let thump = play(&s(&[("mechanics", 1.0)]), &events, 1.0);
    assert!(db(peak(&thump)) > -55.0, "the pedal at {:.1} dBFS", db(peak(&thump)));
    assert!(thump[..secs(0.1)].iter().all(|&x| x == 0.0), "and on its event");
    assert!(rms(&thump[secs(0.95)..]) < 1e-5, "then gone");
}

#[test]
fn character_makes_each_key_its_own() {
    let mut e = Ivory::default();
    e.reset(SR, 256);
    let off = |character: f32, key: u8| {
        let x = run(&[("unison", 0.0), ("character", character)], key as f32, 0.6, 2.0);
        let want = note_hz(key as f32 + e.stretch_cents(0, key) / 100.0);
        cents(peak_near(&x, want), want)
    };
    let even: Vec<f32> = (57..=69).map(|k| off(0.0, k)).collect();
    assert!(even.iter().all(|c| c.abs() < 0.5), "Character 0 keeps every key on the curve: {even:.2?}");
    let worn: Vec<f32> = (57..=69).map(|k| off(1.0, k)).collect();
    assert!(worn.iter().any(|c| c.abs() > 1.0), "Character 1 lets keys stray: {worn:.2?}");
    assert!(worn.iter().all(|c| c.abs() < 3.5), "but not far: {worn:.2?}");
}

#[test]
fn a_pedal_change_leaves_no_cloud_in_the_open_strings() {
    // the dampers falling for a moment must not charge every string: a damper stops a
    // string, it doesn't make the bridge drive it harder (D97)
    let chord = |t0: f32| (0..5).map(move |j| (t0 + 0.28 * j as f32, [36u8, 43, 48, 52, 55][j]));
    let mut events = vec![pedal_at(0.08, 1.0), pedal_at(2.0, 0.0), pedal_at(2.08, 1.0)];
    for (t, n) in chord(0.0).chain(chord(2.0)) {
        events.push(synth_core::Event::new(secs(t) as u32, synth_core::Msg::note_on(0, n, 0.6)));
        events.push(off_at(t + 0.35, n, 0.5));
    }
    events.sort_by_key(|e| e.time);
    let with = play(&s(&[("mechanics", 0.0)]), &events, 4.0);
    let without = play(&s(&[("mechanics", 0.0), ("resonance", 0.0)]), &events, 4.0);
    let w = secs(2.5)..secs(3.9);
    let added = db(rms(&with[w.clone()]) / rms(&without[w]));
    assert!(added < 1.0, "the open strings add {added:.1} dB after the pedal change");
}
