// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_distance_counts_the_bits_two_differ_in_and_a_clear_one_differs_in_all() {
    assert_eq!(distance(0x8cb4_7963_69a4_2c84, 0x8cb4_7963_69a4_2cbb), 6);
    assert_eq!((distance(0, 1), distance(1, 0), distance(0, 0)), (64, 64, 0));
}

#[test]
fn the_nearest_picture_gives_the_distance_and_none_gives_none() {
    assert_eq!((nearest(0b11, [0b1000, 0b1]), nearest(0b11, [])), (Some(1), None));
}

#[test]
fn a_confidence_allows_the_bits_the_loader_rounds_it_down_to() {
    assert_eq!((limit(0.90), limit(0.75), limit(1.5), limit(-1.0)), (6, 16, 0, 64));
}
