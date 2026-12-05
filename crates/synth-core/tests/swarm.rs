//! The Swarm (flocking oscillators) engine: the flock folds onto the note, starts
//! scattered, keeps its spacing, calms at Energy 0 and keeps moving at 1, never flies
//! faster than Speed max, is mono at Width 0 and wide at 1, scatters again on key-up
//! with Dispersal, renders the same every time, and stays finite at every macro's ends.
//! The flock's state is read straight from the engine; the sound through the rack.

mod common;
use common::*;
use synth_core::engine::{Instrument, VoiceCtx, MACROS};
use synth_core::engines::swarm::{spacing, Swarm, BIRDS, INFO};
use synth_core::envelope::Adsr;
use synth_core::{note_hz, EngineKind, Event, Settings, Synth};

/// Part 1 on Swarm, the amp envelope holding.
fn swarm() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Swarm;
    p.macros = EngineKind::Swarm.default_macros();
    p.amp = Adsr { attack: 0.001, decay: 0.1, sustain: 1.0, release: 2.0 };
    s
}

fn index(id: &str) -> usize {
    INFO.macros.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no macro {id}"))
}

fn with(pairs: &[(&str, f32)]) -> Settings {
    let mut s = swarm();
    for &(id, v) in pairs {
        let i = index(id);
        s.parts[0].macros[i] = INFO.macros[i].unmap(v);
    }
    s
}

/// Left and right of `events` through the rack.
fn stereo(s: &Settings, events: &[Event], seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let mut synth = Synth::new(SR, BLOCK);
    let total = (seconds * SR) as usize;
    let (mut outl, mut outr) = (Vec::with_capacity(total), Vec::with_capacity(total));
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut pos = 0;
    while pos < total {
        let n = BLOCK.min(total - pos);
        let block: Vec<Event> = events.iter().filter(|e| (e.time as usize) >= pos && (e.time as usize) < pos + n).map(|e| Event::new(e.time - pos as u32, e.msg)).collect();
        synth.process(&block, &mut l[..n], &mut r[..n], s);
        outl.extend_from_slice(&l[..n]);
        outr.extend_from_slice(&r[..n]);
        pos += n;
    }
    (outl, outr)
}

fn play(s: &Settings, note: u8, seconds: f32) -> Vec<f32> {
    stereo(s, &[on(0, note, 0.8)], seconds).0
}

/// The engine on its own, for its flock's state: one voice on `note`.
struct Flock {
    engine: Swarm,
    ctx: VoiceCtx,
    l: Vec<f32>,
    r: Vec<f32>,
}

impl Flock {
    fn new(s: &Settings, note: u8) -> Self {
        let mut macros = [0.0; MACROS];
        macros.copy_from_slice(&s.parts[0].macros);
        let ctx = VoiceCtx { note: note as f32, key: note, velocity: 0.8, played_velocity: 0.8, clock: 0, mod_wheel: 0.0, pressure: 0.0, brightness: 0.0, macros, sample_rate: SR, sustain: false, soft: false };
        let mut engine = Swarm::default();
        engine.reset(SR, 32);
        engine.start(0, &ctx);
        Flock { engine, ctx, l: vec![0.0; 32], r: vec![0.0; 32] }
    }

    /// Run `seconds` in 32-sample calls, handing each call's offsets to `each`.
    fn run(&mut self, seconds: f32, mut each: impl FnMut(&[f32; BIRDS])) {
        for _ in 0..(seconds * SR / 32.0) as usize {
            self.engine.render(0, &self.ctx, &mut self.l, &mut self.r);
            each(self.engine.offsets(0));
        }
    }

    fn birds(&self) -> usize {
        INFO.macros[index("birds")].map(self.ctx.macros[index("birds")]).round() as usize
    }
}

fn mean(x: &[f32]) -> f32 {
    x.iter().sum::<f32>() / x.len() as f32
}

fn std(x: &[f32]) -> f32 {
    let m = mean(x);
    (x.iter().map(|v| (v - m) * (v - m)).sum::<f32>() / x.len() as f32).sqrt()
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

const GATHER: &[(&str, f32)] = &[("gravity", 1.0), ("cohesion", 1.0), ("separation", 0.0), ("energy", 0.0), ("scatter", 1200.0), ("speed", 2000.0)];

#[test]
fn a_scattered_flock_folds_onto_the_note_within_two_seconds() {
    let s = with(GATHER);
    let mut f = Flock::new(&s, 57);
    let n = f.birds();
    let mut centre = 0.0;
    f.run(2.0, |off| centre = mean(&off[..n]));
    assert!(centre.abs() < 5.0, "the flock's centre is {centre:.1} cents from the note at 2 s");
    // and heard: one sine-like peak on the note
    let out = play(&with(&[GATHER, &[("shape", 2.0)]].concat()), 57, 2.8);
    let hz = peak_in(&out[secs(2.0)..secs(2.0) + 32_768], 200.0, 240.0);
    assert!(cents(hz, 220.0).abs() < 5.0, "{hz:.2} Hz at 2 s");
}

#[test]
fn a_note_starts_scattered_far_from_its_pitch() {
    let out = play(&with(&[("shape", 2.0), ("scatter", 1200.0), ("speed", 2000.0), ("gravity", 1.0), ("cohesion", 1.0), ("energy", 0.0)]), 57, 2.2);
    // energy more than 6 semitones from A3, against the same band at 2 s
    let far = |x: &[f32]| {
        let (s, n) = spectrum(x);
        let hz = |k: usize| k as f32 * SR / n as f32;
        s.iter().enumerate().filter(|&(k, _)| { let c = cents(hz(k).max(1.0), 220.0).abs(); c > 600.0 && c < 1300.0 }).map(|(_, v)| v * v).sum::<f32>()
    };
    let (start, settled) = (far(&out[..secs(0.05)]), far(&out[secs(2.0)..secs(2.05)]));
    let rise = 10.0 * (start / settled.max(1e-30)).log10();
    assert!(rise >= 20.0, "far energy is {rise:.1} dB above the settled flock's");
}

#[test]
fn separation_keeps_the_birds_apart() {
    let s = with(&[("separation", 1.0), ("energy", 0.0), ("gravity", 1.0), ("cohesion", 0.5)]);
    let mut f = Flock::new(&s, 57);
    let n = f.birds();
    let mut spread = 0.0;
    f.run(4.0, |off| spread = std(&off[..n]));
    assert!(spread >= spacing(1.0), "the flock spreads {spread:.1} cents, the spacing is {:.1}", spacing(1.0));
    // and without it the birds bunch up
    let mut f = Flock::new(&with(&[("separation", 0.0), ("energy", 0.0), ("gravity", 1.0), ("cohesion", 0.5)]), 57);
    let mut tight = 0.0;
    f.run(4.0, |off| tight = std(&off[..n]));
    assert!(tight < 0.25 * spread, "{tight:.1} cents without Separation, {spread:.1} with");
}

#[test]
fn energy_zero_settles_and_energy_one_keeps_the_flock_moving() {
    let settle = |energy: f32| {
        let mut f = Flock::new(&with(&[("energy", energy)]), 57);
        let n = f.birds();
        f.run(4.0, |_| {});
        // each bird's travel over the next 2 s, and the spread's movement
        let mut first: Option<[f32; BIRDS]> = None;
        let mut most = 0.0f32;
        let mut spreads = Vec::new();
        f.run(2.0, |off| {
            let base = *first.get_or_insert(*off);
            for i in 0..n {
                most = most.max((off[i] - base[i]).abs());
            }
            spreads.push(std(&off[..n]));
            // and every bird's offset, to see the whole flock move
        });
        (most, std(&spreads), n)
    };
    let (calm, _, _) = settle(0.0);
    assert!(calm < 1.0, "at Energy 0 a settled bird still moves {calm:.2} cents");
    let mut f = Flock::new(&with(&[("energy", 1.0)]), 57);
    let n = f.birds();
    f.run(2.0, |_| {});
    let mut all = Vec::new();
    f.run(2.0, |off| all.extend_from_slice(&off[..n]));
    let spread = std(&all);
    assert!(spread > 10.0, "at Energy 1 the birds' offsets over 2 s spread only {spread:.1} cents");
}

#[test]
fn no_bird_ever_flies_faster_than_speed_max() {
    for speed in [20.0, 200.0, 2000.0] {
        let s = with(&[("speed", speed), ("energy", 1.0), ("scatter", 1200.0), ("gravity", 1.0), ("separation", 1.0)]);
        let mut f = Flock::new(&s, 57);
        let limit = speed * 32.0 / SR * 1.0001 + 1e-4;
        let mut last = *f.engine.offsets(0);
        let mut fastest = 0.0f32;
        f.run(3.0, |off| {
            for i in 0..BIRDS {
                fastest = fastest.max((off[i] - last[i]).abs());
            }
            last = *off;
        });
        assert!(fastest <= limit, "at {speed} ct/s a bird moved {fastest:.4} cents in one call (limit {limit:.4})");
    }
}

#[test]
fn width_zero_is_mono_and_width_one_is_wide() {
    let (l, r) = stereo(&with(&[("width", 0.0)]), &[on(0, 57, 0.8)], 1.0);
    assert!(l.iter().zip(&r).all(|(a, b)| a == b), "Width 0 isn't mono");
    let (l, r) = stereo(&with(&[("width", 1.0)]), &[on(0, 57, 0.8)], 2.0);
    let (l, r) = (&l[secs(0.5)..], &r[secs(0.5)..]);
    let dot: f32 = l.iter().zip(r).map(|(a, b)| a * b).sum();
    let corr = dot / (l.iter().map(|a| a * a).sum::<f32>() * r.iter().map(|b| b * b).sum::<f32>()).sqrt();
    assert!(corr < 0.9, "at Width 1 the correlation is {corr:.2}");
}

#[test]
fn dispersal_scatters_the_flock_again_on_key_up() {
    let spread_after = |disperse: f32| {
        let mut f = Flock::new(&with(&[("disperse", disperse), ("energy", 0.0)]), 57);
        let n = f.birds();
        f.run(3.0, |_| {});
        let before = std(&f.engine.offsets(0)[..n]);
        f.engine.release(0);
        let mut after = 0.0;
        f.run(1.0, |off| after = std(&off[..n]));
        (before, after)
    };
    let (before, after) = spread_after(1.0);
    assert!(after >= 3.0 * before.max(1.0), "Dispersal 1: {before:.1} cents held, {after:.1} after key-up");
    let (before, after) = spread_after(0.0);
    assert!((after - before).abs() < 1.0, "Dispersal 0: {before:.1} cents held, {after:.1} after key-up");
}

#[test]
fn the_same_phrase_renders_the_same_every_time() {
    let s = swarm();
    let events = [on(0, 57, 0.8), on(4800, 64, 0.7), off(30_000, 57), off(40_000, 64)];
    assert_eq!(stereo(&s, &events, 1.5), stereo(&s, &events, 1.5));
}

#[test]
fn every_macro_at_either_end_stays_finite_and_under_full_scale() {
    for i in 0..INFO.macros.len() {
        for end in [0.0, 1.0] {
            let mut s = swarm();
            s.parts[0].macros[i] = end;
            for note in [33, 96] {
                let (l, r) = stereo(&s, &[on(0, note, 1.0), off(secs(9.0) as u32, note)], 10.0);
                for x in [&l, &r] {
                    assert!(x.iter().all(|v| v.is_finite()), "{} at {end}, key {note}: not finite", INFO.macros[i].id);
                    let p = peak(x);
                    assert!(p < 1.0, "{} at {end}, key {note}: peak {p:.3}", INFO.macros[i].id);
                }
            }
        }
    }
}

#[test]
fn a_note_sounds_at_a_sensible_level() {
    for shape in [0.0, 1.0, 2.0] {
        let out = play(&with(&[("shape", shape)]), 57, 2.0);
        let p = db(peak(&out[secs(0.5)..]));
        assert!((-12.0..0.0).contains(&p), "shape {shape}: peak {p:.1} dBFS");
    }
}

#[test]
fn the_flock_follows_the_note_and_keeps_its_pitch_on_any_key() {
    for note in [33u8, 57, 81] {
        let out = play(&with(&[GATHER, &[("shape", 2.0)]].concat()), note, 2.8);
        let want = note_hz(note as f32);
        let hz = peak_in(&out[secs(2.0)..secs(2.0) + 32_768], want * 0.95, want * 1.05);
        assert!(cents(hz, want).abs() < 5.0, "key {note}: {hz:.2} Hz, want {want:.2}");
    }
}

#[test]
fn a_released_note_fades_to_silence() {
    let (l, _) = stereo(&swarm(), &[on(0, 57, 0.8), off(secs(1.0) as u32, 57)], 4.5);
    let tail = db(rms(&l[secs(4.0)..]));
    assert!(tail < -90.0, "the tail is {tail:.1} dB");
    assert!(l[secs(4.0)..].iter().all(|v| v.abs() < 1e-3 && (v.abs() > 1e-30 || *v == 0.0)), "denormals in the tail");
}
