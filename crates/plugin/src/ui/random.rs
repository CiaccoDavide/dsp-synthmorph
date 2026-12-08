//! The dice buttons: random settings for the selected part's engine, its voice, or the
//! whole rack.
//!
//! Each control is drawn from a range that still plays: envelopes stay under a few
//! seconds, glide is usually off and the matrix routes only to the engine's own macros.
//! What a dice never touches: a part's channel, level, key and velocity ranges, its
//! on, mute and solo switches, polyphony, transpose, and the Master card. Those set
//! up the rack and how it is played, not its sound.

use super::layout::ParamAccess;
use crate::specs::{self, Gp, Pp, P};
use synth_core::{EngineKind, GLIDE_OFF, PARTS};

/// A small random generator (SplitMix64): no dependency, and a fixed seed in tests.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Seeded from the clock, for the buttons.
    pub fn from_clock() -> Self {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
        Self(t)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in 0..1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Uniform in lo..hi.
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Geometric between lo and hi (both > 0): as many short times as long ones.
    fn log(&mut self, lo: f32, hi: f32) -> f32 {
        lo * (hi / lo).powf(self.unit())
    }

    /// True with probability `p`.
    fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    /// An index below `n`.
    fn pick(&mut self, n: usize) -> usize {
        ((self.unit() * n as f32) as usize).min(n.saturating_sub(1))
    }
}

fn set(acc: &impl ParamAccess, p: P, v: f32) {
    acc.set_plain(specs::index(p), v);
}

/// New values for every macro of `part`'s engine.
pub fn engine(acc: &impl ParamAccess, part: usize, dice: &mut Dice) {
    let kind = specs::engine_of(&|i| acc.plain(i), part);
    for m in 0..kind.info().macros.len() {
        acc.set_norm_gesture(specs::index(P::Macro(part, m)), dice.unit());
    }
}

/// New amp envelope, play mode, glide and velocity curve for `part`.
pub fn voice(acc: &impl ParamAccess, part: usize, dice: &mut Dice) {
    let pp = |pp| P::Part(part, pp);
    // a pad's slow attack now and then; mostly a quick one
    let attack = if dice.chance(0.25) { dice.log(0.2, 2.5) } else { dice.log(0.001, 0.2) };
    set(acc, pp(Pp::Attack), attack);
    set(acc, pp(Pp::Decay), dice.log(0.05, 4.0));
    set(acc, pp(Pp::Sustain), dice.range(0.0, 1.0));
    set(acc, pp(Pp::Release), dice.log(0.02, 3.0));
    let mode = [0.0, 0.0, 0.0, 1.0, 2.0][dice.pick(5)];
    set(acc, pp(Pp::Mode), mode);
    let glide = if mode > 0.0 && dice.chance(0.6) || dice.chance(0.15) { dice.log(0.02, 0.4) } else { GLIDE_OFF };
    set(acc, pp(Pp::Glide), glide);
    set(acc, pp(Pp::GlideMode), dice.pick(2) as f32);
    set(acc, pp(Pp::VelCurve), dice.pick(4) as f32);
}

/// New modulation for `part`: its two envelopes and LFOs, and a few matrix routes to
/// the engine's macros (the other slots off).
pub fn modulation(acc: &impl ParamAccess, part: usize, dice: &mut Dice) {
    let pp = |pp| P::Part(part, pp);
    for k in 0..synth_core::modulation::ENVS {
        set(acc, pp(Pp::env(k, 0)), dice.log(0.001, 1.5));
        set(acc, pp(Pp::env(k, 1)), dice.log(0.05, 4.0));
        set(acc, pp(Pp::env(k, 2)), dice.range(0.0, 1.0));
        set(acc, pp(Pp::env(k, 3)), dice.log(0.02, 3.0));
    }
    for k in 0..synth_core::modulation::LFOS {
        set(acc, pp(Pp::lfo(k, 0)), dice.pick(5) as f32);
        set(acc, pp(Pp::lfo(k, 1)), dice.log(0.05, 8.0));
        // synced half the time, to a value from 1 bar to 1/16 (indices 3..=7)
        set(acc, pp(Pp::lfo(k, 2)), if dice.chance(0.5) { 3.0 + dice.pick(5) as f32 } else { 0.0 });
        set(acc, pp(Pp::lfo(k, 3)), dice.pick(2) as f32);
    }
    let macros = specs::engine_of(&|i| acc.plain(i), part).info().macros.len();
    // velocity, key, the LFOs, the envelopes, random
    const SOURCES: [f32; 8] = [1.0, 2.0, 6.0, 7.0, 8.0, 9.0, 10.0, 6.0];
    for k in 0..synth_core::modulation::ROUTES {
        let on = macros > 0 && k < 4 && dice.chance(0.6);
        let (src, dest, amt) = if on { (SOURCES[dice.pick(SOURCES.len())], 1.0 + dice.pick(macros) as f32, dice.range(-0.5, 0.5)) } else { (0.0, 0.0, 0.0) };
        set(acc, pp(Pp::route(k, 0)), src);
        set(acc, pp(Pp::route(k, 1)), dest);
        set(acc, pp(Pp::route(k, 2)), amt);
    }
}

/// Everything that makes the sound: every playing part gets a random engine, macros,
/// voice, modulation and effect sends, and the master effects get new settings.
pub fn everything(acc: &impl ParamAccess, dice: &mut Dice) {
    let engines: Vec<EngineKind> = EngineKind::ALL.into_iter().filter(|k| !k.hidden()).collect();
    for part in 0..PARTS {
        if acc.plain(specs::index(P::Part(part, Pp::On))) < 0.5 {
            continue;
        }
        super::layout::set_engine(acc, part, engines[dice.pick(engines.len())]);
        engine(acc, part, dice);
        voice(acc, part, dice);
        modulation(acc, part, dice);
        for u in 0..3 {
            let send = if dice.chance(0.5) { dice.range(0.0, 0.5) } else { 0.0 };
            set(acc, P::Part(part, Pp::send(u)), send);
        }
    }
    let g = P::Global;
    for on in [Gp::ChorusOn, Gp::DelayOn, Gp::ReverbOn] {
        set(acc, g(on), if dice.chance(0.6) { 1.0 } else { 0.0 });
    }
    for (p, lo, hi) in [(Gp::ChorusRate, 0.1, 0.9), (Gp::ChorusDepth, 0.1, 0.9), (Gp::ChorusLevel, 0.2, 0.8)] {
        acc.set_norm_gesture(specs::index(g(p)), dice.range(lo, hi));
    }
    for (p, lo, hi) in [(Gp::DelayTime, 0.2, 0.8), (Gp::DelayFeedback, 0.1, 0.7), (Gp::DelayDamp, 0.0, 0.8), (Gp::DelayLevel, 0.2, 0.7)] {
        acc.set_norm_gesture(specs::index(g(p)), dice.range(lo, hi));
    }
    set(acc, g(Gp::DelaySync), if dice.chance(0.6) { 3.0 + dice.pick(5) as f32 } else { 0.0 });
    set(acc, g(Gp::DelayPingpong), dice.pick(2) as f32);
    for (p, lo, hi) in [(Gp::ReverbSize, 0.2, 0.9), (Gp::ReverbDecay, 0.1, 0.7), (Gp::ReverbDamp, 0.1, 0.8), (Gp::ReverbPredelay, 0.0, 0.4), (Gp::ReverbLevel, 0.2, 0.7)] {
        acc.set_norm_gesture(specs::index(g(p)), dice.range(lo, hi));
    }
    set(acc, g(Gp::FxOrder), dice.pick(specs::spec(g(Gp::FxOrder)).max as usize + 1) as f32);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::specs::specs;
    use crate::ui::layout::tests::Fake;

    fn snapshot(acc: &Fake) -> Vec<f32> {
        (0..specs().len()).map(|i| acc.norm(i)).collect()
    }

    fn changed(before: &[f32], after: &[f32]) -> Vec<P> {
        (0..before.len()).filter(|&i| before[i] != after[i]).map(|i| specs()[i].p).collect()
    }

    #[test]
    fn the_engine_dice_changes_only_the_parts_macros() {
        let acc = Fake::default();
        let before = snapshot(&acc);
        engine(&acc, 0, &mut Dice::new(1));
        let moved = changed(&before, &snapshot(&acc));
        assert!(!moved.is_empty());
        assert!(moved.iter().all(|p| matches!(p, P::Macro(0, _))), "{moved:?}");
    }

    #[test]
    fn the_voice_dice_stays_on_the_voice_card_and_leaves_polyphony_and_transpose() {
        let acc = Fake::default();
        let before = snapshot(&acc);
        voice(&acc, 2, &mut Dice::new(7));
        let moved = changed(&before, &snapshot(&acc));
        assert!(moved.len() >= 3, "{moved:?}");
        for p in moved {
            let P::Part(2, pp) = p else { panic!("{p:?} is not part 3") };
            assert!(super::super::layout::VOICE.contains(pp), "{pp:?} is not on the Voice card");
            assert!(pp != Pp::Voices && pp != Pp::Transpose);
        }
    }

    #[test]
    fn the_global_dice_changes_playing_parts_and_effects_but_never_the_setup() {
        let acc = Fake::default();
        let on = specs::index(P::Part(3, Pp::On));
        acc.set_norm(on, 1.0);
        let before = snapshot(&acc);
        everything(&acc, &mut Dice::new(42));
        let moved = changed(&before, &snapshot(&acc));
        let setup = [Pp::On, Pp::Channel, Pp::Level, Pp::Pan, Pp::Voices, Pp::Transpose, Pp::KeyLo, Pp::KeyHi, Pp::VelLo, Pp::VelHi, Pp::Mute, Pp::Solo, Pp::BendRange, Pp::Mpe, Pp::MpeBend];
        for p in &moved {
            match *p {
                P::Part(part, pp) => {
                    assert!(part == 0 || part == 3, "part {} is off but changed", part + 1);
                    assert!(!setup.contains(&pp), "{pp:?} changed");
                }
                P::Macro(part, _) => assert!(part == 0 || part == 3),
                P::Global(g) => assert!(!matches!(g, Gp::Master | Gp::Tune | Gp::Tempo), "{g:?} changed"),
            }
        }
        assert!(moved.iter().any(|p| matches!(p, P::Part(3, Pp::Attack))));
        assert!(moved.iter().any(|p| matches!(p, P::Global(_))));
    }

    #[test]
    fn every_dice_leaves_values_inside_their_ranges_and_routes_only_to_used_macros() {
        for seed in 0..200 {
            let acc = Fake::default();
            everything(&acc, &mut Dice::new(seed));
            assert!(snapshot(&acc).iter().all(|v| (0.0..=1.0).contains(v)));
            let used = specs::engine_of(&|i| acc.plain(i), 0).info().macros.len();
            for k in 0..synth_core::modulation::ROUTES {
                let dest = acc.plain(specs::index(P::Part(0, Pp::route(k, 1)))) as usize;
                assert!(dest <= used, "seed {seed}: route {k} goes to macro {dest} of {used}");
            }
        }
    }
}
