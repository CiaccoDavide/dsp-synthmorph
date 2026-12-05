//! The Drawbar (tonewheel organ) engine, heard from outside: each drawbar at its ratio
//! (tonewheel tuning included), -3 dB a drawbar step, the top wheels folding back,
//! single-trigger percussion (also after a steal) and its decay times, a clean onset at
//! Click 0 and a short burst at Click 1, scanner vibrato at its rate and depth, and a
//! full registration with drive that stays under 0 dBFS.

mod common;
use common::*;
use synth_core::engines::organ::{wheel_hz, CENTS, INFO, RATIOS, VIB_DEPTH, VIB_HZ};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Settings, Synth};

const BARS: [&str; 9] = ["db16", "db513", "db8", "db4", "db223", "db2", "db135", "db113", "db1"];

/// Part 1 on Drawbar with its defaults; an organ envelope (5 ms attack, 30 ms release).
fn organ() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Organ;
    p.macros = EngineKind::Organ.default_macros();
    p.amp = Adsr { attack: 0.005, decay: 0.1, sustain: 1.0, release: 0.03 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

/// A registration ("888000000"), with no click, leakage or drive: the bare wheels.
fn registration(bars: &str) -> Settings {
    let mut s = organ();
    for (id, c) in BARS.iter().zip(bars.chars()) {
        set(&mut s, id, c.to_digit(10).unwrap() as f32);
    }
    for id in ["click", "leakage", "drive"] {
        set(&mut s, id, 0.0);
    }
    s
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, note, 1.0)], seconds)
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

/// The rising zero crossings of `x`, in samples, between samples.
fn crossings(x: &[f32]) -> Vec<f32> {
    x.windows(2).enumerate().filter(|(_, w)| w[0] < 0.0 && w[1] >= 0.0).map(|(i, w)| i as f32 + w[0] / (w[0] - w[1])).collect()
}

#[test]
fn each_drawbar_sounds_at_its_ratio() {
    for (k, id) in BARS.iter().enumerate() {
        let mut bars = ['0'; 9];
        bars[k] = '8';
        let s = registration(&bars.iter().collect::<String>());
        let out = play(&s, 57, 1.0);
        let want = note_hz(57.0) * RATIOS[k];
        let got = peak_in(&out[secs(0.2)..secs(0.2) + 32_768], 0.97 * want, 1.03 * want);
        let c = cents(got, want);
        assert!(c.abs() < 3.0, "{id}: {got:.2} Hz, {c:.2} cents from {want:.2}");
        assert!((c - CENTS[k]).abs() < 0.5, "{id}: {c:.2} cents, the wheel is tuned {:.1}", CENTS[k]);
    }
}

#[test]
fn each_drawbar_step_is_3_db_and_zero_is_silent() {
    let level = |step: u32| {
        let s = registration(&format!("00{step}000000"));
        db(partial(&play(&s, 57, 0.6)[secs(0.2)..secs(0.2) + 16_384], note_hz(57.0)))
    };
    for step in 1..8 {
        let fall = level(step) - level(step + 1);
        assert!((fall + 3.0).abs() < 0.5, "step {} to {step}: {fall:.2} dB", step + 1);
    }
    let silent = db(peak(&play(&registration("000000000"), 57, 0.5)));
    assert!(silent < -90.0, "every drawbar at 0: {silent:.1} dBFS");
}

#[test]
fn the_top_wheels_fold_back_below_6_and_a_half_khz() {
    let out = play(&registration("000000008"), 108, 0.6);
    let w = &out[secs(0.1)..secs(0.1) + 16_384];
    let above = db(band_peak(w, 6500.0, 23_000.0));
    let top = db(peak(w));
    assert!(above - top < -80.0, "{:.1} dB above 6.5 kHz", above - top);
    // where it went: the 1′ of C8 folds down three octaves
    let hz = peak_hz(w);
    assert!((cents(hz, wheel_hz(108.0, 8))).abs() < 3.0 && hz < 6000.0, "the 1′ sounds at {hz:.0} Hz");
}

#[test]
fn percussion_strikes_only_when_no_other_key_is_held() {
    let mut s = registration("888000000");
    set(&mut s, "perc", 2.0); // 3rd
    let third = 3.0 * note_hz(67.0);
    let burst = |events: &[synth_core::Event], at: f32| {
        let mut synth = Synth::new(SR, BLOCK);
        let out = render(&mut synth, &s, events, at + 0.2);
        db(partial(&out[secs(at)..secs(at) + 2048], third))
    };
    // G4 alone, then G4 while C4 is held (the C4's own strike has long decayed by then)
    let alone = burst(&[on(secs(0.6) as u32, 67, 1.0)], 0.6);
    let held = burst(&[on(0, 60, 1.0), on(secs(0.6) as u32, 67, 1.0)], 0.6);
    assert!(alone > -40.0 && alone > held + 30.0, "the 3rd at {alone:.1} dB alone, {held:.1} dB with a key held");
}

#[test]
fn a_stolen_held_voice_does_not_block_the_next_strike() {
    // one voice: C4 held, G4 steals it, both keys up, then A4 alone must strike
    let mut s = registration("888000000");
    set(&mut s, "perc", 1.0); // 2nd
    s.parts[0].voices = 1;
    let events = [on(0, 60, 1.0), on(secs(0.2) as u32, 67, 1.0), off(secs(0.4) as u32, 60), off(secs(0.5) as u32, 67), on(secs(1.0) as u32, 69, 1.0)];
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 1.2);
    let second = db(partial(&out[secs(1.0)..secs(1.0) + 2048], 2.0 * 440.0));
    let late = db(partial(&out[secs(1.15)..secs(1.15) + 2048], 2.0 * 440.0));
    assert!(second > -40.0 && second > late + 15.0, "A4's 2nd: {second:.1} dB at the strike, {late:.1} dB later");
}

#[test]
fn percussion_decays_in_its_fast_and_slow_times() {
    // the percussion alone: every drawbar down
    let fall = |decay: f32| {
        let mut s = registration("000000000");
        set(&mut s, "perc", 1.0);
        set(&mut s, "percdecay", decay);
        let out = play(&s, 57, 2.0);
        let w = secs(0.005);
        let start = rms(&out[secs(0.01)..secs(0.01) + w]);
        let t = (secs(0.01)..out.len() - w).step_by(48).find(|&i| rms(&out[i..i + w]) < start * 1e-3).unwrap();
        t as f32 / SR
    };
    let fast = fall(0.0);
    assert!((0.2..=0.4).contains(&fast), "Fast is down 60 dB at {fast:.2} s");
    let slow = fall(1.0);
    assert!((0.8..=1.5).contains(&slow), "Slow is down 60 dB at {slow:.2} s");
}

#[test]
fn click_zero_starts_clean_and_click_one_is_a_short_burst() {
    // the second difference of the output: the wheels (below 200 Hz here) barely show
    let hf = |x: &[f32]| rms(&x.windows(3).map(|w| w[2] - 2.0 * w[1] + w[0]).collect::<Vec<f32>>());
    let mut clean = registration("888000000");
    let out = play(&clean, 48, 0.5);
    let onset = max_step(&out[..secs(0.01)]);
    let held = max_step(&out[secs(0.2)..secs(0.3)]);
    assert!(onset <= 1.05 * held, "Click 0: max step {onset:.5} at the onset, {held:.5} held");
    set(&mut clean, "click", 1.0);
    let out = play(&clean, 48, 0.5);
    let (burst, after) = (hf(&out[..secs(0.005)]), hf(&out[secs(0.01)..secs(0.05)]));
    assert!(db(burst) - db(after) > 30.0, "Click 1: {:.1} dB in the first 5 ms, {:.1} dB after 10 ms", db(burst), db(after));
    let quiet = hf(&play(&registration("888000000"), 48, 0.1)[..secs(0.005)]);
    assert!(db(burst) - db(quiet) > 30.0, "Click 1 is only {:.1} dB over Click 0", db(burst) - db(quiet));
}

#[test]
fn v3_sweeps_the_pitch_at_6_9_hz_and_off_holds_it_still() {
    let track = |vibrato: f32| {
        let mut s = registration("008000000");
        set(&mut s, "vibrato", vibrato);
        let out = play(&s, 69, 3.5);
        let z = crossings(&out[secs(0.3)..]);
        // the frequency of each cycle, and when it was
        z.windows(2).map(|w| ((w[0] + w[1]) / 2.0 / SR, SR / (w[1] - w[0]))).collect::<Vec<(f32, f32)>>()
    };
    let still = track(0.0);
    let dev = still.iter().map(|&(_, f)| (f / 440.0 - 1.0).abs()).fold(0.0, f32::max);
    assert!(dev < 1e-3, "Off: the pitch moves {:.3} %", dev * 100.0);

    let swept = track(3.0);
    let mean = swept.iter().map(|&(_, f)| f).sum::<f32>() / swept.len() as f32;
    let (lo, hi) = swept.iter().fold((f32::MAX, f32::MIN), |(a, b), &(_, f)| (a.min(f), b.max(f)));
    // a delay swept by D/2 (1 - cos wt) moves the pitch by up to +-D/2 w
    let want = 0.5 * VIB_DEPTH[2] * std::f32::consts::TAU * VIB_HZ;
    let got = (hi - lo) / 2.0 / mean;
    assert!((got / want - 1.0).abs() < 0.15, "V3 sweeps +-{:.2} %, want +-{:.2} %", got * 100.0, want * 100.0);
    // the sweep's rate: whole cycles between its first and last upward crossing of the mean
    let ups: Vec<f32> = swept.windows(2).filter(|w| w[0].1 < mean && w[1].1 >= mean).map(|w| w[1].0).collect();
    let rate = (ups.len() - 1) as f32 / (ups[ups.len() - 1] - ups[0]);
    assert!((rate - VIB_HZ).abs() < 0.3, "the sweep runs at {rate:.2} Hz");
}

#[test]
fn every_drawbar_out_with_full_drive_stays_under_0_dbfs() {
    let mut s = registration("888888888");
    set(&mut s, "drive", 1.0);
    set(&mut s, "perc", 1.0);
    set(&mut s, "click", 1.0);
    for note in [24u8, 48, 72, 96] {
        let p = peak(&play(&s, note, 0.5));
        assert!(p < 1.0, "note {note}: peak {p:.3}");
    }
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = organ();
            s.parts[0].macros[i] = norm;
            for note in [24u8, 60, 108] {
                let out = play(&s, note, 0.4);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, note {note}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, note {note}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn one_note_at_full_velocity_peaks_between_minus_12_and_0_dbfs() {
    for (bars, drive) in [("888000000", 0.1), ("888888888", 0.6), ("838000000", 0.1), ("888000000", 1.0)] {
        let mut s = organ();
        for (id, c) in BARS.iter().zip(bars.chars()) {
            set(&mut s, id, c.to_digit(10).unwrap() as f32);
        }
        set(&mut s, "drive", drive);
        let p = db(peak(&play(&s, 48, 1.0)));
        assert!((-12.0..=0.0).contains(&p), "{bars}, drive {drive}: {p:.1} dBFS");
    }
}

#[test]
fn a_released_note_falls_to_silence() {
    let mut s = organ();
    set(&mut s, "vibrato", 6.0);
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &[on(0, 48, 1.0), off(secs(0.5) as u32, 48)], 1.2);
    assert!(db(peak(&out[secs(0.7)..])) < -80.0, "{:.1} dB after the release", db(peak(&out[secs(0.7)..])));
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let out = render(&mut synth, &organ(), &[on(0, 48, 1.0), off(secs(0.2) as u32, 48)], 5.0);
    assert!(out[secs(1.0)..].iter().all(|x| x.abs() < 1e-6));
    assert!(t.elapsed().as_secs_f32() < 2.5, "5 s took {:?}", t.elapsed());
}
