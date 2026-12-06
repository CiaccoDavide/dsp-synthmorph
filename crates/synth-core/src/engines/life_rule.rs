//! Life's automaton: a one-dimensional, two-state cellular automaton over up to 32
//! cells packed in a `u32` (cell i is bit i), stepped by a Wolfram rule (0–255) with a
//! few bit operations, plus its seeds and the loop check Revive uses. Pure, no
//! allocation: the engine calls it on the audio thread.
//!
//! Cell i's neighbourhood is (left, self, right) = (bit i + 1, bit i, bit i − 1), the
//! row drawn with bit 0 on the right as Wolfram draws it, and its new state is bit
//! 4·left + 2·self + right of the rule.

/// Beyond the ends: the row wraps around (Ring) or meets dead cells (Walls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edges {
    Ring,
    Walls,
}

/// The bits a row of `cells` (1..=32) uses.
pub fn mask(cells: u32) -> u32 {
    if cells >= 32 { u32::MAX } else { (1u32 << cells.max(1)) - 1 }
}

/// One generation of `row` under `rule`.
pub fn step(row: u32, rule: u8, cells: u32, edges: Edges) -> u32 {
    let cells = cells.clamp(1, 32);
    let m = mask(cells);
    let c = row & m;
    let (mut left, mut right) = (c >> 1, (c << 1) & m);
    if edges == Edges::Ring {
        left |= (c & 1) << (cells - 1);
        right |= (c >> (cells - 1)) & 1;
    }
    let mut out = 0;
    for p in 0..8 {
        if rule >> p & 1 == 1 {
            let l = if p & 4 != 0 { left } else { !left };
            let s = if p & 2 != 0 { c } else { !c };
            let r = if p & 1 != 0 { right } else { !right };
            out |= l & s & r;
        }
    }
    out & m
}

/// A seeded, well-mixed 32-bit value of `x`.
pub fn hash(x: u64) -> u32 {
    let mut z = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) as u32
}

/// The Single seed: one live cell in the middle.
pub fn single(cells: u32) -> u32 {
    1 << (cells.clamp(1, 32) / 2)
}

/// The Key seed: bits from the note and the velocity in 8 steps (never empty).
pub fn keyed(cells: u32, key: u8, velocity: f32) -> u32 {
    let vstep = ((velocity.clamp(0.0, 1.0) * 8.0) as u64).min(7);
    let row = hash(u64::from(key) << 8 | vstep | 0x4C49_4645 << 16) & mask(cells);
    if row == 0 { single(cells) } else { row }
}

/// The Random seed: each cell alive with even odds, drawn by xorshift from the note and
/// the velocity step (never empty).
pub fn scattered(cells: u32, key: u8, velocity: f32) -> u32 {
    let vstep = ((velocity.clamp(0.0, 1.0) * 8.0) as u32).min(7);
    let mut x = (u32::from(key) + 1).wrapping_mul(0x9E37_79B9) ^ (vstep + 1).wrapping_mul(0x85EB_CA6B) | 1;
    let mut row = 0;
    for i in 0..cells.clamp(1, 32) {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        if x >> 16 & 1 == 1 {
            row |= 1 << i;
        }
    }
    if row == 0 { single(cells) } else { row }
}

/// True when `row` is empty or repeats one of the rows in `history`: a still life or a
/// short loop, which Revive reseeds.
pub fn stuck(row: u32, history: &[u32]) -> bool {
    row == 0 || history.contains(&row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_90_from_one_cell_is_pascals_triangle_mod_2() {
        let cells = 32;
        let mut row = single(cells);
        let mid = (cells / 2) as i64;
        for n in 0..15i64 {
            // C(n, k) mod 2 sits at cell mid + n − 2k (Wolfram's triangle)
            let mut want = 0u32;
            for k in 0..=n {
                if (k & !n) == 0 {
                    // Lucas: C(n, k) is odd when k's bits are within n's
                    want |= 1 << (mid + n - 2 * k);
                }
            }
            assert_eq!(row, want, "row {n}: {row:032b} against {want:032b}");
            row = step(row, 90, cells, Edges::Ring);
        }
    }

    #[test]
    fn rule_30s_centre_column_is_a051023() {
        const A051023: [u32; 16] = [1, 1, 0, 1, 1, 1, 0, 0, 1, 1, 0, 0, 0, 1, 0, 1];
        let mut row = single(32);
        for (n, &want) in A051023.iter().enumerate() {
            assert_eq!(row >> 16 & 1, want, "generation {n}");
            row = step(row, 30, 32, Edges::Ring);
        }
    }

    #[test]
    fn rule_184_keeps_its_cars_on_a_ring() {
        let mut row = scattered(24, 60, 0.5);
        let cars = row.count_ones();
        for _ in 0..100 {
            row = step(row, 184, 24, Edges::Ring);
            assert_eq!(row.count_ones(), cars);
        }
    }

    #[test]
    fn rule_204_changes_nothing() {
        for row in [1u32, 0xDEAD_BEEF, 0x8000_0001, u32::MAX] {
            assert_eq!(step(row, 204, 32, Edges::Ring), row);
            assert_eq!(step(row & mask(13), 204, 13, Edges::Walls), row & mask(13));
        }
    }

    #[test]
    fn walls_stop_what_a_ring_wraps() {
        // rule 170: each cell takes its right neighbour, so the row moves up a cell
        assert_eq!(step(1, 170, 8, Edges::Ring), 1 << 1);
        assert_eq!(step(1 << 7, 170, 8, Edges::Ring), 1);
        assert_eq!(step(1 << 7, 170, 8, Edges::Walls), 0);
    }

    #[test]
    fn a_loop_or_an_empty_row_is_stuck() {
        let history = [0b0110, 0b1001, 0, 0, 0, 0, 0, 0];
        assert!(stuck(0, &history));
        assert!(stuck(0b1001, &history));
        assert!(!stuck(0b0111, &history[..2]));
    }

    #[test]
    fn seeds_never_come_out_empty() {
        for key in 0..128 {
            for v in [0.0, 0.5, 1.0] {
                assert_ne!(keyed(8, key, v), 0);
                assert_ne!(scattered(8, key, v), 0);
            }
        }
    }
}
