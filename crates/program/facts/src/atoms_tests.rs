// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_look_test_names_its_register_what_it_reads_and_its_part() {
    assert_eq!(look_test("ps-t3->hammingdistance(filterhair)"), Some((3, LookTest::Distance("filterhair"), None)));
    assert_eq!(look_test("ps-t7->format@0,100"), Some((7, LookTest::Measure(Measured::Format), Some((Some(0), Some(100))))));
    assert_eq!(look_test("ps-t7->height@*,100"), Some((7, LookTest::Measure(Measured::Height), Some((None, Some(100))))));
}

#[test]
fn no_look_test_is_read_off_another_stage_or_measure() {
    assert_eq!([look_test("vs-t3->hammingdistance(filterhair)"), look_test("o0->width"), look_test("ps-t7->depth")], [None, None, None]);
}

#[test]
fn a_format_test_is_a_register_atom_and_a_size_test_is_not() {
    assert_eq!(register_of("ps-t7->format"), Some((Held::Texture, 7, true)));
    assert_eq!(register_of("ps-t7->width"), None);
    assert_eq!(register_of("ps-cb2->format"), None);
}
