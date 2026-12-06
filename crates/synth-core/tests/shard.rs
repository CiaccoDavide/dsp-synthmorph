//! Shard, by ear: with no glitches it is a plain oscillator at the note's pitch; every
//! cut falls on a whole cycle; a reversed shard is the forward one backwards and a
//! repeated one comes back the same; the actions happen as often as their knobs say;
//! the joins add no click of their own; Bits and Rate grind as set, and Rate lock Key
//! keeps the grind on the note's harmonics while Free leaves them; Width splits the
//! channels; and nothing in the range blows up.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::shard::{Shard, FORWARD, GAP, INFO, REPEAT, REVERSE, SKIP, STUTTER};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn macros(set: &[(&str, f32)]) -> [f32; MACROS] {
    let mut m = EngineKind::Shard.default_macros();
    for &(id, v) in set {
        m[index(id)] = INFO.macros[index(id)].unmap(v);
    }
    m
}

/// No glitches at all.
const CALM: &[(&str, f32)] = &[("repeat", 0.0), ("reverse", 0.0), ("skip", 0.0), ("stutter", 0.0), ("gap", 0.0), ("width", 0.0)];

fn with(base: &[(&str, f32)], more: &[(&str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v: Vec<(&'static str, f32)> = base.iter().map(|&(k, x)| (INFO.macros[index(k)].id, x)).collect();
    v.extend(more.iter().map(|&(k, x)| (INFO.macros[index(k)].id, x)));
    v
}

/// The note whose cycle is exactly 128 samples (375 Hz), so shards fall on whole samples.
fn n375() -> f32 {
    69.0 + 12.0 * (375.0f32 / 440.0).log2()
}

struct Run {
    l: Vec<f32>,
    r: Vec<f32>,
    cuts: Vec<(u64, u8)>,
    sizes: (u32, u32),
}

/// One voice through the engine in 32-sample calls.
fn run(set: &[(&str, f32)], note: f32, seconds: f32) -> Run {
    let mut e = Shard::default();
    e.reset(SR, 256);
    let c = VoiceCtx { note, key: note.round().clamp(0.0, 127.0) as u8, velocity: 1.0, played_velocity: 1.0, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros: macros(set), sample_rate: SR, sustain: false, soft: false };
    e.start(0, &c);
    let total = secs(seconds);
    let (mut l, mut r) = (Vec::with_capacity(total), Vec::with_capacity(total));
    while l.len() < total {
        let (mut a, mut b) = ([0.0f32; 32], [0.0f32; 32]);
        e.render(0, &c, &mut a, &mut b);
        l.extend_from_slice(&a);
        r.extend_from_slice(&b);
    }
    Run { l, r, cuts: e.splices().iter().map(|&(_, t, a)| (t, a)).collect(), sizes: e.sizes(0) }
}

fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
    for (&x, &y) in a.iter().zip(b) {
        ab += x as f64 * y as f64;
        aa += x as f64 * x as f64;
        bb += y as f64 * y as f64;
    }
    (ab / (aa * bb).sqrt().max(1e-30)) as f32
}

/// The share of the energy within 6 Hz of the note's harmonics.
fn harmonic_share(x: &[f32], f0: f32) -> f32 {
    let (s, n) = spectrum(x);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let (mut on, mut all) = (0.0f64, 0.0f64);
    for (k, &a) in s.iter().enumerate().skip(1) {
        let e = (a as f64).powi(2);
        all += e;
        let h = hz(k) / f0;
        if (h - h.round()).abs() * f0 < 6.0 && h.round() >= 1.0 {
            on += e;
        }
    }
    (on / all) as f32
}

#[test]
fn with_no_glitches_it_is_a_plain_oscillator_at_the_note() {
    let x = run(&with(CALM, &[("morph", 0.0)]), 69.0, 2.0);
    let hz = peak_hz(&x.l[secs(0.5)..]);
    let cents = 1200.0 * (hz / 440.0).log2();
    assert!(cents.abs() < 1.0, "{hz:.2} Hz");
    // morph 0: a saw, its harmonics falling as 1/k
    let y = run(&with(CALM, &[("morph", 0.0)]), 57.0, 2.0);
    let w = &y.l[secs(0.5)..];
    let h1 = partial(w, 220.0);
    for k in [2.0f32, 3.0, 4.0] {
        let ratio = db(partial(w, 220.0 * k) / h1) - db(1.0 / k);
        assert!(ratio.abs() < 1.0, "harmonic {k}: {ratio:.2} dB off a saw's");
    }
    assert!(harmonic_share(&x.l[secs(0.5)..], 440.0) > 0.99);
}

#[test]
fn every_cut_falls_on_a_whole_cycle() {
    for note in [40.0f32, 60.5, 84.0] {
        let x = run(&with(CALM, &[("repeat", 0.2), ("reverse", 0.2), ("skip", 0.2), ("stutter", 0.2), ("gap", 0.1), ("slice", 7.0)]), note, 4.0);
        let f = note_hz(note);
        let (_, len) = x.sizes;
        assert!(x.cuts.len() > 50, "{} cuts", x.cuts.len());
        for &(t, _) in &x.cuts {
            // the new shard starts on the first sample past a boundary
            let cycles = t as f32 * f / SR;
            let past = cycles - (cycles / len as f32).floor() * len as f32;
            assert!(past < f / SR + 0.01, "note {note}: a cut {past:.3} cycles past a shard boundary at {t}");
        }
    }
}

#[test]
fn a_reversed_shard_is_the_forward_one_backwards() {
    let set = with(CALM, &[("morph", 1.0), ("edge", 0.0), ("tone", 16_000.0)]);
    let fwd = run(&set, n375(), 1.0);
    let rev = run(&with(&set, &[("reverse", 1.0)]), n375(), 1.0);
    let (_, len) = fwd.sizes;
    let l = len as usize * 128;
    for k in 1..5 {
        let a = &rev.l[k * l..(k + 1) * l];
        let b: Vec<f32> = fwd.l[k * l..(k + 1) * l].iter().rev().copied().collect();
        let c = correlation(a, &b);
        assert!(c > 0.9, "shard {k}: correlation {c:.3} with the forward one backwards");
        let plain = correlation(a, &fwd.l[k * l..(k + 1) * l]);
        assert!(plain < c - 0.3, "shard {k}: {plain:.3} against forward, {c:.3} reversed");
    }
}

#[test]
fn a_repeated_shard_comes_back_the_same() {
    let set = with(CALM, &[("morph", 1.0), ("edge", 0.0), ("repeat", 1.0)]);
    let x = run(&set, n375(), 1.0);
    let l = x.sizes.1 as usize * 128;
    for k in 2..6 {
        let c = correlation(&x.l[l..2 * l], &x.l[k * l..(k + 1) * l]);
        assert!(c > 0.999, "shard {k}: correlation {c:.4} with shard 1");
    }
    // without the repeat the buffer moves on and the timbre changes
    let y = run(&with(&set, &[("repeat", 0.0)]), n375(), 1.0);
    let far = 5 * l;
    assert!(rms(&y.l[l..2 * l].iter().zip(&y.l[far..far + l]).map(|(a, b)| a - b).collect::<Vec<_>>()) > 0.05);
}

fn shares(cuts: &[(u64, u8)]) -> [f32; 6] {
    let mut c = [0.0f32; 6];
    for &(_, a) in cuts {
        c[a as usize] += 1.0;
    }
    c.map(|v| v / cuts.len() as f32)
}

#[test]
fn the_actions_happen_as_often_as_their_knobs_say() {
    let p = [("repeat", 0.2), ("reverse", 0.15), ("skip", 0.1), ("stutter", 0.15), ("gap", 0.05)];
    let x = run(&with(&p, &[("slice", 2.0)]), 84.0, 8.0);
    assert!(x.cuts.len() >= 4000, "{} cuts", x.cuts.len());
    let s = shares(&x.cuts[..4000]);
    let want = [(FORWARD, 0.35), (REPEAT, 0.2), (REVERSE, 0.15), (SKIP, 0.1), (STUTTER, 0.15), (GAP, 0.05)];
    for (a, p) in want {
        assert!((s[a as usize] - p).abs() < 0.025, "action {a}: {:.3} for {p}", s[a as usize]);
    }
    // past a sum of 1 they are scaled to share it, and nothing plays plainly forward
    let all: Vec<_> = p.iter().map(|&(k, _)| (k, 0.8)).collect();
    let y = run(&with(&all, &[("slice", 2.0)]), 84.0, 8.0);
    let s = shares(&y.cuts[..4000]);
    assert!(s[FORWARD as usize] == 0.0);
    for a in [REPEAT, REVERSE, SKIP, STUTTER, GAP] {
        assert!((s[a as usize] - 0.2).abs() < 0.025, "action {a}: {:.3} for 0.2", s[a as usize]);
    }
}

#[test]
fn the_joins_add_no_click_of_their_own() {
    let busy = [("repeat", 0.2), ("reverse", 0.2), ("skip", 0.2), ("stutter", 0.2), ("gap", 0.1), ("slice", 5.0), ("width", 0.0)];
    // Fold at morph 0 is a sine: no step anywhere beyond the sine's own
    let sine = run(&with(&busy, &[("wave", 2.0), ("morph", 0.0), ("edge", 0.0)]), 69.0, 3.0);
    let own = run(&with(CALM, &[("wave", 2.0), ("morph", 0.0)]), 69.0, 3.0);
    assert!(max_step(&sine.l) < 1.1 * max_step(&own.l), "{:.4} against {:.4}", max_step(&sine.l), max_step(&own.l));
    // a pulse whose width changes along the buffer: the cuts add no larger step
    for edge in [0.0, 0.5, 5.0] {
        let p = run(&with(&busy, &[("wave", 1.0), ("morph", 1.0), ("edge", edge)]), 57.0, 3.0);
        let calm = run(&with(CALM, &[("wave", 1.0), ("morph", 1.0)]), 57.0, 3.0);
        assert!(max_step(&p.l) < 1.1 * max_step(&calm.l), "edge {edge}: {:.3} against {:.3}", max_step(&p.l), max_step(&calm.l));
    }
}

#[test]
fn edge_fades_a_shard_in_after_a_gap() {
    let set = with(CALM, &[("gap", 0.5), ("morph", 0.0), ("slice", 20.0), ("tone", 16_000.0)]);
    let rise = |edge: f32| {
        let x = run(&with(&set, &[("edge", edge)]), n375(), 4.0);
        let mut worst = 0.0f32;
        for w in x.cuts.windows(2) {
            if w[0].1 == GAP && w[1].1 != GAP {
                let t = w[1].0 as usize;
                worst = worst.max(peak(&x.l[t..t + 48]) / peak(&x.l[t + 480..t + 960]));
            }
        }
        worst
    };
    assert!(rise(0.0) > 0.8, "edge 0: {:.2}", rise(0.0));
    assert!(rise(5.0) < 0.3, "edge 5 ms: {:.2}", rise(5.0));
}

#[test]
fn bits_set_how_many_levels_there_are() {
    for bits in [2.0f32, 3.0, 5.0] {
        let x = run(&with(CALM, &[("bits", bits), ("morph", 1.0)]), 57.0, 1.0);
        let mut levels: Vec<u32> = x.l.iter().map(|v| (v + 0.0).to_bits()).collect();
        levels.sort_unstable();
        levels.dedup();
        assert!(levels.len() <= 1 << bits as u32, "{bits} bits: {} levels", levels.len());
        assert!(levels.len() >= (1 << bits as u32) / 2, "{bits} bits: only {} levels", levels.len());
    }
}

fn changes_per_second(x: &[f32]) -> f32 {
    let w = &x[secs(0.5)..secs(1.5)];
    w.windows(2).filter(|p| p[0] != p[1]).count() as f32
}

#[test]
fn rate_sets_how_often_the_sample_changes() {
    let free = run(&with(CALM, &[("rate", 1000.0), ("rate_lock", 1.0)]), 57.0, 1.6);
    let c = changes_per_second(&free.l);
    assert!((950.0..=1001.0).contains(&c), "Free at 1000 Hz: {c} changes a second");
    // Key rounds 1000 Hz to 5 × 220
    let key = run(&with(CALM, &[("rate", 1000.0), ("rate_lock", 0.0)]), 57.0, 1.6);
    let c = changes_per_second(&key.l);
    assert!((1045.0..=1101.0).contains(&c), "Key at 1000 Hz on 220: {c} changes a second");
    // and never below one sample a cycle, however high the note
    let top = run(&with(CALM, &[("rate", 400.0), ("rate_lock", 0.0), ("tone", 16_000.0)]), 115.0, 1.6);
    let c = changes_per_second(&top.l);
    let f = note_hz(115.0);
    assert!(c > 0.9 * f && c <= f + 1.0, "Key at 400 Hz on {f:.0} Hz: {c} changes a second");
    assert!(rms(&top.l) > 0.01);
}

#[test]
fn rate_lock_key_keeps_the_grind_on_the_harmonics() {
    let set = with(CALM, &[("rate", 1300.0), ("morph", 0.0)]);
    let key = run(&with(&set, &[("rate_lock", 0.0)]), 57.0, 2.0);
    let free = run(&with(&set, &[("rate_lock", 1.0)]), 57.0, 2.0);
    let k = harmonic_share(&key.l[secs(0.3)..], 220.0);
    let f = harmonic_share(&free.l[secs(0.3)..], 220.0);
    assert!(k >= 0.9, "Key: {:.1} % on the harmonics", 100.0 * k);
    assert!(f < 0.7, "Free: {:.1} % on the harmonics", 100.0 * f);
}

/// How much of `x` comes back one period later (normalized autocorrelation at the
/// period, in samples). Rhythm (the cuts, the gaps) costs little; a pitch that drifts
/// off the period, or a crush whose grid doesn't fit it, costs a lot.
fn periodicity(x: &[f32], period: usize) -> f32 {
    let (mut ab, mut aa) = (0.0f64, 0.0f64);
    for n in period..x.len() {
        ab += (x[n] * x[n - period]) as f64;
        aa += (x[n] * x[n]) as f64;
    }
    (ab / aa) as f32
}

#[test]
fn glitched_and_crushed_it_stays_in_tune_on_key_and_leaves_it_on_free() {
    // the period is 128 samples; 1300 and 7000 Hz don't fit it, Key rounds them to fit
    let set = [("repeat", 0.3), ("reverse", 0.3), ("skip", 0.3), ("stutter", 0.3), ("gap", 0.3), ("morph", 1.0), ("bits", 6.0)];
    for rate in [1300.0, 7000.0] {
        let key = run(&with(&set, &[("rate", rate), ("rate_lock", 0.0)]), n375(), 3.0);
        let k = periodicity(&key.l[secs(0.2)..], 128);
        assert!(k >= 0.9, "Key at {rate} Hz: {k:.3}");
    }
    let free = run(&with(&set, &[("rate", 1300.0), ("rate_lock", 1.0)]), n375(), 3.0);
    let f = periodicity(&free.l[secs(0.2)..], 128);
    assert!(f < 0.7, "Free at 1300 Hz: {f:.3}");
}

#[test]
fn glitches_keep_the_note_in_tune() {
    let x = run(&[("morph", 0.6)], 57.0, 4.0);
    assert!(harmonic_share(&x.l[secs(0.3)..], 220.0) > 0.8);
}

#[test]
fn width_splits_the_channels() {
    let mono = run(&[("width", 0.0)], 57.0, 2.0);
    assert_eq!(mono.l, mono.r);
    let wide = run(&[("width", 1.0), ("morph", 1.0)], 57.0, 2.0);
    let c = correlation(&wide.l, &wide.r);
    assert!(c < 0.8, "width 1: correlation {c:.2}");
}

#[test]
fn the_first_shard_plays_forward_from_the_start() {
    for key in [30.0f32, 57.0, 90.0] {
        let all = run(&[("gap", 1.0)], key, 0.5);
        assert!(peak(&all.l[..secs(0.01)]) > 0.3, "note {key}: silent start");
    }
}

fn s(set: &[(&str, f32)]) -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Shard;
    p.macros = macros(set);
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.3 };
    s
}

fn play(settings: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, settings, events, seconds)
}

#[test]
fn a_note_starts_on_its_sample() {
    let x = play(&s(&[]), &[on(1000, 57, 1.0)], 0.1);
    assert!(x[..1000].iter().all(|&v| v == 0.0));
    assert!(x[1000..1004].iter().any(|&v| v != 0.0));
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
                let x = play(&st, &[on(0, note, 1.0)], 3.0);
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
    let st = s(&[("width", 0.7), ("bits", 6.0), ("rate", 5000.0)]);
    let ev = [on(0, 48, 1.0), on(1000, 55, 0.8), on(30_000, 61, 0.6), off(40_000, 48)];
    assert_eq!(play(&st, &ev, 2.0), play(&st, &ev, 2.0));
}

#[test]
fn silence_after_a_note_costs_nothing() {
    let st = s(&[]);
    let t = std::time::Instant::now();
    play(&st, &[on(0, 57, 1.0), off(1000, 57)], 6.0);
    assert!(t.elapsed().as_secs_f32() < 1.5, "{:.2} s", t.elapsed().as_secs_f32());
}

#[test]
fn eight_voices_take_little_of_a_core() {
    let st = s(&[("width", 1.0), ("edge", 5.0), ("rate", 6000.0)]);
    let ev: Vec<_> = [48u8, 52, 55, 59, 62, 65, 69, 72].iter().map(|&n| on(0, n, 0.7)).collect();
    let t = std::time::Instant::now();
    play(&st, &ev, 10.0);
    let share = t.elapsed().as_secs_f32() / 10.0 * 100.0;
    // generous here (tests run in parallel); the real figure is in the perf table
    assert!(share < 25.0, "{share:.1} % of a core");
}

#[test]
fn no_wave_carries_dc_through_the_bits() {
    for wave in [0.0, 1.0, 2.0, 3.0] {
        for morph in [0.5, 1.0] {
            let x = run(&with(CALM, &[("wave", wave), ("morph", morph), ("bits", 6.0)]), 57.0, 2.0);
            let w = &x.l[secs(0.5)..];
            let dc = w.iter().sum::<f32>() / w.len() as f32;
            assert!(dc.abs() < 0.002, "wave {wave}, morph {morph}: DC {dc:.4} on rms {:.3}", rms(w));
        }
    }
}
