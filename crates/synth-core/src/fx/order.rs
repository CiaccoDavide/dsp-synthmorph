//! The order of the effects in the cascade, after Spectromorph's `ChainOrder`. With
//! three fixed effects an order is one of six permutations, so it is stored as one
//! index: a host choice parameter, lock-free, saved with the project and in presets
//! (D31). The permutation table is append-only: hosts store the index.

use super::FX;

/// Every order, by index. Unit ids: 0 chorus, 1 delay, 2 reverb.
const ORDERS: [[u8; FX]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct FxOrder(pub u8);

impl FxOrder {
    pub const COUNT: usize = ORDERS.len();
    /// Names for hosts, by index.
    pub const NAMES: [&'static str; 6] =
        ["Chorus > Delay > Reverb", "Chorus > Reverb > Delay", "Delay > Chorus > Reverb", "Delay > Reverb > Chorus", "Reverb > Chorus > Delay", "Reverb > Delay > Chorus"];

    /// The unit ids, first to last.
    pub fn units(self) -> [u8; FX] {
        ORDERS[(self.0 as usize).min(Self::COUNT - 1)]
    }

    /// The order with these units (a permutation of 0, 1, 2; anything else is the default).
    pub fn from_units(units: [u8; FX]) -> Self {
        Self(ORDERS.iter().position(|o| *o == units).unwrap_or(0) as u8)
    }

    /// Where `unit` sits, 0 = first.
    pub fn position(self, unit: u8) -> usize {
        self.units().iter().position(|&u| u == unit).unwrap_or(0)
    }

    /// `unit` moved one place earlier (`step` < 0) or later (> 0), swapping with its
    /// neighbour. At either end it stays.
    pub fn moved(self, unit: u8, step: isize) -> Self {
        let mut u = self.units();
        let at = self.position(unit);
        let to = at as isize + step.signum();
        if !(0..FX as isize).contains(&to) {
            return self;
        }
        u.swap(at, to as usize);
        Self::from_units(u)
    }
}
