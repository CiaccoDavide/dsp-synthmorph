//! Ratchet, by ear: ticks land on the exact sample their rate puts them (fractions
//! included), the Euclidean accents pick the right steps, a shared downbeat lines the
//! streams up, Snap locks a fifth to 3:2, Swing and Humanize move the ticks as asked,
//! and at Divide 0 the ticks fuse into a clean tone at the note's pitch.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx};
use synth_core::engines::ratchet::{Ratchet, INFO};
use synth_core::envelope::Adsr;
use synth_core::voice::SLOTS;
use synth_core::{note_hz, EngineKind, Settings, Synth};

fn ratchet() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Ratchet;
    p.macros = EngineKind::Ratchet.default_macros();
    p.amp = Adsr { attack: 0.0, decay: 0.1, sustain: 1.0, release: 0.05 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// Dry, centred ticks every step, for timing tests.
fn ticks(divide: f32, lock: f32) -> Settings {
    let mut s = ratchet();
    set(&mut s, "divide", divide);
    set(&mut s, "lock", lock);
    set(&mut s, "steps", 1.0);
    set(&mut s, "hits", 1.0);
    set(&mut s, "ring", 0.001);
    set(&mut s, "gpitch", 24.0);
    set(&mut s, "tone", 16_000.0);
    set(&mut s, "width", 0.0);
    s
}

fn play(s: &Settings, events: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, events, seconds)
}

/// The first sample of each tick: above `thresh` after at least `gap` quiet samples.
fn onsets(x: &[f32], gap: usize) -> Vec<usize> {
    let thresh = 1e-4;
    let mut out = Vec::new();
    let mut quiet = gap;
    for (i, &v) in x.iter().enumerate() {
        if v.abs() > thresh {
            if quiet >= gap {
                out.push(i);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    out
}

/// Samples per tick at `note` and `divide`.
fn period(note: u8, divide: f32) -> f64 {
    SR as f64 / (note_hz(note as f32) as f64 / 2f64.powf(divide as f64))
}

/// The slope of a least-squares line through the onsets: the measured period.
fn fitted_period(t: &[usize]) -> f64 {
    let n = t.len() as f64;
    let (mx, my) = ((n - 1.0) / 2.0, t.iter().sum::<usize>() as f64 / n);
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (k, &y) in t.iter().enumerate() {
        sxy += (k as f64 - mx) * (y as f64 - my);
        sxx += (k as f64 - mx).powi(2);
    }
    sxy / sxx
}

#[test]
fn the_first_free_tick_lands_on_the_note_on_sample() {
    let x = play(&ticks(6.0, 0.0), &[on(1000, 57, 1.0)], 0.2);
    let t = onsets(&x, 100);
    assert!(t[0] >= 1000 && t[0] <= 1002, "first tick at {}", t[0]);
}

#[test]
fn ticks_run_at_the_note_divided_by_octaves() {
    let x = play(&ticks(6.0, 0.0), &[on(0, 57, 1.0)], 3.0);
    let t = onsets(&x, 100);
    let p = period(57, 6.0);
    assert!((p - 13_963.6).abs() < 0.1);
    for (k, &at) in t.iter().take(11).enumerate() {
        assert!((at as f64 - k as f64 * p).abs() <= 1.0, "tick {k} at {at}, not {:.1}", k as f64 * p);
    }
    assert!(t.len() >= 11);
}

#[test]
fn one_note_peaks_between_minus_12_and_0_dbfs() {
    for grain in [0.0, 1.0, 2.0] {
        let mut s = ratchet();
        set(&mut s, "grain", grain);
        set(&mut s, "steps", 1.0);
        let level = db(peak(&play(&s, &[on(0, 57, 1.0)], 1.0)));
        assert!((-12.0..=0.0).contains(&level), "grain {grain}: {level:.1} dBFS");
    }
}

#[test]
fn at_divide_0_the_ticks_are_a_tone_at_the_note() {
    for note in [57u8, 96] {
        let mut s = ticks(0.0, 1.0);
        set(&mut s, "gpitch", 0.0);
        set(&mut s, "ring", 0.06);
        let x = play(&s, &[on(0, note, 1.0)], 1.2);
        let hz = peak_hz(&x[secs(0.3)..]);
        let cents = 1200.0 * (hz / note_hz(note as f32)).log2();
        assert!(cents.abs() < 5.0, "note {note}: {hz:.2} Hz, {cents:.1} cents off");
    }
}

#[test]
fn fractional_ticks_keep_the_tone_clean() {
    // note 96 ticks every 22.9 samples: rounded to whole samples its spectrum would be
    // full of jitter between the harmonics
    let mut s = ticks(0.0, 1.0);
    set(&mut s, "gpitch", 0.0);
    set(&mut s, "ring", 0.06);
    let x = play(&s, &[on(0, 96, 1.0)], 1.2);
    let (spec, n) = spectrum(&x[secs(0.3)..secs(0.3) + 32_768]);
    let f0 = note_hz(96.0);
    let hz = |k: usize| k as f32 * SR / n as f32;
    let fund = (0..spec.len()).filter(|&k| (hz(k) - f0).abs() < 10.0).map(|k| spec[k]).fold(0.0, f32::max);
    let mut worst = 0.0f32;
    for (k, &v) in spec.iter().enumerate() {
        let f = hz(k);
        let h = (f / f0).round();
        if f > 50.0 && f < 20_000.0 && (f - h * f0).abs() > 30.0 {
            worst = worst.max(v);
        }
    }
    let gap = db(fund) - db(worst);
    assert!(gap >= 50.0, "between the harmonics only {gap:.1} dB below the fundamental");
}

/// The level of each tick slot k (k × period on), in dB.
fn slot_levels(x: &[f32], p: f64, count: usize) -> Vec<f32> {
    (0..count)
        .map(|k| {
            let a = (k as f64 * p) as usize;
            db(peak(&x[a..a + 200]).max(1e-12))
        })
        .collect()
}

#[test]
fn the_euclid_accents_sound_on_their_steps() {
    for (hits, want) in [(3.0, vec![0, 3, 6]), (5.0, vec![0, 2, 4, 5, 7])] {
        let mut s = ticks(5.0, 0.0);
        set(&mut s, "steps", 8.0);
        set(&mut s, "hits", hits);
        set(&mut s, "rests", 1.0);
        let p = period(57, 5.0);
        let x = play(&s, &[on(0, 57, 1.0)], (17.0 * p as f32) / SR);
        let levels = slot_levels(&x, p, 16);
        let loud = levels.iter().copied().fold(f32::MIN, f32::max);
        // slot 0 sits under the amp envelope's first moments: step 0 is checked at slot 8
        for (k, &l) in levels.iter().enumerate().skip(1) {
            if want.contains(&(k % 8)) {
                assert!(l > loud - 3.0, "hits {hits}: step {k} should sound, {l:.1} dB");
            } else {
                assert!(l < loud - 60.0, "hits {hits}: step {k} should rest, {l:.1} dB");
            }
        }
    }
}

#[test]
fn an_accent_pattern_turns_into_sub_harmonics_at_audio_rate() {
    let line = |steps: f32| {
        let mut s = ratchet();
        set(&mut s, "divide", 0.0);
        set(&mut s, "steps", steps);
        set(&mut s, "hits", 3.0);
        set(&mut s, "width", 0.0);
        let x = play(&s, &[on(0, 57, 1.0)], 1.5);
        let x = &x[secs(0.4)..];
        let f0 = note_hz(57.0);
        // the strongest line of the f0 / 8 family beside the note
        let sub = [7.0, 9.0].map(|k| partial(x, f0 * k / 8.0)).into_iter().fold(0.0, f32::max);
        db(sub) - db(partial(x, f0))
    };
    let (pattern, plain) = (line(8.0), line(1.0));
    assert!(pattern > -30.0, "Steps 8 Hits 3: the sub-harmonic line is {pattern:.1} dB");
    assert!(plain < -80.0, "Steps 1: a sub-harmonic line at {plain:.1} dB");
}

/// Note B's ticks alone: (A + B) − A, both deterministic.
fn second_stream(s: &Settings, extra: &[synth_core::Event], seconds: f32) -> Vec<f32> {
    let a = [on(0, 57, 1.0)];
    let mut both = a.to_vec();
    both.extend_from_slice(extra);
    let (x, y) = (play(s, &a, seconds), play(s, &both, seconds));
    y.iter().zip(&x).map(|(y, x)| y - x).collect()
}

#[test]
fn shared_lock_counts_every_note_from_one_downbeat() {
    let pb = period(64, 6.0);
    let b_on = 48_000usize;
    // Shared: a tick on B's note-on, then B's grid from A's start
    let x = second_stream(&ticks(6.0, 1.0), &[on(b_on as u32, 64, 1.0)], 3.0);
    let t = onsets(&x, 100);
    assert!(t[0].abs_diff(b_on) <= 1, "B's note-on tick at {}", t[0]);
    for &at in &t[1..] {
        let n = (at as f64 / pb).round();
        assert!((at as f64 - n * pb).abs() <= 1.0, "a shared tick at {at}, off the grid n × {pb:.1}");
        assert!(at as f64 - b_on as f64 >= 0.5 * pb - 1.0, "a grid tick {at} too close to the note-on tick");
    }
    assert!(t.len() > 5);
    // Free: from B's own start
    let x = second_stream(&ticks(6.0, 0.0), &[on(b_on as u32, 64, 1.0)], 3.0);
    for (k, &at) in onsets(&x, 100).iter().enumerate() {
        let want = b_on as f64 + k as f64 * pb;
        assert!((at as f64 - want).abs() <= 1.0, "free tick {k} at {at}, not {want:.1}");
    }
}

#[test]
fn the_downbeat_resets_once_every_key_is_up() {
    let s = ticks(6.0, 1.0);
    let restart = 100_000usize;
    let x = play(&s, &[on(0, 57, 1.0), off(30_000, 57), on(restart as u32, 64, 1.0)], 3.5);
    let pb = period(64, 6.0);
    let t: Vec<usize> = onsets(&x, 100).into_iter().filter(|&t| t >= restart).collect();
    for (k, &at) in t.iter().enumerate() {
        let want = restart as f64 + k as f64 * pb;
        assert!((at as f64 - want).abs() <= 1.0, "tick {k} at {at}, not {want:.1}");
    }
    assert!(t.len() >= 8);
}

#[test]
fn snap_locks_a_fifth_to_three_against_two() {
    let mut s = ticks(6.0, 1.0);
    set(&mut s, "snap", 1.0);
    let a = onsets(&play(&s, &[on(0, 57, 1.0)], 20.0), 100);
    let b = onsets(&second_stream(&s, &[on(0, 64, 1.0)], 20.0), 100);
    // every third B tick meets every second A tick
    let mut met = 0;
    for m in 0.. {
        let (Some(&ta), Some(&tb)) = (a.get(2 * m), b.get(3 * m)) else { break };
        assert!(ta.abs_diff(tb) <= 1, "A tick {} at {ta}, B tick {} at {tb}", 2 * m, 3 * m);
        met += 1;
    }
    assert!(met >= 30, "only {met} meetings");
    // Snap 0: the tempered fifth
    set(&mut s, "snap", 0.0);
    let pa = fitted_period(&onsets(&play(&s, &[on(0, 57, 1.0)], 10.0), 100));
    let pb = fitted_period(&onsets(&second_stream(&s, &[on(0, 64, 1.0)], 10.0), 100));
    assert!((pa / pb - 1.4983).abs() < 0.0005, "rate ratio {:.5}", pa / pb);
}

#[test]
fn swing_delays_the_odd_ticks() {
    let mut s = ticks(6.0, 0.0);
    set(&mut s, "swing", 0.25);
    let p = period(57, 6.0);
    let t = onsets(&play(&s, &[on(0, 57, 1.0)], 3.0), 100);
    for (k, &at) in t.iter().take(10).enumerate() {
        let want = (k as f64 + if k % 2 == 1 { 0.25 } else { 0.0 }) * p;
        assert!((at as f64 - want).abs() <= 1.0, "tick {k} at {at}, not {want:.1}");
    }
}

#[test]
fn humanize_moves_ticks_repeatably() {
    let mut s = ticks(6.0, 0.0);
    set(&mut s, "humanize", 1.0);
    let p = period(57, 6.0);
    let x = play(&s, &[on(0, 57, 1.0)], 8.0);
    let t = onsets(&x, 100);
    let dev: Vec<f64> = t.iter().enumerate().skip(1).map(|(k, &at)| at as f64 - k as f64 * p).collect();
    let mean = dev.iter().sum::<f64>() / dev.len() as f64;
    let sd = (dev.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / dev.len() as f64).sqrt();
    assert!(sd >= 0.02 * p, "onset spread {sd:.1} samples, period {p:.0}");
    assert_eq!(x, play(&s, &[on(0, 57, 1.0)], 8.0));
}

#[test]
fn a_divide_sweep_never_doubles_a_tick() {
    let mut s = ticks(6.0, 0.0);
    let di = INFO.macros.iter().position(|m| m.id == "divide").unwrap();
    let spec = &INFO.macros[di];
    let mut synth = Synth::new(SR, BLOCK);
    let mut out = Vec::new();
    let (mut l, mut r) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    while out.len() < secs(2.2) {
        let t = out.len() as f32 / SR;
        s.parts[0].macros[di] = spec.unmap(6.0 * (1.0 - (t / 2.0).min(1.0)));
        let ev = [on(0, 33, 1.0)];
        synth.process(if out.is_empty() { &ev } else { &[] }, &mut l, &mut r, &s);
        out.extend_from_slice(&l);
    }
    let t = onsets(&out, 60);
    let shortest = period(33, 0.0);
    for w in t.windows(2) {
        assert!((w[1] - w[0]) as f64 >= 0.5 * shortest, "ticks at {} and {}", w[0], w[1]);
    }
    // about 26 ticks in the sweep and 11 after it
    assert!(t.len() > 30, "only {} ticks", t.len());
}

#[test]
fn the_brightest_longest_tone_stays_finite_and_under_0_dbfs() {
    let mut s = ratchet();
    set(&mut s, "divide", 0.0);
    set(&mut s, "steps", 1.0);
    set(&mut s, "ring", 1.0);
    set(&mut s, "gpitch", 24.0);
    set(&mut s, "tone", 16_000.0);
    let x = play(&s, &[on(0, 127, 1.0)], 10.0);
    assert!(x.iter().all(|v| v.is_finite()));
    assert!(peak(&x) < 1.0, "peak {:.2}", peak(&x));
}

#[test]
fn every_macro_at_its_extremes_stays_finite() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for v in [0.0, 1.0] {
            let mut s = ratchet();
            s.parts[0].macros[i] = v;
            let x = play(&s, &[on(0, 60, 1.0), on(100, 67, 1.0), on(200, 127, 1.0), on(300, 0, 1.0)], 0.5);
            assert!(x.iter().all(|v| v.is_finite()), "{} at {v}", spec.id);
            assert!(peak(&x) < 4.0, "{} at {v}: peak {}", spec.id, peak(&x));
        }
    }
}

#[test]
fn the_same_phrase_renders_the_same_twice() {
    let mut s = ratchet();
    set(&mut s, "humanize", 0.7);
    set(&mut s, "grain", 1.0);
    let ev = [on(0, 57, 1.0), on(1000, 64, 0.8), on(30_000, 60, 0.6), off(40_000, 57)];
    assert_eq!(play(&s, &ev, 1.5), play(&s, &ev, 1.5));
}

#[test]
fn a_released_note_falls_silent_and_stays_fast() {
    let mut s = ratchet();
    set(&mut s, "divide", 2.0);
    let x = play(&s, &[on(0, 57, 1.0), off(secs(0.5) as u32, 57)], 6.0);
    assert!(db(peak(&x[secs(0.5 + 0.05 + 0.05)..])) < -80.0);
    let t = std::time::Instant::now();
    play(&s, &[on(0, 57, 1.0), off(100, 57)], 10.0);
    assert!(t.elapsed().as_secs_f32() < 2.0);
}

/// Voices only read shared state while rendering (D35), so their order doesn't matter.
#[test]
fn voices_render_the_same_in_either_order() {
    let run = |descending: bool| {
        let mut e = Ratchet::default();
        e.reset(SR, BLOCK);
        let mut macros = EngineKind::Ratchet.default_macros();
        macros[1] = 1.0; // Snap
        let ctx = |note: f32, clock: u64| VoiceCtx { note, key: note as u8, velocity: 1.0, played_velocity: 1.0, clock, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
        let notes = [57.0, 61.0, 64.0];
        let mut out = vec![vec![0.0f32; 0]; 3];
        let mut busy = [false; SLOTS];
        for chunk in 0..200u64 {
            let clock = chunk * 64;
            if chunk < 3 {
                e.start(chunk as usize, &ctx(notes[chunk as usize], clock));
                busy[chunk as usize] = true;
            }
            if chunk == 100 {
                e.release(0);
            }
            e.begin_chunk(64, &busy);
            let order: Vec<usize> = if descending { (0..3).rev().collect() } else { (0..3).collect() };
            for v in order {
                if !busy[v] {
                    continue;
                }
                let (mut l, mut r) = ([0.0f32; 64], [0.0f32; 64]);
                e.render(v, &ctx(notes[v], clock), &mut l, &mut r);
                out[v].extend_from_slice(&l);
            }
        }
        out
    };
    assert_eq!(run(false), run(true));
}
