//! The CPU cost of the synth: microseconds per 512-sample block at 48 kHz, for each
//! engine at 1, 8 and 8 × 16 voices, and the cost of the master effects. It is a timing
//! table, not a pass/fail check, so it is ignored by default:
//!
//! ```sh
//! cargo test --release -p synth-core --test perf -- --ignored --nocapture
//! ```
//!
//! The README's performance table comes from its output. Prism also gets a row at 64
//! partials (with a check that 16 such voices run at least 3x faster than real time),
//! and Chorale with Ensemble at full. Kit, whose drums end on their own, is measured on
//! its costliest drum: every voice on a cymbal, at its longest. Hollow is measured bowed (16
//! modes), for the same reason. Grain also gets a row at its fullest cloud, and Lexi at its highest internal rate.
//! Ivory also gets a row as a pianist plays it, 32 keys under the pedal, with a check
//! that it stays under 20 % of real time.

use std::time::Instant;
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Msg, Settings, Synth};

const SR: f32 = 48_000.0;
const BLOCK: usize = 512;
/// Blocks measured after the warm-up (about 10 s of audio).
const BLOCKS: usize = 1_000;

/// The keys that play Kit's cymbal, lowest first.
fn cymbal_keys() -> impl Iterator<Item = u8> {
    (0..128u8).filter(|&k| synth_core::engines::drums::drum_for(k) == synth_core::engines::drums::Drum::Cymbal)
}

/// `parts` parts on `kind`, each holding `voices` notes, with or without the effects.
/// Returns the median µs per block.
fn cost(kind: EngineKind, parts: usize, voices: usize, fx: bool) -> f64 {
    cost_with(kind, parts, voices, fx, |_| {})
}

/// The same with the engine's macros changed by `tweak` (normalized values).
fn cost_with(kind: EngineKind, parts: usize, voices: usize, fx: bool, tweak: impl Fn(&mut [f32; 16])) -> f64 {
    let mut s = Settings::default();
    for (i, p) in s.parts.iter_mut().enumerate() {
        p.on = i < parts;
        p.channel = i as u8 + 1;
        p.engine = kind;
        p.macros = kind.default_macros();
        if kind == EngineKind::Drums {
            // Kit's drums end on their own: measure its costliest, the cymbal (six squares,
            // three filters), at its longest (5 s), so every voice rings throughout
            p.macros[12] = 1.0;
        }
        if kind == EngineKind::Hollow {
            // struck notes ring out and free their voices: measure the bow (Exciter is
            // its first macro, 0..2), which sustains and runs its friction every sample
            p.macros[0] = 0.5;
        }
        if kind == EngineKind::Bounce {
            // balls settle and free their voices: drop them from 4 m at Bounciness 0.98
            // with a 5 s ring, so they bounce (and the surface rings) throughout
            p.macros[0] = 1.0;
            p.macros[2] = 1.0;
            p.macros[6] = 1.0;
        }
        if kind == EngineKind::Mesh {
            // struck sheets ring out: give them the longest Decay (20 s, macro 6)
            p.macros[6] = 1.0;
        }
        tweak(&mut p.macros);
        p.voices = voices.max(1);
        p.amp = Adsr { attack: 0.005, decay: 0.1, sustain: 1.0, release: 0.3 };
        p.sends = if fx { [0.5; 3] } else { [0.0; 3] };
    }
    let mut synth = Synth::new(SR, BLOCK);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut events = Vec::new();
    for part in 0..parts {
        for v in 0..voices {
            // Kit: a different cymbal key for each voice (the map repeats by octaves)
            let key = if kind == EngineKind::Drums { cymbal_keys().nth(v).unwrap() } else { 36 + (v * 5 % 48) as u8 };
            events.push(Event::new(0, Msg::note_on(part as u8, key, 0.8)));
        }
    }
    synth.process(&events, &mut l, &mut r, &s);
    for _ in 0..50 {
        synth.process(&[], &mut l, &mut r, &s);
    }
    let held: usize = (0..parts).map(|p| synth.active_voices(p)).sum();
    assert_eq!(held, parts * voices, "every note is held");
    let mut times = Vec::with_capacity(BLOCKS);
    for _ in 0..BLOCKS {
        let t = Instant::now();
        synth.process(&[], &mut l, &mut r, &s);
        times.push(t.elapsed().as_secs_f64() * 1e6);
        std::hint::black_box(&l);
    }
    times.sort_by(f64::total_cmp);
    times[BLOCKS / 2]
}

#[test]
#[ignore = "a timing table: run with --ignored --nocapture in release"]
fn cost_per_block_for_every_engine() {
    let budget = BLOCK as f64 / SR as f64 * 1e6;
    println!("µs per {BLOCK}-sample block at {} kHz (real time is {budget:.0} µs), median of {BLOCKS}:", SR / 1000.0);
    println!("| Engine | 1 voice | 8 voices | 8 parts × 16 voices |");
    println!("|---|---|---|---|");
    for kind in EngineKind::ALL {
        let row = [cost(kind, 1, 1, false), cost(kind, 1, 8, false), cost(kind, 8, 16, false)];
        println!("| {} | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", kind.info().name, row[0], row[1], row[2], row[2] / budget * 100.0);
    }
    // Prism at its most expensive: every partial on (Partials is its first macro)
    let full = |m: &mut [f32; 16]| m[0] = 1.0;
    let row = [cost_with(EngineKind::Prism, 1, 1, false, full), cost_with(EngineKind::Prism, 1, 8, false, full), cost_with(EngineKind::Prism, 8, 16, false, full)];
    println!("| Prism, 64 partials | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    let sixteen = cost_with(EngineKind::Prism, 1, 16, false, full);
    assert!(sixteen < budget / 3.0, "16 Prism voices at 64 partials take {sixteen:.0} µs of {budget:.0}");
    // Chorale with Ensemble at full (Ensemble is its 11th macro): three singers a voice
    let section = |m: &mut [f32; 16]| m[10] = 1.0;
    let row = [cost_with(EngineKind::Chorale, 1, 1, false, section), cost_with(EngineKind::Chorale, 1, 8, false, section), cost_with(EngineKind::Chorale, 8, 16, false, section)];
    println!("| Chorale, Ensemble | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Quill at full registration (Registers is its first macro): three strings a key
    let all = |m: &mut [f32; 16]| m[0] = 1.0;
    let row = [cost_with(EngineKind::Harpsi, 1, 1, false, all), cost_with(EngineKind::Harpsi, 1, 8, false, all), cost_with(EngineKind::Harpsi, 8, 16, false, all)];
    println!("| Quill, 8' + 8' + 4' | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Grain's fullest cloud: Density 200 and Size 0.5 s, every voice at its 24 grains
    let full_cloud = |m: &mut [f32; 16]| {
        m[3] = 1.0;
        m[4] = 1.0;
    };
    let row = [cost_with(EngineKind::Granular, 1, 1, false, full_cloud), cost_with(EngineKind::Granular, 1, 8, false, full_cloud), cost_with(EngineKind::Granular, 8, 16, false, full_cloud)];
    println!("| Grain, 24 grains a voice | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Lexi at its highest internal rate
    let fast = |m: &mut [f32; 16]| m[10] = 1.0;
    let row = [cost_with(EngineKind::Speech, 1, 1, false, fast), cost_with(EngineKind::Speech, 1, 8, false, fast), cost_with(EngineKind::Speech, 8, 16, false, fast)];
    println!("| Lexi, Rate 24 kHz | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Ether through its costliest speaker, the twelve Palm strings (Speaker 3 of 0..3)
    let palm = |m: &mut [f32; 16]| {
        m[11] = 1.0;
        m[12] = 1.0;
    };
    let row = [cost_with(EngineKind::Theremin, 1, 1, false, palm), cost_with(EngineKind::Theremin, 1, 8, false, palm), cost_with(EngineKind::Theremin, 8, 16, false, palm)];
    println!("| Ether, Palm speaker | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Bellows on Stradella buttons (Buttons is macro 12): a chord of six reeds a key
    let stradella = |m: &mut [f32; 16]| m[11] = 1.0;
    let row = [cost_with(EngineKind::Reed, 1, 1, false, stradella), cost_with(EngineKind::Reed, 1, 8, false, stradella), cost_with(EngineKind::Reed, 8, 16, false, stradella)];
    println!("| Bellows, Stradella chords | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Undertow's Triad voicing (Voicing is macro 7): three combs a channel
    let triad = |m: &mut [f32; 16]| m[6] = 1.0;
    let row = [cost_with(EngineKind::Undertow, 1, 1, false, triad), cost_with(EngineKind::Undertow, 1, 8, false, triad), cost_with(EngineKind::Undertow, 8, 16, false, triad)];
    println!("| Undertow, Triad | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Fern's Leaf mode at Depth 8 (Mode macro 1, Depth macro 3): 64 harmonics, 8 levels each
    let leaf = |m: &mut [f32; 16]| {
        m[0] = 1.0;
        m[2] = 1.0;
    };
    let row = [cost_with(EngineKind::Fern, 1, 1, false, leaf), cost_with(EngineKind::Fern, 1, 8, false, leaf), cost_with(EngineKind::Fern, 8, 16, false, leaf)];
    println!("| Fern, Leaf at Depth 8 | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Bounce with 8 balls a note (Balls is macro 4)
    let eight = |m: &mut [f32; 16]| m[3] = 1.0;
    let row = [cost_with(EngineKind::Bounce, 1, 1, false, eight), cost_with(EngineKind::Bounce, 1, 8, false, eight), cost_with(EngineKind::Bounce, 8, 16, false, eight)];
    println!("| Bounce, 8 balls | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Life at its busiest: Rule 30 from a Random seed (about half of 32 cells alive)
    let busy = |m: &mut [f32; 16]| {
        m[0] = 30.0 / 255.0;
        m[2] = 1.0;
    };
    let row = [cost_with(EngineKind::Life, 1, 1, false, busy), cost_with(EngineKind::Life, 1, 8, false, busy), cost_with(EngineKind::Life, 8, 16, false, busy)];
    println!("| Life, Rule 30 scattered | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Mesh at its heaviest: the largest grid (12 × 12, Size macro 0) at full Stiffness
    // (macro 8), which adds the plate term and more substeps
    let heavy = |m: &mut [f32; 16]| {
        m[0] = 1.0;
        m[8] = 1.0;
    };
    let row = [cost_with(EngineKind::Mesh, 1, 1, false, heavy), cost_with(EngineKind::Mesh, 1, 8, false, heavy), cost_with(EngineKind::Mesh, 8, 16, false, heavy)];
    println!("| Mesh, 12 × 12 stiff | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Sympathy at its busiest: 16 partials, bowed (every partial's bow sine runs), full
    // Coupling and a wide Reach (every partial has a sympathetic sine and a long search)
    let bowed = |m: &mut [f32; 16]| {
        m[0] = 1.0;
        m[2] = 1.0;
        m[6] = 1.0;
        m[7] = 1.0;
    };
    let row = [cost_with(EngineKind::Sympathy, 1, 1, false, bowed), cost_with(EngineKind::Sympathy, 1, 8, false, bowed), cost_with(EngineKind::Sympathy, 8, 16, false, bowed)];
    println!("| Sympathy, bowed and coupled | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Squall as a full storm: Intensity and Drops at the top (the drop pool always busy)
    let storm = |m: &mut [f32; 16]| {
        m[0] = 1.0;
        m[4] = 1.0;
    };
    let row = [cost_with(EngineKind::Squall, 1, 1, false, storm), cost_with(EngineKind::Squall, 1, 8, false, storm), cost_with(EngineKind::Squall, 8, 16, false, storm)];
    println!("| Squall, full storm | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Rust with every wear and noise source up, both heads apart
    let worn = |m: &mut [f32; 16]| {
        for k in [3, 4, 5, 6, 7, 8, 9, 10] {
            m[k] = 1.0;
        }
    };
    let row = [cost_with(EngineKind::Rust, 1, 1, false, worn), cost_with(EngineKind::Rust, 1, 8, false, worn), cost_with(EngineKind::Rust, 8, 16, false, worn)];
    println!("| Rust, every wear up | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Huddle at its busiest: 16 saws a note
    let crowd = |m: &mut [f32; 16]| {
        m[0] = 2.0 / 3.0;
        m[1] = 1.0;
    };
    let row = [cost_with(EngineKind::Huddle, 1, 1, false, crowd), cost_with(EngineKind::Huddle, 1, 8, false, crowd), cost_with(EngineKind::Huddle, 8, 16, false, crowd)];
    println!("| Huddle, 16 saws a note | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Shard with every glitch on, both sides their own, crossfades and the crusher
    let broken = |m: &mut [f32; 16]| {
        for k in [4, 5, 6, 7, 8, 9, 13] {
            m[k] = 1.0;
        }
        m[10] = 0.3;
        m[11] = 0.5;
    };
    let row = [cost_with(EngineKind::Shard, 1, 1, false, broken), cost_with(EngineKind::Shard, 1, 8, false, broken), cost_with(EngineKind::Shard, 8, 16, false, broken)];
    println!("| Shard, every glitch on | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Drip at its busiest: 400 drops a second, the pool and the splash full
    let brook = |m: &mut [f32; 16]| {
        m[0] = 1.0;
        m[6] = 1.0;
        m[7] = 1.0;
    };
    let row = [cost_with(EngineKind::Drip, 1, 1, false, brook), cost_with(EngineKind::Drip, 1, 8, false, brook), cost_with(EngineKind::Drip, 8, 16, false, brook)];
    println!("| Drip, 400 drops a second | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Haze at its fullest: 32 bands a note, both sides independent
    let fog = |m: &mut [f32; 16]| {
        m[1] = 1.0;
        m[9] = 1.0;
    };
    let row = [cost_with(EngineKind::Haze, 1, 1, false, fog), cost_with(EngineKind::Haze, 1, 8, false, fog), cost_with(EngineKind::Haze, 8, 16, false, fog)];
    println!("| Haze, 32 bands a note | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Spiral at its fullest: 32 harmonic partials (all below Nyquist), shimmering
    let full = |m: &mut [f32; 16]| {
        m[0] = 0.0;
        m[3] = 1.0;
        m[8] = 0.5;
    };
    let row = [cost_with(EngineKind::Spiral, 1, 1, false, full), cost_with(EngineKind::Spiral, 1, 8, false, full), cost_with(EngineKind::Spiral, 8, 16, false, full)];
    println!("| Spiral, 32 partials | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Helix at its fullest: six saw strands, each a spinning stereo pair
    let full = |m: &mut [f32; 16]| {
        m[3] = 1.0;
        m[7] = 1.0;
    };
    let row = [cost_with(EngineKind::Helix, 1, 1, false, full), cost_with(EngineKind::Helix, 1, 8, false, full), cost_with(EngineKind::Helix, 8, 16, false, full)];
    println!("| Helix, six saw strands | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Cicada at its fullest chorus: eight callers a note, three ribs each
    let full = |m: &mut [f32; 16]| {
        m[5] = 1.0;
    };
    let row = [cost_with(EngineKind::Cicada, 1, 1, false, full), cost_with(EngineKind::Cicada, 1, 8, false, full), cost_with(EngineKind::Cicada, 8, 16, false, full)];
    println!("| Cicada, 8 callers | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Corona at its costliest: five drifting oscillators in an FM ring, resonant and driven
    let full = |m: &mut [f32; 16]| {
        m[7] = 1.0;
        m[13] = 0.8;
        m[15] = 1.0;
    };
    let row = [cost_with(EngineKind::Corona, 1, 1, false, full), cost_with(EngineKind::Corona, 1, 8, false, full), cost_with(EngineKind::Corona, 8, 16, false, full)];
    println!("| Corona, Drone with FM and Drive | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    // Ivory as a pianist plays it: one part, 32 keys struck and let go under the pedal,
    // so every damper is up and all 88 keys' sympathetic strings are open
    let pedal = ivory_pedal_down(32);
    println!("| Ivory, 32 voices, pedal down | | | {pedal:.0} ({:.0} % of real time) |", pedal / budget * 100.0);
    // Walnut driven into the loop, with Emphasis up: the 2× ladder at its busiest
    let hot = |m: &mut [f32; 16]| {
        m[7] = 1.0;
        m[9] = 0.8;
    };
    let row = [cost_with(EngineKind::Walnut, 1, 1, false, hot), cost_with(EngineKind::Walnut, 1, 8, false, hot), cost_with(EngineKind::Walnut, 8, 16, false, hot)];
    println!("| Walnut, Drive 1 and Emphasis 0.8 | {:.0} | {:.0} | {:.0} ({:.0} % of real time) |", row[0], row[1], row[2], row[2] / budget * 100.0);
    let walnut = cost_with(EngineKind::Walnut, 2, 16, false, hot);
    assert!(walnut < 0.3 * budget, "32 Walnut voices at Drive 1 take {walnut:.0} µs of {budget:.0}");
    // the three effects, all on and fed: one Sine voice with and without sends
    println!("Chorus + delay + reverb: {:.0} µs per block", cost(EngineKind::Sine, 1, 1, true) - cost(EngineKind::Sine, 1, 1, false));
}

/// Ivory on one part: the pedal down, then `voices` keys struck (velocity 0.8) and let go
/// at once; the pedal holds them. The median µs per block, measured from 1 s in.
fn ivory_pedal_down(voices: usize) -> f64 {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Ivory;
    p.macros = EngineKind::Ivory.default_macros();
    p.voices = voices;
    for q in s.parts.iter_mut().skip(1) {
        q.on = false;
    }
    let mut synth = Synth::new(SR, BLOCK);
    let (mut l, mut r) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    let mut events = vec![Event::new(0, Msg::Sustain { channel: 0, depth: 1.0 })];
    for v in 0..voices {
        events.push(Event::new(1, Msg::note_on(0, 28 + (v * 7 % 60) as u8, 0.8)));
    }
    synth.process(&events, &mut l, &mut r, &s);
    let offs: Vec<Event> = (0..voices).map(|v| Event::new(0, Msg::note_off(0, 28 + (v * 7 % 60) as u8))).collect();
    synth.process(&offs, &mut l, &mut r, &s);
    for _ in 0..100 {
        synth.process(&[], &mut l, &mut r, &s);
    }
    assert_eq!(synth.active_voices(0), voices, "the pedal holds every key");
    let mut times = Vec::with_capacity(BLOCKS);
    for _ in 0..BLOCKS {
        let t = Instant::now();
        synth.process(&[], &mut l, &mut r, &s);
        times.push(t.elapsed().as_secs_f64() * 1e6);
        std::hint::black_box(&l);
    }
    times.sort_by(f64::total_cmp);
    times[BLOCKS / 2]
}

#[test]
#[ignore = "a timing check: run with --ignored in release"]
fn ivory_with_the_pedal_down_fits_its_budget() {
    // the plan's budget: 32 voices and the body under 20 % of one core
    let budget = BLOCK as f64 / SR as f64 * 1e6;
    let cost = ivory_pedal_down(32);
    println!("Ivory, 32 voices, pedal down: {cost:.0} µs ({:.0} % of real time)", cost / budget * 100.0);
    assert!(cost < 0.2 * budget, "{cost:.0} µs of {budget:.0}");
}
