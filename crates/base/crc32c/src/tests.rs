// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn bytes(n: usize, seed: u32) -> Vec<u8> {
    (0..n).map(|i| (i as u32).wrapping_mul(2_654_435_761).wrapping_add(seed).rotate_left(7) as u8).collect()
}

#[test]
fn it_is_castagnolis_continues_from_a_seed_and_runs_back_to_it() {
    assert_eq!(crc32c(0, b"123456789"), 0xe306_9283);
    assert_eq!(crc32c(crc32c(0, b"1234"), b"56789"), 0xe306_9283);
    let long = bytes(1037, 3);
    assert_eq!(crc32c(0, &long), software(0, &long));
    assert_eq!(crc32c_before(crc32c(0xdead_beef, &long), &long), 0xdead_beef);
}

#[test]
fn rows_checked_in_pieces_join_to_the_checksum_of_the_rows() {
    let level = bytes(2000 * 3, 5);
    let crcs: Vec<u32> = level.chunks(2000).flat_map(|row| row.chunks(512).map(|piece| crc32c(0, piece))).collect();
    assert_eq!(crc32c_of_pieces(&crcs, 2000, 512), Some(crc32c(0, &level)));
    let whole: Vec<u32> = level.chunks(500).map(|piece| crc32c(0, piece)).collect();
    assert_eq!(crc32c_of_pieces(&whole, 2000, 500), Some(crc32c(0, &level)));
    assert_eq!(crc32c_of_pieces(&crcs[..11], 2000, 512), None);
}
