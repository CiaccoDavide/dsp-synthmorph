//! The Hammer (piano) engine: notes sound at their pitch from A0 to C8, the partials
//! stretch by the strings' stiffness and the tuning by Stretch, the strike point dips
//! the 8th partial, harder notes are brighter, multi-string notes decay fast then slow
//! and beat at their Unison, high notes die sooner, the damper stops notes up to E7 and
//! not above, the pedal holds a released note, the open strings answer (louder with the
//! pedal), the soundboard knocks, the soft pedal softens, a re-struck key keeps ringing,
//! the strike lands on its sample without a click, and a cluster at every macro's ends
//! stays finite and under full scale.

mod common;
use common::*;
use synth_core::engines::piano::{inharmonicity, m, partial_ratio, INFO};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Msg, Settings, Synth};

/// Part 1 on Hammer with the piano's amp envelope (sustain 1, a 20 s release, so the
/// engine's dampers shape the end); no stretch, unless `pairs` say otherwise.
fn piano(pairs: &[(usize, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Piano;
    p.macros = EngineKind::Piano.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 20.0 };
    p.voices = 32;
    for (i, v) in [(m::STRETCH, 0.0)].into_iter().chain(pairs.iter().copied()) {
        p.macros[i] = INFO.macros[i].unmap(v);
    }
    s
}

fn play(s: &Settings, events: &[Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

fn note(s: &Settings, n: u8, vel: f32, seconds: f32) -> Vec<f32> {
    play(s, &[on(0, n, vel)], seconds)
}

fn pedal(t: f32, on: bool) -> Event {
    Event::new(secs(t) as u32, Msg::Sustain { channel: 0, on })
}

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The amplitude of the component at exactly `hz` (a Hann-windowed projection).
fn amp_at(x: &[f32], hz: f32) -> f32 {
    let n = x.len();
    let (mut re, mut im, mut wsum) = (0.0f64, 0.0f64, 0.0f64);
    for (i, &v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos();
        let ph = std::f64::consts::TAU * hz as f64 * i as f64 / SR as f64;
        re += w * v as f64 * ph.cos();
        im += w * v as f64 * ph.sin();
        wsum += w;
    }
    (2.0 * (re * re + im * im).sqrt() / wsum) as f32
}

/// The frequency of the strongest component within ± `span` cents of `near`.
fn tone_hz(x: &[f32], near: f32, span: f32) -> f32 {
    let mut best = (near, 0.0);
    let mut c = -span;
    while c <= span {
        let f = near * (c / 1200.0).exp2();
        let a = amp_at(x, f);
        if a > best.1 {
            best = (f, a);
        }
        c += 0.25;
    }
    // refine around the best by a parabola through its neighbours
    let step = 0.25;
    let at = |c: f32| amp_at(x, best.0 * (c / 1200.0).exp2());
    let (a, b, d) = (at(-step), at(0.0), at(step));
    let off = 0.5 * (a - d) / (a - 2.0 * b + d);
    best.0 * ((off.clamp(-1.0, 1.0) * step) / 1200.0).exp2()
}

/// Level of the component at `hz` in frames of `frame` s, from `from` to `to`, in dB.
fn track(x: &[f32], hz: f32, frame: f32, from: f32, to: f32) -> Vec<f32> {
    let len = secs(frame);
    let mut out = Vec::new();
    let mut at = secs(from);
    while at + len <= secs(to).min(x.len()) {
        out.push(db(amp_at(&x[at..at + len], hz)));
        at += len;
    }
    out
}

/// RMS in dB over frames of `frame` seconds.
fn rms_track(x: &[f32], frame: f32) -> Vec<f32> {
    x.chunks(secs(frame)).map(|c| db(rms(c))).collect()
}

/// The slope (dB per frame) of a least-squares line through `y`.
fn slope(y: &[f32]) -> f32 {
    let n = y.len() as f32;
    let mx = (n - 1.0) / 2.0;
    let my = y.iter().sum::<f32>() / n;
    let (mut num, mut den) = (0.0, 0.0);
    for (i, &v) in y.iter().enumerate() {
        num += (i as f32 - mx) * (v - my);
        den += (i as f32 - mx).powi(2);
    }
    num / den
}

/// Peak-to-peak of what's left after a quadratic fit (the decay's own curve).
fn ripple(y: &[f32]) -> f32 {
    let n = y.len();
    // normal equations for a + b t + c t²
    let mut s = [0.0f64; 5];
    let mut r = [0.0f64; 3];
    for (i, &v) in y.iter().enumerate() {
        let t = i as f64 / n as f64;
        let mut p = 1.0;
        for k in 0..5 {
            s[k] += p;
            if k < 3 {
                r[k] += p * v as f64;
            }
            p *= t;
        }
    }
    let a = [[s[0], s[1], s[2]], [s[1], s[2], s[3]], [s[2], s[3], s[4]]];
    let det = |m: [[f64; 3]; 3]| m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0]) + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    let d = det(a);
    let solve = |col: usize| {
        let mut m = a;
        for row in 0..3 {
            m[row][col] = r[row];
        }
        det(m) / d
    };
    let (c0, c1, c2) = (solve(0), solve(1), solve(2));
    let res: Vec<f64> = y.iter().enumerate().map(|(i, &v)| {
        let t = i as f64 / n as f64;
        v as f64 - (c0 + c1 * t + c2 * t * t)
    }).collect();
    let (lo, hi) = res.iter().fold((f64::MAX, f64::MIN), |(a, b), &v| (a.min(v), b.max(v)));
    (hi - lo) as f32
}

/// The spectral centroid of `x`, in Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate() {
        num += v * k as f32 * SR / n as f32;
        den += v;
    }
    num / den.max(1e-12)
}

/// Energy between `lo` and `hi` Hz.
fn band_energy(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum()
}

fn f1(n: u8) -> f32 {
    synth_core::note_hz(n as f32)
}

#[test]
fn notes_sound_at_their_pitch_from_a0_to_c8() {
    for n in [21u8, 69, 108] {
        // the open strings sit a few cents off the note: leave them out here
        let x = note(&piano(&[(m::UNISON, 0.0), (m::RESONANCE, 0.0)]), n, 0.8, 1.0);
        let hz = tone_hz(&x[secs(0.1)..], f1(n), 20.0);
        assert!(cents(hz, f1(n)).abs() < 1.0, "note {n}: partial 1 at {hz:.3} Hz, {:.2} cents off", cents(hz, f1(n)));
    }
}

#[test]
fn the_partials_stretch_by_the_strings_stiffness() {
    let b = inharmonicity(0, 36.0);
    let x = note(&piano(&[(m::UNISON, 0.0), (m::STIFFNESS, 1.0), (m::RESONANCE, 0.0)]), 36, 0.9, 1.6);
    let x = &x[secs(0.15)..];
    for k in 1..=10 {
        if k == 8 {
            continue; // the strike point silences it
        }
        let want = f1(36) * partial_ratio(k as f32, b);
        let hz = tone_hz(x, want, 8.0);
        assert!(cents(hz, want).abs() < 3.0, "Stiffness 1: partial {k} at {:.1} cents from the formula", cents(hz, want));
    }
    let x = note(&piano(&[(m::UNISON, 0.0), (m::STIFFNESS, 0.0), (m::RESONANCE, 0.0)]), 36, 0.9, 1.6);
    let x = &x[secs(0.15)..];
    for k in [2, 5, 10] {
        let want = f1(36) * k as f32;
        let hz = tone_hz(x, want, 8.0);
        assert!(cents(hz, want).abs() < 2.0, "Stiffness 0: partial {k} at {:.1} cents from harmonic", cents(hz, want));
    }
}

#[test]
fn stretch_tunes_the_bass_flat_and_the_treble_sharp() {
    let s = piano(&[(m::UNISON, 0.0), (m::STRETCH, 1.0)]);
    let at = |n: u8| {
        let x = note(&s, n, 0.8, 1.2);
        cents(tone_hz(&x[secs(0.15)..], f1(n), 40.0), f1(n))
    };
    let (low, mid, high) = (at(24), at(69), at(100));
    assert!(high >= 15.0, "note 100 is only {high:.1} cents sharp");
    assert!(low <= -10.0, "note 24 is only {low:.1} cents flat");
    assert!(mid.abs() < 1.0, "note 69 is {mid:.1} cents off");
}

#[test]
fn the_strike_point_dips_the_8th_partial() {
    let b = inharmonicity(0, 48.0);
    let x = note(&piano(&[(m::UNISON, 0.0)]), 48, 0.9, 1.0);
    let x = &x[secs(0.2)..];
    let at = |k: f32| db(amp_at(x, f1(48) * partial_ratio(k, b)));
    let (p7, p8, p9) = (at(7.0), at(8.0), at(9.0));
    assert!(p8 <= 0.5 * (p7 + p9) - 15.0, "partial 8 at {p8:.1} dB, 7 and 9 at {p7:.1} and {p9:.1}");
}

#[test]
fn harder_notes_are_brighter() {
    let s = piano(&[(m::VELBRIGHT, 0.7)]);
    // after the knock, over the first 0.3 s of the ring
    let at = |vel: f32| centroid(&note(&s, 60, vel, 0.4)[secs(0.03)..secs(0.33)]);
    let (soft, hard) = (at(0.3), at(1.0));
    assert!((hard / soft).log2() >= 1.0, "the centroid rose only from {soft:.0} to {hard:.0} Hz");
}

#[test]
fn multi_string_notes_decay_fast_then_slow() {
    let x = note(&piano(&[(m::UNISON, 1.0), (m::RESONANCE, 0.0)]), 60, 0.8, 4.2);
    let y = track(&x, f1(60), 0.1, 0.0, 4.2);
    let early = -slope(&y[..5]) * 10.0;
    let late = -slope(&y[20..40]) * 10.0;
    assert!(early >= 2.0 * late, "note 60 falls {early:.1} dB/s early and {late:.1} dB/s late");
    // one string (note 28): one rate
    let x = note(&piano(&[(m::RESONANCE, 0.0)]), 28, 0.8, 4.2);
    let y = track(&x, f1(28), 0.1, 0.0, 4.2);
    let (early, late) = (-slope(&y[1..5]) * 10.0, -slope(&y[20..40]) * 10.0);
    assert!((early / late - 1.0).abs() <= 0.25, "note 28 falls {early:.1} dB/s early and {late:.1} dB/s late");
}

#[test]
fn unison_makes_the_strings_beat() {
    let b = inharmonicity(0, 60.0);
    let ripple_at = |u: f32| {
        let x = note(&piano(&[(m::UNISON, u), (m::RESONANCE, 0.0)]), 60, 0.8, 3.1);
        // from 1 s, once the prompt sound has gone (its fast fall would bend the fit)
        let hz = tone_hz(&x[secs(1.0)..secs(3.0)], f1(60) * partial_ratio(6.0, b), 10.0);
        ripple(&track(&x, hz, 0.05, 1.0, 3.0))
    };
    let (still, beating) = (ripple_at(0.0), ripple_at(3.0));
    assert!(still < 1.0, "Unison 0: partial 6 ripples {still:.2} dB");
    assert!(beating > 3.0, "Unison 3: partial 6 ripples only {beating:.2} dB");
}

#[test]
fn high_notes_die_sooner() {
    let t60 = |n: u8| {
        let x = note(&piano(&[(m::RESONANCE, 0.0)]), n, 0.8, 3.0);
        let y = track(&x, f1(n), 0.1, 1.0, 3.0);
        60.0 / (-slope(&y) * 10.0)
    };
    let (low, high) = (t60(36), t60(84));
    assert!(high <= low / 3.0, "T60 {high:.1} s at note 84 against {low:.1} s at note 36");
}

#[test]
fn the_damper_stops_a_note_and_the_top_notes_ring_on() {
    let damper = 0.08;
    let x = play(&piano(&[(m::DAMPER, damper)]), &[on(0, 60, 0.8), off(secs(1.0) as u32, 60)], 2.5);
    let y = rms_track(&x, 0.005);
    let at_release = y[(1.0 / 0.005) as usize - 2];
    let fall = y.iter().enumerate().skip((1.0 / 0.005) as usize).find(|&(_, &v)| v < at_release - 60.0).map(|(i, _)| i as f32 * 0.005 - 1.0);
    let want = damper * 6.9;
    let fall = fall.expect("note 60 never fell 60 dB");
    assert!((fall / want - 1.0).abs() <= 0.3, "note 60 fell 60 dB in {fall:.3} s, want {want:.3}");
    // note 96 has no damper: released, it rings on as if held
    let held = note(&piano(&[]), 96, 0.8, 1.6);
    let let_go = play(&piano(&[]), &[on(0, 96, 0.8), off(secs(1.0) as u32, 96)], 1.6);
    let d = db(rms(&let_go[secs(1.45)..secs(1.55)]) / rms(&held[secs(1.45)..secs(1.55)]));
    assert!(d > -3.0, "note 96 released fell {d:.1} dB below the held one");
}

#[test]
fn the_pedal_holds_a_released_note_until_it_lifts() {
    let x = play(&piano(&[]), &[pedal(0.0, true), on(10, 60, 0.8), off(secs(1.0) as u32, 60), pedal(1.5, false)], 2.5);
    let d = db(rms(&x[secs(1.45)..secs(1.5)]) / rms(&x[secs(0.95)..secs(1.0)]));
    assert!(d > -10.0, "under the pedal the note fell {d:.1} dB in 0.5 s");
    let after = db(rms(&x[secs(2.2)..secs(2.25)]) / rms(&x[secs(1.45)..secs(1.5)]));
    assert!(after < -60.0, "after pedal-up it fell only {after:.1} dB");
}

#[test]
fn the_open_strings_answer_louder_with_the_pedal() {
    // the shimmer alone is the difference between Resonance 0.5 and 0 (the rest is identical)
    let shimmer = |with_pedal: bool| {
        let ev = |r: f32| {
            let mut e = vec![on(0, 60, 0.8)];
            if with_pedal {
                e.insert(0, pedal(0.0, true));
            }
            play(&piano(&[(m::RESONANCE, r)]), &e, 1.2)
        };
        let (a, b) = (ev(0.5), ev(0.0));
        let diff: Vec<f32> = a.iter().zip(&b).map(|(p, q)| p - q).collect();
        rms(&diff[secs(0.95)..secs(1.05)])
    };
    let (up, down) = (shimmer(false), shimmer(true));
    assert!(db(down / up) >= 5.0, "the shimmer is only {:.1} dB louder with the pedal", db(down / up));
}

#[test]
fn resonance_adds_a_tail_on_the_notes_partials() {
    let b = inharmonicity(0, 48.0);
    let with = note(&piano(&[(m::RESONANCE, 1.0)]), 48, 0.8, 4.5);
    let without = note(&piano(&[(m::RESONANCE, 0.0)]), 48, 0.8, 4.5);
    let w = &with[secs(4.0)..secs(4.5)];
    let wo = &without[secs(4.0)..secs(4.5)];
    let d = db(rms(w) / rms(wo));
    assert!(d >= 6.0, "Resonance 1 adds only {d:.1} dB at 4 s");
    // and all of it lies within ±40 cents of the note's partials
    let diff: Vec<f32> = with.iter().zip(&without).map(|(p, q)| p - q).collect();
    let tail = &diff[secs(2.0)..secs(4.5)];
    let total = band_energy(tail, 20.0, 20_000.0);
    let near: f32 = (1..=8).map(|k| {
        let f = f1(48) * partial_ratio(k as f32, b);
        band_energy(tail, f * (-40.0f32 / 1200.0).exp2(), f * (40.0f32 / 1200.0).exp2())
    }).sum();
    assert!(near / total > 0.9, "only {:.0} % of the shimmer lies on the note's partials", 100.0 * near / total);
}

#[test]
fn the_soundboard_knocks_at_the_start_only() {
    let with = note(&piano(&[(m::BOARD, 1.0)]), 84, 0.9, 0.6);
    let without = note(&piano(&[(m::BOARD, 0.0)]), 84, 0.9, 0.6);
    let start = db((band_energy(&with[..2048], 80.0, 700.0) / band_energy(&without[..2048], 80.0, 700.0)).sqrt());
    assert!(start >= 10.0, "the knock adds only {start:.1} dB in 80-700 Hz");
    let later = db(rms(&with[secs(0.3)..secs(0.5)]) / rms(&without[secs(0.3)..secs(0.5)]));
    assert!(later.abs() <= 3.0, "after 300 ms the soundboard still changes the level by {later:.1} dB");
}

#[test]
fn the_soft_pedal_softens_the_strike() {
    let soft = play(&piano(&[]), &[Event::new(0, Msg::SoftPedal { channel: 0, on: true }), on(10, 64, 0.9)], 0.8);
    let normal = note(&piano(&[]), 64, 0.9, 0.8);
    let (cs, cn) = (centroid(&soft[secs(0.1)..]), centroid(&normal[secs(0.1)..]));
    assert!(cs < 0.85 * cn, "una corda: centroid {cs:.0} Hz against {cn:.0} Hz");
    let d = db(rms(&soft[secs(0.1)..]) / rms(&normal[secs(0.1)..]));
    assert!(d < -1.0, "una corda is only {d:.1} dB quieter");
}

#[test]
fn a_re_struck_key_keeps_its_ring() {
    // under the pedal, the old note still rings when the key is struck again softly: the
    // new strike adds to it, so it is never quieter than leaving the note to ring
    let ring = [pedal(0.0, true), on(10, 60, 0.9), off(secs(0.5) as u32, 60)];
    let mut again = ring.to_vec();
    again.push(on(secs(1.0) as u32, 60, 0.2));
    let (x, y) = (play(&piano(&[]), &again, 1.6), play(&piano(&[]), &ring, 1.6));
    for k in 0..12 {
        let a = secs(0.99) + k * secs(0.05);
        let d = db(rms(&x[a..a + secs(0.05)]) / rms(&y[a..a + secs(0.05)]));
        assert!(d > -1.0, "{:.2} s: the restruck note is {d:.1} dB under the ringing one", a as f32 / SR);
    }
    let step = max_step(&x[secs(0.99)..secs(1.03)]);
    let own = max_step(&y[secs(0.99)..secs(1.03)]);
    assert!(step < 1.5 * own + 0.002, "the restrike steps {step:.4}, the ring's own steps {own:.4}");
}

#[test]
fn a_strike_lands_on_its_sample_without_a_click() {
    let start = 1000;
    let x = play(&piano(&[]), &[on(start, 60, 1.0)], 0.3);
    let first = x.iter().position(|v| *v != 0.0).unwrap();
    assert_eq!(first, start as usize, "the note started at sample {first}");
    // a click would step harder in the first samples than the strike does once the
    // hammer has left the string (the contact lasts at most 4 ms)
    let s0 = start as usize;
    let onset = max_step(&x[s0..s0 + secs(0.005)]);
    let ring = max_step(&x[s0 + secs(0.005)..s0 + secs(0.025)]);
    assert!(onset < 1.2 * ring, "the strike steps {onset:.4}, its first ring {ring:.4}");
}

#[test]
fn a_cluster_at_every_macros_ends_stays_finite_and_under_full_scale() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            // at a chord preset's level (-12 dB): ten notes struck together sum about 10 dB
            // above one, so at the default level (-6 dB) one note at -11 dBFS would put the
            // cluster over full scale (D59)
            let mut s = piano(&[]);
            s.parts[0].level = 0.25;
            s.parts[0].macros[i] = end;
            let ev: Vec<Event> = (0..10).map(|k| on(0, 55 + k, 1.0)).collect();
            let x = play(&s, &ev, 0.5);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {end}: not finite", INFO.macros[i].name);
            assert!(peak(&x) < 1.0, "{} at {end}: peaks at {:.2} dBFS", INFO.macros[i].name, db(peak(&x)));
        }
    }
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    let mut s = Settings::default();
    s.parts[0].engine = EngineKind::Piano;
    s.parts[0].macros = EngineKind::Piano.default_macros();
    let x = play(&s, &[on(0, 57, 1.0)], 1.0);
    let p = db(peak(&x));
    assert!((-12.0..0.0).contains(&p), "one note peaks at {p:.1} dBFS");
}

#[test]
fn a_held_chord_is_cheap_and_its_tail_frees_the_voices() {
    // 32 voices in the densest range render a second of audio quickly (release build)
    let t = std::time::Instant::now();
    let ev: Vec<Event> = (0..32).map(|k| on(0, 47 + (k % 24) as u8 + 24 * (k / 24) as u8, 0.8)).collect();
    let _ = play(&piano(&[]), &ev, 1.0);
    let took = t.elapsed().as_secs_f32();
    assert!(took < 0.5, "32 voices took {took:.2} s for 1 s of audio");
    // a top note with no damper ends on its own and goes silent
    let x = play(&piano(&[]), &[on(0, 105, 0.8), off(secs(0.1) as u32, 105)], 8.0);
    assert!(db(peak(&x[secs(7.0)..])) < -90.0, "an undamped top note still sounds after 7 s");
}


