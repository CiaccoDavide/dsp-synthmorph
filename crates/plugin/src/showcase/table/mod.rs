//! Every factory preset's showcase, in seven groups of engines (one file each, so the
//! groups can be written apart). A test checks every factory preset is here once.

use super::{Role, Row, W};

mod g1;
mod g2;
mod g3;
mod g4;
mod g5;
mod g6;
mod g7;

/// Each group's rows, in the engine list's order.
pub static GROUPS: [&[Row]; 7] = [g1::ENTRIES, g2::ENTRIES, g3::ENTRIES, g4::ENTRIES, g5::ENTRIES, g6::ENTRIES, g7::ENTRIES];

/// Every row, with its group.
pub fn rows() -> impl Iterator<Item = (usize, &'static Row)> {
    GROUPS.iter().enumerate().flat_map(|(g, rows)| rows.iter().map(move |r| (g, r)))
}

/// Group `group`'s own piece, if it has one for this role and variant.
pub fn extra(group: usize, w: &mut W, role: Role, variant: u8) -> Option<(f32, String)> {
    match group {
        0 => g1::extra(w, role, variant),
        1 => g2::extra(w, role, variant),
        2 => g3::extra(w, role, variant),
        3 => g4::extra(w, role, variant),
        4 => g5::extra(w, role, variant),
        5 => g6::extra(w, role, variant),
        6 => g7::extra(w, role, variant),
        _ => None,
    }
}
