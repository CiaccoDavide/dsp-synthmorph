//! The Kit (drum machine) engine, heard from outside: the key map, the kick's pitch sweep,
//! settled tune and decay, hats with nothing low (no aliased whistle), the open hat
//! choked by the closed hat, the clap's three bursts, harder snares brighter, bend moving
//! the kick but not the drum, and one-shots that ignore key-up and free their voice when
//! they end (D34), even with the key held.

mod common;
use common::*;
use synth_core::engines::drums::{drum_for, Drum, INFO};
use synth_core::envelope::Adsr;
use synth_core::{EngineKind, Event, Msg, Settings, Synth};

const KICK: u8 = 36;
const SNARE: u8 = 38;
const CLAP: u8 = 39;
const CLOSED: u8 = 42;
const OPEN: u8 = 46;
const ALL_DRUMS: [u8; 11] = [36, 37, 38, 39, 41, 42, 45, 46, 48, 49, 56];

/// Part 1 on Kit with its defaults; the amp envelope is only a gate (a very long
/// release), so the drums' own envelopes are what is heard.
fn kit() -> Settings {
    let mut s = Settings::default();
    let p = &mut s.parts[0];
    p.engine = EngineKind::Drums;
    p.macros = EngineKind::Drums.default_macros();
    p.amp = Adsr { attack: 0.0005, decay: 0.1, sustain: 1.0, release: 30.0 };
    s
}

fn set(s: &mut Settings, id: &str, v: f32) {
    let (i, spec) = INFO.macros.iter().enumerate().find(|(_, m)| m.id == id).unwrap_or_else(|| panic!("no macro {id}"));
    s.parts[0].macros[i] = spec.unmap(v);
}

fn hit(s: &Settings, key: u8, velocity: f32, seconds: f32) -> Vec<f32> {
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, s, &[on(0, key, velocity)], seconds)
}

fn at(t: f32) -> u32 {
    secs(t) as u32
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

fn centroid(x: &[f32]) -> f32 {
    let (s, n) = spectrum(x);
    let (mut num, mut den) = (0.0, 0.0);
    for (k, &a) in s.iter().enumerate().skip(1) {
        num += a * k as f32 * SR / n as f32;
        den += a;
    }
    num / den.max(1e-12)
}

/// The power between `lo` and `hi` Hz, in dB.
fn band_power(x: &[f32], lo: f32, hi: f32) -> f32 {
    let (s, n) = spectrum(x);
    let bin = |hz: f32| ((hz * n as f32 / SR) as usize).min(s.len() - 1);
    db(s[bin(lo)..bin(hi)].iter().map(|a| a * a).sum::<f32>().sqrt())
}

/// The level in dB of frames of `ms` milliseconds.
fn envelope(x: &[f32], ms: f32) -> Vec<f32> {
    x.chunks(secs(ms / 1000.0)).map(|c| db(peak(c))).collect()
}

#[test]
fn every_gm_key_plays_its_drum() {
    use Drum::*;
    for (key, drum) in [(36, Kick), (37, Rim), (38, Snare), (39, Clap), (41, TomLow), (42, ClosedHat), (45, TomMid), (46, OpenHat), (48, TomHigh), (49, Cymbal), (56, Cowbell)] {
        assert_eq!(drum_for(key), drum, "key {key}");
    }
    // the extra GM keys, and the map repeated by octaves
    for (key, drum) in [(35, Kick), (40, Snare), (44, ClosedHat), (51, Cymbal), (24, Kick), (60, TomHigh), (72, TomHigh), (0, Kick), (127, Cymbal)] {
        assert_eq!(drum_for(key), drum, "key {key}");
    }
}

#[test]
fn the_kick_is_low_and_the_snare_is_bright() {
    let c = |key: u8| centroid(&hit(&kit(), key, 0.8, 0.3)[..secs(0.2)]);
    let (kick, snare) = (c(KICK), c(SNARE));
    assert!(kick < 150.0, "the kick's centroid is {kick:.0} Hz");
    assert!(snare > 1000.0, "the snare's centroid is {snare:.0} Hz");
}

#[test]
fn the_kick_starts_high_and_settles_to_its_tune() {
    let out = hit(&kit(), KICK, 0.8, 0.4);
    let settled = peak_in(&out[secs(0.1)..secs(0.3)], 30.0, 80.0);
    assert!((settled / 50.0 - 1.0).abs() < 0.02, "settles at {settled:.2} Hz, Kick tune is 50");
    // the first half cycle (the phase starts at 0, so the first downward crossing ends it)
    let half = out.windows(2).position(|w| w[0] > 0.0 && w[1] <= 0.0).unwrap() as f32 + 1.0;
    let start = SR / (2.0 * half);
    assert!(start >= 100.0, "the first half cycle is at {start:.0} Hz");
}

#[test]
fn the_kick_is_60_db_down_after_kick_decay() {
    for decay in [0.2, 0.5, 1.5] {
        let mut s = kit();
        set(&mut s, "kickdecay", decay);
        let e = envelope(&hit(&s, KICK, 0.8, decay * 1.6), 5.0);
        let top = e.iter().cloned().fold(f32::MIN, f32::max);
        let t = e.iter().position(|&d| d < top - 60.0).expect("never 60 dB down") as f32 * 0.005;
        assert!((t / decay - 1.0).abs() <= 0.2, "Kick decay {decay}: 60 dB down after {t:.3} s");
    }
}

#[test]
fn the_hats_have_nothing_low_and_no_aliased_whistle() {
    for tone in [0.5, 1.0, 2.0] {
        let mut s = kit();
        set(&mut s, "hattone", tone);
        let out = hit(&s, CLOSED, 1.0, 0.2);
        let w = &out[..8192];
        let (low, high) = (band_power(w, 20.0, 2000.0), band_power(w, 6000.0, 20000.0));
        assert!(high - low >= 30.0, "Hat tone {tone}: under 2 kHz is only {:.1} dB under 6 kHz and up", high - low);
    }
}

#[test]
fn a_closed_hat_chokes_the_open_hat() {
    // the hats are deterministic (squares, phases reset), so the open hat alone is the
    // difference between both and the closed hat alone
    let s = kit();
    let mut a = Synth::new(SR, BLOCK);
    let both = render(&mut a, &s, &[on(0, OPEN, 0.9), on(at(0.1), CLOSED, 0.9)], 0.3);
    let mut b = Synth::new(SR, BLOCK);
    let closed = render(&mut b, &s, &[on(at(0.1), CLOSED, 0.9)], 0.3);
    let open: Vec<f32> = both.iter().zip(&closed).map(|(x, y)| x - y).collect();
    let before = db(peak(&open[secs(0.09)..secs(0.1)]));
    let after = db(peak(&open[secs(0.13)..secs(0.14)]));
    assert!(before - after >= 40.0, "the open hat falls only {:.1} dB in the 30 ms after the closed hat", before - after);
    // and without the closed hat it rings on
    let alone = hit(&s, OPEN, 0.9, 0.3);
    assert!(db(peak(&alone[secs(0.13)..secs(0.14)])) > before - 10.0);
}

#[test]
fn the_clap_has_three_bursts_in_its_first_40_ms() {
    // four claps in a row (each on its own voice, with its own noise), 0.5 s apart
    let events: Vec<Event> = (0..4).map(|k| on(at(0.5 * k as f32), CLAP, 0.9)).collect();
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &kit(), &events, 2.0);
    for k in 0..4 {
        let start = secs(0.5 * k as f32);
        // the level of 2 ms frames
        let e: Vec<f32> = out[start..start + secs(0.04)].chunks(secs(0.002)).map(|c| db(rms(c))).collect();
        let top = e.iter().cloned().fold(f32::MIN, f32::max);
        // local maxima (over +-4 ms) within 12 dB of the loudest that rise at least 8 dB
        // from the dip before them: bursts, not the tail's noise
        let mut peaks = Vec::new();
        let mut dip = f32::MIN;
        for i in 0..e.len() {
            dip = dip.min(e[i]);
            let local = (i.saturating_sub(2)..(i + 3).min(e.len())).all(|j| e[j] <= e[i]);
            if local && e[i] > top - 12.0 && (peaks.is_empty() || e[i] - dip >= 8.0) {
                peaks.push(2 * i);
                dip = e[i];
            }
        }
        assert_eq!(peaks, [0, 10, 20], "clap {k}: peaks at {peaks:?} ms ({e:?})");
    }
}

#[test]
fn a_harder_snare_is_brighter() {
    let mut s = kit();
    set(&mut s, "velamt", 1.0);
    let c = |v: f32| centroid(&hit(&s, SNARE, v, 0.3)[..secs(0.2)]);
    let (soft, hard) = (c(0.3), c(1.0));
    assert!(hard > 1.2 * soft, "the snare's centroid is {hard:.0} Hz at velocity 1, {soft:.0} Hz at 0.3");
}

#[test]
fn bend_moves_the_kick_but_not_the_drum() {
    let mut s = kit();
    set(&mut s, "kickdecay", 3.0);
    let settled = |bend: f32| {
        let mut synth = Synth::new(SR, BLOCK);
        let events = [Event::new(0, Msg::PitchBend { channel: 0, value: bend }), on(0, KICK, 0.8)];
        let out = render(&mut synth, &s, &events, 1.0);
        (peak_in(&out[secs(0.1)..secs(0.1) + 32_768], 30.0, 90.0), centroid(&out[..secs(0.2)]))
    };
    let ((plain, _), (bent, centre)) = (settled(0.0), settled(1.0));
    let moved = cents(bent, plain);
    assert!((moved - 200.0).abs() < 5.0, "+2 semitones of bend moves the kick {moved:.1} cents");
    assert!(centre < 150.0, "bent, the kick's centroid is {centre:.0} Hz: still a kick");
}

#[test]
fn letting_go_of_the_key_does_not_shorten_a_hit() {
    let s = kit();
    let mut a = Synth::new(SR, BLOCK);
    let short = render(&mut a, &s, &[on(0, KICK, 0.8), off(at(0.01), KICK)], 0.5);
    let held = hit(&s, KICK, 0.8, 0.5);
    let (x, y) = (db(rms(&short[secs(0.3)..secs(0.4)])), db(rms(&held[secs(0.3)..secs(0.4)])));
    assert!((x - y).abs() < 1.0, "at 300 ms: {x:.1} dB released, {y:.1} dB held");
}

#[test]
fn a_finished_hit_frees_its_voice_even_with_the_key_held() {
    let mut s = kit();
    set(&mut s, "kickdecay", 0.1);
    let mut synth = Synth::new(SR, BLOCK);
    render(&mut synth, &s, &[on(0, KICK, 0.8)], 0.05);
    assert_eq!(synth.active_voices(0), 1);
    render(&mut synth, &s, &[], 0.5);
    assert_eq!(synth.active_voices(0), 0, "the kick ended but holds its voice");
    // the late note-off finds nothing; the next hit plays normally
    let out = render(&mut synth, &s, &[off(0, KICK), on(at(0.01), KICK, 0.8)], 0.1);
    assert_eq!(synth.active_voices(0), 1);
    assert!(db(peak(&out)) > -12.0);
}

#[test]
fn a_fast_roll_never_runs_out_of_voices() {
    // 64 hats 30 ms apart, each key held 10 ms: every voice frees itself as its hat ends
    let mut s = kit();
    s.parts[0].voices = 8;
    let mut events = Vec::new();
    for k in 0..64 {
        events.push(on(at(0.03 * k as f32), CLOSED, 0.8));
    }
    let mut synth = Synth::new(SR, BLOCK);
    let out = render(&mut synth, &s, &events, 2.4);
    // every hit sounds: the last one as loud as the first
    let (first, last) = (db(peak(&out[..secs(0.02)])), db(peak(&out[secs(1.89)..secs(1.91)])));
    assert!((first - last).abs() < 1.0, "first hit {first:.1} dB, last {last:.1} dB");
    render(&mut synth, &s, &[], 0.5);
    assert_eq!(synth.active_voices(0), 0);
}

#[test]
fn every_macro_at_either_end_stays_finite_and_in_range() {
    for (i, spec) in INFO.macros.iter().enumerate() {
        for norm in [0.0, 1.0] {
            let mut s = kit();
            s.parts[0].macros[i] = norm;
            for key in ALL_DRUMS {
                let out = hit(&s, key, 1.0, 0.3);
                assert!(out.iter().all(|x| x.is_finite()), "{} at {norm}, key {key}", spec.id);
                assert!(peak(&out) < 1.0, "{} at {norm}, key {key}: peak {}", spec.id, peak(&out));
            }
        }
    }
}

#[test]
fn every_drum_peaks_between_minus_18_and_0_dbfs() {
    for key in ALL_DRUMS {
        let p = db(peak(&hit(&kit(), key, 1.0, 0.3)));
        assert!((-18.0..=0.0).contains(&p), "key {key}: {p:.1} dBFS");
    }
    // the kick and snare, the backbone, are louder
    for key in [KICK, SNARE] {
        let p = db(peak(&hit(&kit(), key, 1.0, 0.3)));
        assert!(p >= -9.0, "key {key}: {p:.1} dBFS");
    }
}

#[test]
fn a_silent_tail_costs_nothing_extra() {
    let mut synth = Synth::new(SR, BLOCK);
    let t = std::time::Instant::now();
    let events: Vec<Event> = ALL_DRUMS.iter().map(|&k| on(0, k, 1.0)).collect();
    let out = render(&mut synth, &kit(), &events, 6.0);
    assert!(out[secs(5.0)..].iter().all(|x| x.abs() < 1e-6));
    assert_eq!(synth.active_voices(0), 0);
    assert!(t.elapsed().as_secs_f32() < 3.0, "6 s took {:?}", t.elapsed());
}
