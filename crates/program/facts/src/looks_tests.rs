// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::atoms::Measured;
use super::*;

fn looks() -> Looks {
    let mut looks = Looks::of("@look", [0.0, 1.0]);
    looks.picture((0, 100), 1, vec![vec![0b1000, 0b1], vec![]]);
    looks.picture((100, 50), 2, vec![vec![0b1], vec![0b1]]);
    looks
}

#[test]
fn each_look_reads_its_nearest_tier_and_a_look_with_none_reads_nothing() {
    assert_eq!(looks().distances((Some(0), Some(100)), 1, 0b11), Some(vec![Some(1), None]));
}

#[test]
fn a_range_reaching_a_part_with_no_picture_at_the_register_reads_none() {
    assert_eq!(looks().distances((None, None), 1, 0b11), None);
    assert_eq!(looks().distances((Some(0), Some(100)), 2, 0b11), None);
}

#[test]
fn a_bound_texture_has_no_format_its_files_do_not_name() {
    let bound = Bound::Is { format: None, width: 512, height: 32 };
    assert_eq!([Measured::Format, Measured::Width, Measured::Height].map(|measured| bound.read(measured)), [None, Some(512), Some(32)]);
}
