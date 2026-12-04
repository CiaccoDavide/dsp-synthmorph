//! The master effects, heard from outside: the delay's echo lands on its sample, the
//! reverb decays in the time it says, a part that sends nothing stays bit-identical,
//! the chain order decides what feeds what, and nothing clicks, explodes or allocates.

mod common;
use common::*;
use synth_core::envelope::Adsr;
use synth_core::fx::{self, delay::Delay, reverb::Reverb, FxOrder, CHORUS, DELAY, REVERB};
use synth_core::modulation::Sync;
use synth_core::{Settings, Synth};

/// A short click on part 1: a fast note through a sine, so the effects get an impulse-like input.
fn click_settings() -> Settings {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.001, decay: 0.002, sustain: 0.0, release: 0.002 };
    s.parts[0].level = 1.0;
    s
}

/// Only `unit` on, at full level; everything else off.
fn only(s: &mut Settings, unit: usize) {
    s.fx.chorus.on = unit == CHORUS;
    s.fx.delay.on = unit == DELAY;
    s.fx.reverb.on = unit == REVERB;
    s.fx.chorus.level = 1.0;
    s.fx.delay.level = 1.0;
    s.fx.reverb.level = 1.0;
}

/// Feed `fx` one unit impulse and `n - 1` zeros; return the left output.
fn impulse(n: usize, mut tick: impl FnMut(f32, f32) -> (f32, f32)) -> Vec<f32> {
    (0..n).map(|i| tick(if i == 0 { 1.0 } else { 0.0 }, 0.0).0).collect()
}

fn first_above(x: &[f32], level: f32, from: usize) -> usize {
    from + x[from..].iter().position(|v| v.abs() > level).expect("something above the level")
}

#[test]
fn the_delay_echo_arrives_at_the_set_time() {
    for (secs, sync, tempo, want) in [(0.25, Sync::Off, 120.0, 12_000usize), (0.1234, Sync::Off, 120.0, 5923), (1.0, Sync::Eighth, 120.0, 12_000), (1.0, Sync::QuarterDotted, 100.0, 43_200)] {
        let mut d = Delay::new(SR);
        let mut p = fx::DelayParams { time: secs, sync, feedback: 0.0, damp: 0.0, ..Default::default() };
        p.pingpong = false;
        let mut out = vec![0.0f32; want + 100];
        let mut in_l = vec![0.0f32; out.len()];
        in_l[0] = 1.0;
        let in_r = vec![0.0f32; out.len()];
        let mut out_r = vec![0.0f32; out.len()];
        d.process(&in_l, &in_r, &mut out, &mut out_r, &p, tempo);
        let at = out.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
        assert!(at.abs_diff(want) <= 1, "{secs} s / {sync:?} at {tempo} BPM: echo at sample {at}, want {want}");
        // a fractional delay splits the impulse between two samples
        let echo: f32 = out[at - 1..=at + 1].iter().sum();
        assert!((echo - 1.0).abs() < 1e-3, "the echo is the impulse, at full level: {echo}");
    }
}

#[test]
fn delay_feedback_repeats_the_echo_and_ping_pong_alternates_sides() {
    let mut d = Delay::new(SR);
    let p = fx::DelayParams { time: 0.1, feedback: 0.5, damp: 0.0, pingpong: true, ..Default::default() };
    let n = 4900 * 4;
    let mut in_l = vec![0.0f32; n];
    in_l[0] = 1.0;
    let in_r = vec![0.0f32; n];
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    d.process(&in_l, &in_r, &mut l, &mut r, &p, 120.0);
    let (e1, e2) = (4800, 9600);
    // ping-pong: the first echo on the left (half the input: it takes the mono sum), the next on the right
    assert!(l[e1] > 0.4 && r[e1].abs() < 1e-6, "first echo left: {} / {}", l[e1], r[e1]);
    assert!(r[e2] > 0.2 && l[e2].abs() < 1e-6, "second echo right: {} / {}", l[e2], r[e2]);
}

/// RT60 from the energy decay curve (Schroeder), fitted between -5 and -35 dB.
fn rt60(x: &[f32]) -> f32 {
    let mut edc: Vec<f64> = x.iter().map(|v| (*v as f64) * (*v as f64)).collect();
    for i in (0..edc.len() - 1).rev() {
        edc[i] += edc[i + 1];
    }
    let total = edc[0];
    let db: Vec<f64> = edc.iter().map(|e| 10.0 * (e / total).max(1e-30).log10()).collect();
    let at = |level: f64| db.iter().position(|&d| d < level).unwrap() as f64;
    let (a, b) = (at(-5.0), at(-35.0));
    ((b - a) / SR as f64 * 60.0 / 30.0) as f32
}

#[test]
fn the_reverb_decays_in_the_set_time() {
    for decay in [0.5f32, 1.5, 4.0] {
        for size in [0.0f32, 0.5, 1.0] {
            let mut rv = Reverb::new(SR);
            let p = fx::ReverbParams { decay, size, damp: 0.0, predelay: 0.0, ..Default::default() };
            let out = impulse((decay * 2.0 * SR) as usize, |l, r| rv.tick(l, r, &p));
            let got = rt60(&out);
            assert!((got / decay - 1.0).abs() < 0.2, "decay {decay} s, size {size}: measured {got:.2} s");
        }
    }
}

#[test]
fn damping_shortens_the_highs_more_than_the_lows() {
    let mut rv = Reverb::new(SR);
    let p = fx::ReverbParams { decay: 2.0, damp: 1.0, predelay: 0.0, ..Default::default() };
    let out = impulse(secs(2.0), |l, r| rv.tick(l, r, &p));
    let early = &out[secs(0.2)..secs(0.2) + 8192];
    let late = &out[secs(1.0)..secs(1.0) + 8192];
    let tilt = |x: &[f32]| db(band_peak(x, 4_000.0, 8_000.0) / band_peak(x, 100.0, 400.0));
    assert!(tilt(late) < tilt(early) - 6.0, "highs fade faster: {:.1} dB early, {:.1} dB late", tilt(early), tilt(late));
}

#[test]
fn the_reverb_waits_for_its_predelay() {
    let mut rv = Reverb::new(SR);
    let p = fx::ReverbParams { predelay: 0.1, ..Default::default() };
    let out = impulse(secs(0.3), |l, r| rv.tick(l, r, &p));
    assert!(peak(&out[..secs(0.1)]) == 0.0, "silent before the predelay");
    assert!(peak(&out[secs(0.1)..]) > 0.0);
}

#[test]
fn a_part_that_sends_nothing_is_bit_identical_to_no_effects() {
    let mut fx_on = Settings::default();
    fx_on.parts[0].sends = [0.0; fx::FX];
    // another part sends everything, on another channel, and is not playing
    fx_on.parts[1].on = true;
    fx_on.parts[1].channel = 2;
    fx_on.parts[1].sends = [1.0; fx::FX];
    fx_on.fx.chorus.level = 1.0;
    fx_on.fx.delay.level = 1.0;
    fx_on.fx.reverb.level = 1.0;
    let mut fx_off = fx_on;
    fx_off.fx.chorus.on = false;
    fx_off.fx.delay.on = false;
    fx_off.fx.reverb.on = false;
    let events = [on(0, 60, 0.9), on(1000, 64, 0.7), off(20_000, 60), off(30_000, 64)];
    let a = render(&mut Synth::new(SR, BLOCK), &fx_on, &events, 1.0);
    let b = render(&mut Synth::new(SR, BLOCK), &fx_off, &events, 1.0);
    assert!(peak(&a) > 0.01);
    assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()), "the dry part changed");
}

#[test]
fn a_send_puts_the_part_into_the_effect() {
    let mut s = click_settings();
    only(&mut s, DELAY);
    s.fx.delay.time = 0.2;
    s.fx.delay.feedback = 0.0;
    let dry = render(&mut Synth::new(SR, BLOCK), &s, &[on(0, 69, 1.0)], 0.4);
    s.parts[0].sends[DELAY] = 1.0;
    let wet = render(&mut Synth::new(SR, BLOCK), &s, &[on(0, 69, 1.0)], 0.4);
    assert!(peak(&dry[secs(0.15)..]) < 1e-6, "no echo without a send");
    let echo = first_above(&wet, 0.05, secs(0.1));
    assert!(echo.abs_diff(secs(0.2)) < 100, "the echo comes 0.2 s after the note: sample {echo}");
}

#[test]
fn the_chain_order_decides_what_feeds_what() {
    // a part sends only to the delay; the reverb hears the echoes only when it comes after it
    let mut s = click_settings();
    s.fx.chorus.on = false;
    s.fx.delay.time = 0.1;
    s.fx.delay.feedback = 0.0;
    // one echo at 0.1 s and no repeats: anything after 0.3 s is reverb
    s.fx.delay.level = 1.0;
    s.fx.reverb.level = 1.0;
    s.parts[0].sends[DELAY] = 1.0;
    let mut tail = |order: [u8; 3]| {
        s.fx.order = FxOrder::from_units(order);
        let out = render(&mut Synth::new(SR, BLOCK), &s, &[on(0, 69, 1.0)], 1.0);
        rms(&out[secs(0.3)..])
    };
    let delay_first = tail([DELAY as u8, REVERB as u8, CHORUS as u8]);
    let reverb_first = tail([REVERB as u8, DELAY as u8, CHORUS as u8]);
    assert!(reverb_first == 0.0, "the reverb, before the delay, hears nothing: {reverb_first}");
    assert!(db(delay_first) > -90.0, "the reverb, after the delay, rings: {} dB", db(delay_first));
}

#[test]
fn the_order_moves_one_effect_at_a_time() {
    let o = FxOrder::default();
    assert_eq!(o.units(), [CHORUS as u8, DELAY as u8, REVERB as u8]);
    assert_eq!(o.moved(REVERB as u8, -1).units(), [CHORUS as u8, REVERB as u8, DELAY as u8]);
    assert_eq!(o.moved(CHORUS as u8, -1), o, "the first can't move earlier");
    assert_eq!(o.moved(CHORUS as u8, 1).moved(CHORUS as u8, 1).units(), [DELAY as u8, REVERB as u8, CHORUS as u8]);
    for i in 0..FxOrder::COUNT {
        let o = FxOrder(i as u8);
        assert_eq!(FxOrder::from_units(o.units()), o);
    }
}

#[test]
fn the_chorus_widens_the_pitch_and_never_clicks() {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.01, decay: 0.1, sustain: 1.0, release: 0.2 };
    s.parts[0].level = 0.5;
    only(&mut s, CHORUS);
    s.fx.chorus.depth = 1.0;
    s.fx.chorus.rate = 1.0;
    s.parts[0].sends[CHORUS] = 1.0;
    let out = render(&mut Synth::new(SR, BLOCK), &s, &[on(0, 69, 1.0)], 2.0);
    // the delayed copy drifts in pitch: windows a quarter LFO cycle apart disagree
    let a = peak_hz(&out[secs(0.5)..secs(0.5) + 8192]);
    let b = peak_hz(&out[secs(0.75)..secs(0.75) + 8192]);
    assert!((a - b).abs() > 0.2, "the chorus moves the pitch: {a:.2} vs {b:.2} Hz");
    // a pure sine plus its delayed copy: the steps stay those of a 440 Hz sine
    let step = max_step(&out[secs(0.05)..]);
    assert!(step < 2.0 * std::f32::consts::TAU * 440.0 / SR, "largest step {step}");
}

#[test]
fn a_send_change_never_clicks() {
    let mut s = Settings::default();
    s.parts[0].amp = Adsr { attack: 0.01, decay: 0.1, sustain: 1.0, release: 0.2 };
    s.parts[0].level = 0.5;
    only(&mut s, CHORUS);
    let mut synth = Synth::new(SR, BLOCK);
    let mut out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.5);
    s.parts[0].sends[CHORUS] = 1.0;
    out.extend(render(&mut synth, &s, &[], 0.5));
    let step = max_step(&out[secs(0.05)..]);
    assert!(step < 2.0 * std::f32::consts::TAU * 440.0 / SR, "largest step {step}");
}

#[test]
fn switching_an_effect_off_fades_it_and_frees_it() {
    let mut s = click_settings();
    only(&mut s, REVERB);
    s.fx.reverb.decay = 10.0;
    s.parts[0].sends[REVERB] = 1.0;
    let mut synth = Synth::new(SR, BLOCK);
    let mut out = render(&mut synth, &s, &[on(0, 69, 1.0)], 0.5);
    s.fx.reverb.on = false;
    out.extend(render(&mut synth, &s, &[], 0.5));
    assert!(max_step(&out[secs(0.45)..secs(0.55)]) < 0.05, "no click when it goes off");
    assert!(out[secs(0.6)..].iter().all(|&x| x == 0.0), "silent once off");
}

#[test]
fn the_tail_covers_the_longest_effect() {
    let mut p = fx::FxParams::default();
    p.reverb.decay = 3.0;
    p.reverb.predelay = 0.05;
    p.delay.on = false;
    p.chorus.on = false;
    let t = fx::tail_seconds(&p, 120.0);
    assert!((3.05..4.0).contains(&t), "reverb only: {t}");
    p.delay.on = true;
    p.delay.time = 0.5;
    p.delay.feedback = 0.5;
    // 0.5^10 is -60 dB: about 10 repeats of 0.5 s, then the reverb after them
    let t = fx::tail_seconds(&p, 120.0);
    assert!(t > 8.0, "delay into reverb: {t}");
    p.reverb.on = false;
    p.delay.on = false;
    assert_eq!(fx::tail_seconds(&p, 120.0), 0.0);
}

#[test]
fn every_effect_stays_finite_at_its_extremes() {
    for (feedback, decay, size, damp, depth, rate, time) in [(0.0, 0.2, 0.0, 0.0, 0.0, 0.05, 0.001), (0.95, 20.0, 1.0, 1.0, 1.0, 5.0, 4.0)] {
        let mut s = click_settings();
        s.parts[0].amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 0.1 };
        s.parts[0].sends = [1.0; fx::FX];
        s.fx.delay = fx::DelayParams { feedback, damp, time, pingpong: true, level: 1.0, ..Default::default() };
        s.fx.reverb = fx::ReverbParams { decay, size, damp, predelay: 0.2, level: 1.0, ..Default::default() };
        s.fx.chorus = fx::ChorusParams { depth, rate, level: 1.0, ..Default::default() };
        let out = render(&mut Synth::new(SR, BLOCK), &s, &[on(0, 40, 1.0), on(0, 64, 1.0), off(secs(2.0) as u32, 40)], 8.0);
        assert!(out.iter().all(|x| x.is_finite()));
        assert!(peak(&out) < 16.0, "peak {}", peak(&out));
    }
}
