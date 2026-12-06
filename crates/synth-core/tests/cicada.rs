//! Cicada, by ear: the clicks come at `f0 / Divide` and start on the note's first
//! sample; the body rings at the note; a buckle is Ribs clicks, each 6 dB down; calls
//! swell, speed up and rest as Phrase, Rise and Rest say; a scraper's strokes bend the
//! tooth rate; one caller is periodic and a chorus is not; Width spreads them; Jitter
//! unevens the clicks; nothing aliases below the note; and the call size, a second
//! render and the macros' extremes change nothing they shouldn't.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::cicada::{Cicada, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Cicada.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

fn ctx(note: f32, set: &[(&str, f32)]) -> VoiceCtx {
    VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false }
}

/// One voice in calls of `call` samples: left and right.
fn run_calls(set: &[(&str, f32)], note: f32, seconds: f32, call: usize) -> (Vec<f32>, Vec<f32>) {
    let mut e = Cicada::default();
    e.reset(SR, 256);
    let c = ctx(note, set);
    e.start(0, &c);
    let total = secs(seconds);
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let (mut x, mut y) = (vec![0.0f32; call], vec![0.0f32; call]);
    while l.len() < total {
        e.render(0, &c, &mut x, &mut y);
        l.extend_from_slice(&x);
        r.extend_from_slice(&y);
    }
    (l, r)
}

fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Vec<f32> {
    run_calls(set, note, seconds, 32).0
}

/// Raw clicks only, steady and even: what the timing tests read.
const PLAIN: [(&str, f32); 7] = [("click", 1.0), ("body", 1.0), ("callers", 1.0), ("rise", 0.0), ("rest", 0.0), ("jitter", 0.0), ("ribs", 1.0)];

fn with(extra: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    let mut set: Vec<(&str, f32)> = PLAIN.to_vec();
    for &(id, v) in extra {
        let id: &'static str = INFO.macros[index(id)].id;
        set.retain(|(k, _)| *k != id);
        set.push((id, v));
    }
    set
}

/// The peak times (interpolated) of the clicks: local maxima above `rel` of the
/// loudest, at least `gap` samples apart.
fn clicks(x: &[f32], rel: f32, gap: usize) -> Vec<(f64, f32)> {
    let top = peak(x);
    let mut out: Vec<(f64, f32)> = Vec::new();
    for i in 1..x.len() - 1 {
        let (a, b, c) = (x[i - 1].abs(), x[i].abs(), x[i + 1].abs());
        if b > rel * top && b >= a && b > c {
            let d = 0.5 * (a - c) / (a - 2.0 * b + c);
            let t = i as f64 + d as f64;
            match out.last() {
                Some(&(u, _)) if t - u < gap as f64 => {
                    if b > out.last().unwrap().1 {
                        *out.last_mut().unwrap() = (t, b);
                    }
                }
                _ => out.push((t, b)),
            }
        }
    }
    out
}

fn intervals(times: &[(f64, f32)]) -> Vec<f64> {
    times.windows(2).map(|w| w[1].0 - w[0].0).collect()
}

#[test]
fn the_clicks_come_divide_cycles_apart() {
    let x = run(&with(&[("divide", 16.0)]), 69.0, 1.0);
    let want = 16.0 * SR as f64 / 440.0;
    for d in intervals(&clicks(&x, 0.3, 200)) {
        assert!((d - want).abs() <= 1.0, "{d:.2} samples apart, {want:.2} expected");
    }
}

#[test]
fn the_body_rings_at_the_note() {
    let x = run(&with(&[("body", 50.0), ("divide", 4.0), ("click", 0.0)]), 69.0, 2.0);
    let tail = &x[secs(0.5)..];
    let hz = peak_hz(tail);
    assert!((1200.0 * (hz / 440.0).log2()).abs() < 5.0, "{hz:.2} Hz");
    // the next strongest lines are the click train's, at multiples of 110 Hz
    let (s, n) = spectrum(tail);
    let bin = SR / n as f32;
    let top = s.iter().fold(0.0f32, |m, &v| m.max(v));
    for k in 2..s.len() - 2 {
        if s[k] > 0.01 * top && s[k] >= s[k - 1] && s[k] >= s[k + 1] {
            let hz = k as f32 * bin;
            let off = (hz / 110.0 - (hz / 110.0).round()).abs() * 110.0;
            assert!(off < 2.0 * bin, "a line at {hz:.1} Hz");
        }
    }
}

#[test]
fn the_first_click_starts_on_the_first_sample() {
    let x = run(&with(&[]), 69.0, 0.05);
    assert!(x[0].abs() < 1e-6 && x[1] != 0.0, "{:?}", &x[..4]);
    let first = clicks(&x, 0.3, 200)[0].0;
    assert!((first - 4.0).abs() <= 1.0, "the first click peaks at {first:.2}");
}

#[test]
fn a_buckle_is_ribs_clicks_each_6_db_down() {
    let x = run(&with(&[("ribs", 3.0), ("divide", 16.0)]), 69.0, 0.2);
    let buckle: Vec<(f64, f32)> = clicks(&x, 0.05, 10).into_iter().filter(|c| c.0 < secs(0.03) as f64).collect();
    assert_eq!(buckle.len(), 3, "{buckle:?}");
    assert!(buckle[2].0 - buckle[0].0 <= secs(0.0012) as f64, "{buckle:?}");
    for w in buckle.windows(2) {
        let drop = db(w[0].1) - db(w[1].1);
        assert!((drop - 6.0).abs() <= 1.0, "{drop:.2} dB");
    }
}

/// RMS in 10 ms frames, in dB.
fn frames(x: &[f32]) -> Vec<f32> {
    x.chunks(secs(0.01)).map(|c| db(rms(c).max(1e-12))).collect()
}

#[test]
fn a_phrase_calls_then_rests() {
    let x = run(&[("phrase", 1.0), ("rest", 0.5), ("callers", 1.0), ("divide", 4.0), ("jitter", 0.0)], 69.0, 4.0);
    let f = frames(&x);
    let top = f.iter().fold(f32::MIN, |m, &v| m.max(v));
    for second in 0..4 {
        let part = &f[second * 100..(second + 1) * 100];
        let quiet = part.iter().filter(|&&v| v < top - 40.0).count() as f32 / 100.0;
        assert!((0.45..=0.55).contains(&quiet), "second {second}: {:.0} % quiet", quiet * 100.0);
    }
    // the envelope repeats every second
    let lin: Vec<f32> = f.iter().map(|&d| 10f32.powf(d / 20.0)).collect();
    let corr = |lag: usize| (0..lin.len() - lag).map(|i| lin[i] * lin[i + lag]).sum::<f32>();
    let best = (80..120).max_by(|&a, &b| corr(a).total_cmp(&corr(b))).unwrap();
    assert!((98..=102).contains(&best), "repeats every {best} frames");
}

/// The click rate (per second) around `t` seconds.
fn rate_at(times: &[(f64, f32)], t: f32) -> f64 {
    let at = secs(t) as f64;
    let w = times.windows(2).min_by(|a, b| ((a[0].0 + a[1].0) * 0.5 - at).abs().total_cmp(&((b[0].0 + b[1].0) * 0.5 - at).abs())).unwrap();
    SR as f64 / (w[1].0 - w[0].0)
}

#[test]
fn rise_speeds_up_the_peak_of_the_call() {
    let x = run(&with(&[("rise", 1.0), ("phrase", 2.0), ("divide", 8.0)]), 69.0, 2.0);
    let t = clicks(&x, 0.1, 400);
    let ratio = rate_at(&t, 1.0) / rate_at(&t, 0.5);
    assert!((ratio - 1.5).abs() <= 0.075, "{ratio:.3}");
    let x = run(&with(&[("rise", 0.0), ("phrase", 2.0), ("divide", 8.0)]), 69.0, 2.0);
    let t = clicks(&x, 0.1, 400);
    let ratio = rate_at(&t, 1.0) / rate_at(&t, 0.5);
    assert!((ratio - 1.0).abs() <= 0.01, "{ratio:.3}");
}

#[test]
fn each_stroke_of_the_scraper_bends_the_tooth_rate() {
    let x = run(&with(&[("mode", 1.0), ("stroke", 5.0), ("sweep", 1.0), ("divide", 4.0)]), 69.0, 2.0);
    let t = clicks(&x, 0.3, 200);
    let rates: Vec<(f64, f64)> = t.windows(2).map(|w| (0.5 * (w[0].0 + w[1].0) / SR as f64, SR as f64 / (w[1].0 - w[0].0))).collect();
    // the mean over time: teeth per second
    let mean = (t.len() - 1) as f64 * SR as f64 / (t[t.len() - 1].0 - t[0].0);
    let (lo, hi) = rates.iter().fold((f64::MAX, 0.0f64), |(a, b), r| (a.min(r.1), b.max(r.1)));
    assert!(hi / mean - 1.0 >= 0.3 && 1.0 - lo / mean >= 0.3, "{lo:.0} to {hi:.0} around {mean:.0}");
    // the fastest teeth of each stroke come 0.2 s apart
    let peaks: Vec<f64> = (1..rates.len() - 1).filter(|&i| rates[i].1 >= rates[i - 1].1 && rates[i].1 > rates[i + 1].1 && rates[i].1 > mean * 1.2).map(|i| rates[i].0).collect();
    let spacing = (peaks[peaks.len() - 1] - peaks[0]) / (peaks.len() - 1) as f64;
    assert!((spacing - 0.2).abs() <= 0.01, "{spacing:.3} s between strokes ({} peaks)", peaks.len());
}

fn autocorr(x: &[f32], lag: usize) -> f32 {
    let n = x.len() - lag;
    let (mut xy, mut xx, mut yy) = (0.0f64, 0.0f64, 0.0f64);
    for i in 0..n {
        let (a, b) = (x[i] as f64, x[i + lag] as f64);
        xy += a * b;
        xx += a * a;
        yy += b * b;
    }
    (xy / (xx * yy).sqrt().max(1e-30)) as f32
}

#[test]
fn one_caller_is_periodic_and_a_chorus_is_not() {
    let set = [("rise", 0.0), ("rest", 0.0), ("jitter", 0.0), ("divide", 16.0)];
    let lag = (16.0 * SR / 440.0).round() as usize;
    let one = run(&[set.as_slice(), &[("callers", 1.0)]].concat(), 69.0, 2.0);
    let many = run(&[set.as_slice(), &[("callers", 8.0), ("spread", 0.05)]].concat(), 69.0, 2.0);
    let (a, b) = (autocorr(&one[secs(0.5)..], lag), autocorr(&many[secs(0.5)..], lag));
    assert!(a > 0.95, "one caller: {a:.3}");
    assert!(b < 0.6, "a chorus of 8: {b:.3}");
}

#[test]
fn width_spreads_the_chorus() {
    let (l, r) = run_calls(&[("width", 0.0), ("callers", 8.0)], 69.0, 1.0, 32);
    assert_eq!(l, r);
    let (l, r) = run_calls(&[("width", 1.0), ("callers", 8.0)], 69.0, 2.0, 32);
    let n = l.len();
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for i in secs(0.5)..n {
        lr += (l[i] * r[i]) as f64;
        ll += (l[i] * l[i]) as f64;
        rr += (r[i] * r[i]) as f64;
    }
    let c = lr / (ll * rr).sqrt();
    assert!(c < 0.8, "L/R correlation {c:.3}");
}

#[test]
fn jitter_unevens_the_clicks() {
    let even = intervals(&clicks(&run(&with(&[("divide", 16.0)]), 69.0, 2.0), 0.3, 200));
    let first = even[0];
    assert!(even.iter().all(|d| (d - first).abs() <= 1.0), "{even:?}");
    let uneven = intervals(&clicks(&run(&with(&[("divide", 16.0), ("jitter", 1.0)]), 69.0, 4.0), 0.3, 200));
    let mean = uneven.iter().sum::<f64>() / uneven.len() as f64;
    let sd = (uneven.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / uneven.len() as f64).sqrt();
    assert!(sd > 0.05 * mean, "{:.1} % spread", 100.0 * sd / mean);
}

#[test]
fn nothing_aliases_at_the_top_of_the_keyboard() {
    let x = run(&[("divide", 2.0), ("callers", 1.0), ("rise", 0.0), ("rest", 0.0), ("jitter", 0.0)], 108.0, 1.6);
    let f0 = note_hz(108.0);
    let (s, n) = spectrum(&x[secs(0.2)..]);
    let bin = SR / n as f32;
    let at_f0 = s[((f0 / bin).round() as usize).saturating_sub(2)..=(f0 / bin).round() as usize + 2].iter().fold(0.0f32, |m, &v| m.max(v));
    for k in 2..s.len() - 2 {
        if s[k] >= s[k - 1] && s[k] >= s[k + 1] && db(s[k]) > db(at_f0) - 70.0 {
            let hz = k as f32 * bin;
            let h = hz / (0.5 * f0);
            assert!((h - h.round()).abs() * 0.5 * f0 < 4.0 * bin, "a line at {hz:.1} Hz, {:.1} dB below f0", db(at_f0) - db(s[k]));
        }
    }
}

#[test]
fn the_call_size_changes_nothing() {
    let set = [("callers", 8.0), ("ribs", 5.0), ("jitter", 0.5), ("mode", 0.0)];
    let (a, _) = run_calls(&set, 57.0, 1.0, 32);
    for call in [1usize, 7] {
        let (b, _) = run_calls(&set, 57.0, 1.0, call);
        let worst = a.iter().zip(&b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()));
        assert!(worst <= 1e-6, "{call}-sample calls: off by {worst:e}");
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Cicada;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let st = s(&[("callers", 6.0), ("jitter", 0.6), ("mode", 1.0)]);
    let ev = [on(0, 57, 1.0), on(1000, 64, 0.8), on(30_000, 69, 0.6), off(60_000, 57)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn a_note_starts_on_its_sample() {
    let x = play(&s(&[]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1010].iter().any(|&v| v != 0.0));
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
            for note in [24u8, 60, 108] {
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
fn silence_after_a_note_costs_nothing() {
    let t = std::time::Instant::now();
    play(&s(&[]), &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}
