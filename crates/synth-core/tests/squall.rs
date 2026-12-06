//! Squall, by ear: the wind whistles at the note and the drops land on its harmonics,
//! the drops fall at the rate asked at any sample rate and start on the note's first
//! sample, the gust swells without repeating like an LFO and bends the wind, the thunder
//! sits below the note and claps on a hard note, Width spreads it, the storm passes on
//! release (wind first), and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::squall::{Squall, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Squall.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, velocity: f32, rate: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note as u8, velocity, played_velocity: velocity, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: rate, sustain: false, soft: false }
}

/// One voice through the engine at `rate` in 32-sample calls: (left, right, engine).
fn drive_at(set: &[(&str, f32)], note: f32, velocity: f32, rate: f32, seconds: f32, release: Option<f32>) -> (Vec<f32>, Vec<f32>, Squall) {
    let mut e = Squall::default();
    e.reset(rate, 256);
    let c = ctx(note, velocity, rate, set);
    e.start(0, &c);
    let total = (seconds * rate) as usize;
    let (mut lo, mut ro) = (Vec::with_capacity(total + 32), Vec::with_capacity(total + 32));
    let mut held = true;
    while lo.len() < total {
        if held && release.is_some_and(|t| lo.len() as f32 >= t * rate) {
            e.release(0);
            held = false;
        }
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        lo.extend_from_slice(&l);
        ro.extend_from_slice(&r);
    }
    lo.truncate(total);
    ro.truncate(total);
    (lo, ro, e)
}

fn drive(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    drive_at(set, note, 0.7, SR, seconds, None).0
}

const WIND_ONLY: [(&str, f32); 2] = [("rain", 0.0), ("thunder", 0.0)];

fn with(base: &[(&str, f32)], more: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v: Vec<(&'static str, f32)> = base.iter().map(|&(k, x)| (INFO.macros[index(k)].id, x)).collect();
    v.extend(more.iter().map(|&(k, x)| (INFO.macros[index(k)].id, x)));
    v
}

/// The power-weighted centre of the spectrum between `lo` and `hi` Hz: a band of noise
/// has no single stable peak, so this is its pitch.
fn centre(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    let (mut w, mut f) = (0.0, 0.0);
    for (k, v) in s.iter().enumerate().take(bin(hi) + 1).skip(bin(lo)) {
        w += v * v;
        f += v * v * k as f32 * SR / n as f32;
    }
    f / w
}

/// The energy between `lo` and `hi` Hz.
fn band(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    s[bin(lo)..=bin(hi)].iter().map(|v| v * v).sum()
}

#[test]
fn the_wind_whistles_at_the_note() {
    let set = with(&WIND_ONLY, &[("howl", 1.0), ("gust", 0.0), ("bend", 0.0)]);
    let x = drive(&set, 57.0, 3.0);
    let x = &x[secs(0.5)..];
    let hz = centre(x, 180.0, 260.0);
    assert!((1200.0 * (hz / 220.0).log2()).abs() < 10.0, "{hz:.1} Hz");
    let share = band(x, 210.0, 230.0) / band(x, 100.0, 2000.0);
    assert!(share >= 0.3, "210–230 Hz holds {:.0} % of 100 Hz–2 kHz", share * 100.0);
}

#[test]
fn every_drop_lands_on_a_harmonic() {
    let set = [("wind", 0.0), ("thunder", 0.0), ("harmonics", 8.0), ("intensity", 1.0), ("drops", 200.0)];
    let (_, _, e) = drive_at(&set, 45.0, 0.7, SR, 3.0, None);
    let f0 = note_hz(45.0);
    assert!(e.drops().len() > 300);
    let mut seen = [false; 9];
    for &(_, _, hz) in e.drops() {
        let k = (hz / f0).round();
        assert!((1.0..=8.0).contains(&k) && (hz / (k * f0) - 1.0).abs() < 0.001, "a drop at {hz:.2} Hz");
        seen[k as usize] = true;
    }
    assert!(seen[1..].iter().all(|&s| s), "every harmonic gets drops: {seen:?}");
}

#[test]
fn drops_on_the_first_harmonic_sound_the_note() {
    // sparse, long drops: each restarts its ring at a random moment, so many short
    // rings would smear the line
    let x = drive(&[("wind", 0.0), ("thunder", 0.0), ("harmonics", 1.0), ("drops", 20.0), ("ring", 0.2), ("intensity", 1.0)], 57.0, 3.0);
    // the line's centre: rings restarting at random moments make the single strongest
    // bin wander by a couple of hertz
    let hz = centre(&x[secs(0.2)..], 205.0, 235.0);
    assert!((1200.0 * (hz / 220.0).log2()).abs() < 10.0, "{hz:.1} Hz");
}

fn count(rate: f32, intensity: f32) -> usize {
    let set = [("drops", 50.0), ("intensity", intensity), ("gust", 0.0)];
    drive_at(&set, 60.0, 0.7, rate, 10.0, None).2.drops().len()
}

#[test]
fn drops_fall_at_the_rate_asked() {
    let full = count(SR, 1.0);
    assert!((450..=550).contains(&full), "{full} drops in 10 s at 50 a second");
    let half = count(SR, 0.5);
    assert!((half as f32 / full as f32 - 0.5).abs() < 0.05, "{half} at Intensity 0.5 against {full}");
    let (low, high) = (count(44_100.0, 1.0), count(96_000.0, 1.0));
    assert!((low as f32 / high as f32 - 1.0).abs() < 0.1, "{low} at 44.1 kHz, {high} at 96 kHz");
}

#[test]
fn the_first_drop_falls_on_the_notes_first_sample() {
    let (x, _, e) = drive_at(&[("wind", 0.0), ("thunder", 0.0)], 60.0, 0.7, SR, 0.1, None);
    assert_eq!(e.drops()[0].1, 0);
    let first = x.iter().position(|&v| v != 0.0).unwrap();
    assert!(first <= 1, "first sound at sample {first}");
}

/// The wind-only level in 50 ms windows, 1 to 6 s, in dB.
fn envelope(set: &[(&str, f32)], seconds: f32) -> Vec<f32> {
    let x = drive(set, 57.0, seconds);
    x[secs(1.0)..].chunks_exact(secs(0.05)).map(|c| db(rms(c))).collect()
}

fn std_dev(x: &[f32]) -> f32 {
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    (x.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / x.len() as f32).sqrt()
}

#[test]
fn the_gust_swells_the_wind_without_repeating() {
    let calm = envelope(&with(&WIND_ONLY, &[("gust", 0.0), ("howl", 0.0)]), 6.0);
    assert!(std_dev(&calm) < 1.0, "Gust 0 varies by {:.2} dB", std_dev(&calm));
    let gusty = with(&WIND_ONLY, &[("gust", 1.0), ("howl", 0.0), ("intensity", 0.0), ("gust_rate", 1.5)]);
    let env = envelope(&gusty, 6.0);
    assert!(std_dev(&env) > 4.0, "Gust 1 varies by {:.2} dB", std_dev(&env));
    // not an LFO: no strong repeat at any lag from 0.5 to 5 s (over 20 s, so a lag
    // of seconds has enough windows to judge)
    let env = envelope(&gusty, 21.0);
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let d: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let zero: f32 = d.iter().map(|v| v * v).sum();
    for lag in 10..d.len().min(100) {
        let c: f32 = d.iter().zip(&d[lag..]).map(|(a, b)| a * b).sum::<f32>() / zero * d.len() as f32 / (d.len() - lag) as f32;
        assert!(c <= 0.5, "autocorrelation {c:.2} at {:.2} s", lag as f32 * 0.05);
    }
}

/// The wind's pitch over the gusts, in cents: the band's centre in its louder 100 ms
/// windows (within 12 dB of the loudest: in a lull the band is too faint to read).
fn pitch_span(bend: f32) -> f32 {
    let set = with(&WIND_ONLY, &[("howl", 1.0), ("gust", 1.0), ("bend", bend), ("intensity", 0.3), ("gust_rate", 1.0)]);
    let x = drive(&set, 69.0, 8.0);
    let windows: Vec<&[f32]> = x[secs(0.5)..].chunks_exact(secs(0.1)).collect();
    let top = windows.iter().map(|w| rms(w)).fold(0.0, f32::max);
    let track: Vec<f32> = windows.iter().filter(|w| db(rms(w) / top) > -12.0).map(|w| 1200.0 * (centre(w, 330.0, 590.0) / 440.0).log2()).collect();
    track.iter().copied().fold(f32::MIN, f32::max) - track.iter().copied().fold(f32::MAX, f32::min)
}

/// The wind filter's centre as the engine runs it, over 6 s: its span in cents.
fn hook_span(bend: f32) -> f32 {
    let set = with(&WIND_ONLY, &[("gust", 1.0), ("bend", bend), ("intensity", 0.3), ("gust_rate", 1.0)]);
    let mut e = Squall::default();
    e.reset(SR, 256);
    let c = ctx(69.0, 0.7, SR, &set);
    e.start(0, &c);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    for _ in 0..secs(6.0) / 32 {
        let (mut l, mut r) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut l, &mut r);
        let cents = 1200.0 * (e.wind_hz(0) / 440.0).log2();
        lo = lo.min(cents);
        hi = hi.max(cents);
    }
    hi - lo
}

#[test]
fn the_gust_bends_the_wind() {
    let (bent, straight) = (hook_span(100.0), hook_span(0.0));
    assert!(bent >= 60.0, "Bend 100: the wind's centre spans {bent:.0} cents");
    assert!(straight < 0.01, "Bend 0: the wind's centre spans {straight:.3} cents");
    // and by ear: the band's centre wanders much further with Bend than without
    let (heard_bent, heard_straight) = (pitch_span(100.0), pitch_span(0.0));
    assert!(heard_bent >= 60.0 && heard_bent > heard_straight + 30.0, "heard: {heard_bent:.0} cents bent, {heard_straight:.0} straight");
}

#[test]
fn the_thunder_sits_below_the_note() {
    let x = drive_at(&[("rain", 0.0), ("wind", 0.0), ("thunder", 1.0), ("intensity", 1.0)], 57.0, 1.0, SR, 4.0, None).0;
    let x = &x[secs(0.2)..];
    let share = band(x, 1.0, 220.0) / band(x, 1.0, 20_000.0);
    assert!(share >= 0.8, "{:.0} % below f0", share * 100.0);
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Squall;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn a_hard_note_thunders() {
    let low = |velocity: f32| {
        let x = play(&s(&[("rumble", 0.02)]), &[on(0, 57, velocity)], 1.5);
        db(band(&x, 1.0, 0.7 * 220.0).sqrt())
    };
    let (hard, soft) = (low(1.0), low(0.5));
    assert!(hard - soft >= 10.0, "below the note: {hard:.1} dB hard, {soft:.1} soft");
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let ab: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let aa: f32 = a.iter().map(|x| x * x).sum();
    let bb: f32 = b.iter().map(|x| x * x).sum();
    ab / (aa * bb).sqrt()
}

#[test]
fn width_spreads_the_storm() {
    let (l, r, _) = drive_at(&[("width", 0.0)], 57.0, 0.7, SR, 1.0, None);
    assert_eq!(l, r);
    let (l, r, _) = drive_at(&[("width", 1.0), ("wind", 0.0), ("thunder", 0.0), ("drops", 100.0)], 57.0, 0.7, SR, 2.0, None);
    let c = correlation(&l, &r);
    assert!(c < 0.8, "L/R correlation {c:.2} at Width 1");
}

#[test]
fn the_storm_passes_wind_first() {
    let level = |set: &[(&str, f32)]| {
        let (x, _, _) = drive_at(set, 57.0, 0.7, SR, 3.0, Some(1.0));
        (db(rms(&x[secs(0.5)..secs(1.0)])), db(rms(&x[secs(1.6)..secs(2.0)])))
    };
    let (wind_before, wind_after) = level(&[("rain", 0.0), ("thunder", 0.0), ("gust", 0.0)]);
    let (rain_before, rain_after) = level(&[("wind", 0.0), ("thunder", 0.0), ("gust", 0.0), ("drops", 200.0)]);
    let (wind_drop, rain_drop) = (wind_before - wind_after, rain_before - rain_after);
    assert!(wind_drop > 15.0, "the wind fell {wind_drop:.1} dB");
    assert!(rain_drop > 2.0 && rain_drop < wind_drop - 6.0, "the rain fell {rain_drop:.1} dB, the wind {wind_drop:.1}");
}

#[test]
fn every_macro_at_its_extremes_stays_bounded() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut st = s(&[("howl", 1.0), ("drops", 400.0), ("intensity", 1.0)]);
            st.parts[0].macros[i] = v;
            // one note at a time, at the bottom, the middle and the top of the range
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
    let level = db(peak(&play(&s(&[]), &[on(0, 57, 1.0)], 3.0)));
    assert!((-12.0..=0.0).contains(&level), "{level:.1} dBFS");
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("intensity", 0.8)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn eight_voices_take_under_4_percent_of_a_core() {
    let st = s(&[("intensity", 1.0), ("drops", 400.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 0.7)).collect();
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the spec's 4 % is checked in the perf table
    assert!(share < 15.0, "{share:.1} % of a core");
}

#[test]
fn dense_rain_never_clicks() {
    // more drops ringing than the pool holds: each reuse must not cut a ring short. The
    // drops sit at 660 Hz and below, so a click shows as energy far above them: a ring
    // cut short is a jump (its spectrum falls 6 dB an octave), where a drop's own start
    // is only a kink in slope (12 dB an octave). Cutting gave −48 dB here, fading −58
    let set = [("wind", 0.0), ("thunder", 0.0), ("drops", 400.0), ("intensity", 1.0), ("ring", 0.1), ("harmonics", 3.0), ("width", 0.0), ("tone", 16_000.0)];
    let x = drive(&set, 57.0, 2.0);
    let x = &x[secs(0.2)..];
    let share = db((band(x, 8000.0, 20_000.0) / band(x, 20.0, 20_000.0)).sqrt());
    assert!(share < -53.0, "{share:.1} dB of the energy is above 8 kHz");
}
