// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn bytes_digest_as_fnv_1a_and_as_cpp_pins_them() {
    assert_eq!(bytes(b""), 0xcbf2_9ce4_8422_2325);
    assert_eq!(bytes(b"a"), 0xaf63_dc4c_8601_ec8c);
    assert_eq!(bytes(b"foobar"), 0x8594_4171_f739_67e8);
}

#[test]
fn words_are_taken_whole_and_as_cpp_pins_them() {
    assert_eq!(words([1, 2, 3]), 15_035_938_162_879_559_083);
}

#[test]
fn a_digest_goes_on_from_where_another_stopped() {
    let half = Fnv::new().bytes(b"foo").finish();
    assert_eq!(Fnv::at(half).bytes(b"bar").finish(), bytes(b"foobar"));
}
