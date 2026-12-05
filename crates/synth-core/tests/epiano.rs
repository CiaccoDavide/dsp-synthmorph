//! The Tine (electric piano) engine, heard from outside: the pitch, velocity that
//! brightens the attack, bark that grows with velocity, the bell fading long before the
//! fundamental, notes ringing shorter up the keyboard, the damper's time, the pedal
//! holding a note until it lifts, Tine and Reed sounding different, and macros that
//! stay finite and under 0 dBFS.

mod common;
use common::*;
use synth_core::engines::epiano::{bell_ratio, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Event, Msg, Settings, Synth};

/// Part 1 on Tine with its defaults; the amp envelope holds and lets the damper end notes.
fn tine() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Epiano;
    p.macros = EngineKind::Epiano.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.15 };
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

fn cents(hz: f32, want: f32) -> f32 {
    1200.0 * (hz / want).log2()
}

/// The strongest partial between `lo` and `hi` Hz, refined by parabolic interpolation.
fn peak_in(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| (hz * n as f32 / SR) as usize;
    let k = (bin(lo)..=bin(hi)).max_by(|&a, &b| s[a].total_cmp(&s[b])).unwrap();
    let (a, b, c) = (s[k - 1].ln(), s[k].ln(), s[k + 1].ln());
    (k as f32 + 0.5 * (a - c) / (a - 2.0 * b + c)) * SR / n as f32
}

/// The spectral centroid of `x` in Hz, above 50 Hz.
fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &a) in s.iter().enumerate().skip((50.0 * n as f32 / SR) as usize) {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

/// The level in dB of 10 ms frames.
fn envelope(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.01)).map(|c| db(rms(c))).collect()
}

/// Harmonics 2 and 3 against the fundamental, in dB.
fn harmonics(x: &[f32], f0: f32) -> (f32, f32) {
    let h1 = db(partial(x, f0));
    (db(partial(x, 2.0 * f0)) - h1, db(partial(x, 3.0 * f0)) - h1)
}

fn pedal(time: f32, on: bool) -> Event {
    Event::new(secs(time) as u32, Msg::Sustain { channel: 0, on })
}

#[test]
fn a_note_sounds_at_its_pitch() {
    let out = play(&tine(), 69, 0.7, 1.2);
    let hz = peak_in(&out[secs(0.3)..secs(0.3) + 32_768], 420.0, 460.0);
    assert!(cents(hz, 440.0).abs() < 2.0, "{hz:.2} Hz");
}

#[test]
fn a_hard_note_is_at_least_an_octave_brighter_than_a_soft_one() {
    let c = |v: f32| centroid(&play(&tine(), 60, v, 0.3)[secs(0.01)..secs(0.01) + 8192]);
    let (soft, hard) = (c(0.3), c(1.0));
    assert!(hard > 2.0 * soft, "centroid {hard:.0} Hz at velocity 1, {soft:.0} Hz at 0.3");
}

#[test]
fn bark_grows_the_2nd_and_3rd_harmonics_with_velocity() {
    let mut s = tine();
    set(&mut s, "bark", 0.8);
    let f0 = note_hz(48.0);
    let h = |v: f32| harmonics(&play(&s, 48, v, 0.8)[secs(0.3)..secs(0.3) + 16_384], f0);
    let ((soft2, soft3), (hard2, hard3)) = (h(0.3), h(1.0));
    assert!(hard2 - soft2 >= 10.0, "the 2nd harmonic: {soft2:.1} dB soft, {hard2:.1} dB hard");
    assert!(hard3 - soft3 >= 10.0, "the 3rd harmonic: {soft3:.1} dB soft, {hard3:.1} dB hard");
}

#[test]
fn the_bell_fades_long_before_the_fundamental() {
    // the pickup clean (no Bark or offset), so no harmonic of the note masks the bell
    let mut s = tine();
    set(&mut s, "bark", 0.0);
    set(&mut s, "pickup", 0.0);
    let out = play(&s, 60, 0.8, 0.5);
    let (f0, bell) = (note_hz(60.0), note_hz(60.0) * bell_ratio(60.0));
    // 1024-sample windows centred on 20 ms and 300 ms
    let at = |t: f32, hz: f32| db(partial(&out[secs(t) - 512..secs(t) + 512], hz));
    let bell_drop = at(0.02, bell) - at(0.3, bell);
    let f0_drop = at(0.02, f0) - at(0.3, f0);
    assert!(bell_drop >= 20.0, "the bell falls only {bell_drop:.1} dB by 300 ms");
    assert!(f0_drop < 10.0, "the fundamental falls {f0_drop:.1} dB by 300 ms");
}

#[test]
fn high_notes_ring_shorter_than_low_ones() {
    // the time from the loudest frame to 40 dB under it
    let fall = |note: u8| {
        let e = envelope(&play(&tine(), note, 0.6, 7.0));
        let (top, at) = e.iter().enumerate().fold((f32::MIN, 0), |(m, i), (j, &d)| if d > m { (d, j) } else { (m, i) });
        let end = e[at..].iter().position(|&d| d < top - 40.0).unwrap_or(e.len() - at);
        end as f32 * 0.01
    };
    let (low, high) = (fall(48), fall(84));
    assert!(high < 0.5 * low, "40 dB down: {low:.2} s on C3, {high:.2} s on C6");
}

#[test]
fn the_damper_stops_a_note_in_seven_damper_times() {
    for damper in [0.05, 0.12, 0.4] {
        let mut s = tine();
        set(&mut s, "release", damper);
        // a long amp release, so the engine's damper is what ends the note
        s.parts[0].amp.release = 20.0;
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, &[on(0, 60, 0.5), off(secs(1.0) as u32, 60)], 1.0 + 10.0 * damper + 0.2);
        let e = envelope(&out);
        let held = e[99];
        let t = e[100..].iter().position(|&d| d < held - 60.0).expect("never 60 dB down") as f32 * 0.01;
        let want = 7.0 * damper;
        assert!((t / want - 1.0).abs() <= 0.3, "Damper {damper}: 60 dB down after {t:.3} s, want {want:.3}");
    }
}

#[test]
fn the_pedal_keeps_a_released_note_ringing_until_it_lifts() {
    let mut synth = Synth::new(SR, BLOCK);
    let events = [on(0, 60, 0.6), pedal(0.1, true), off(secs(0.3) as u32, 60), pedal(1.5, false)];
    let e = envelope(&render(&mut synth, &tine(), &events, 2.5));
    // under the pedal it rings on its own decay (C4 rings about 5 s), not the damper
    assert!(e[140] > e[25] - 20.0, "{:.1} dB at 0.25 s, {:.1} dB at 1.4 s", e[25], e[140]);
    // once the pedal lifts, the damper stops it
    assert!(e[230] < e[140] - 60.0, "{:.1} dB at 1.4 s, {:.1} dB at 2.3 s", e[140], e[230]);
}

#[test]
fn a_hard_barking_note_has_no_thump_below_30_hz() {
    // the lopsided pickup makes DC that grows with the note; it must not arrive as a thump
    let mut s = tine();
    for (id, v) in [("bark", 0.9), ("pickup", 0.35), ("hardness", 0.85)] {
        set(&mut s, id, v);
    }
    for model in [0.0, 1.0] {
        set(&mut s, "model", model);
        for note in [45u8, 57, 69] {
            let out = play(&s, note, 1.0, 0.5);
            // four 12 dB low-passes at 30 Hz (steep enough that A2's 55 Hz intermodulation
            // between its bell and its harmonics doesn't count)
            let mut f = [synth_core::dsp::svf::Svf::default(); 4];
            let k = synth_core::dsp::svf::damping(0.0);
            let low: Vec<f32> = out.iter().map(|&x| f.iter_mut().fold(x, |y, f| f.tick(y, 30.0, k, SR).lp)).collect();
            let under = db(peak(&out)) - db(peak(&low));
            assert!(under >= 30.0, "model {model}, note {note}: below 30 Hz is only {under:.1} dB under the peak");
        }
    }
}

#[test]
fn tine_and_reed_have_different_spectra() {
    let h2 = |model: f32| {
        let mut s = tine();
        set(&mut s, "model", model);
        // 1.4 s, fine enough to part the Reed's 2.01x mode from the pickup's 2nd
        // harmonic (they beat): the stronger of the two, against the fundamental
        let w = &play(&s, 48, 0.6, 1.8)[secs(0.3)..secs(0.3) + 65_536];
        let f0 = note_hz(48.0);
        db(band_peak(w, 1.97 * f0, 2.03 * f0)) - db(band_peak(w, 0.97 * f0, 1.03 * f0))
    };
    let (t, r) = (h2(0.0), h2(1.0));
    assert!((t - r).abs() > 6.0, "the 2nd harmonic is {t:.1} dB on Tine, {r:.1} dB on Reed");
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            for model in [0.0, 1.0] {
                let mut s = tine();
                set(&mut s, "model", model);
                s.parts[0].macros[i] = norm;
                for note in [24u8, 60, 108] {
                    let out = play(&s, note, 1.0, 0.4);
                    assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, model {model}, note {note}", spec.id);
                    assert!(peak(&out) < 1.0, "{} at {norm}, model {model}, note {note}: peak {}", spec.id, peak(&out));
                }
            }
        }
    }
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for model in [0.0, 1.0] {
        for note in [36u8, 60, 84] {
            let mut s = tine();
            set(&mut s, "model", model);
            let p = db(peak(&play(&s, note, 1.0, 0.8)));
            assert!((-12.0..=0.0).contains(&p), "model {model}, note {note}: {p:.1} dBFS");
        }
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &tine(), &[on(0, 57, 1.0), off(secs(0.4) as u32, 57)], 1.2);
    assert!(db(peak(&out[secs(0.6)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.6)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &tine(), &[on(0, 57, 1.0), off(secs(0.2) as u32, 57)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
