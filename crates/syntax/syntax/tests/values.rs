// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::value::{copied, copy_source, dispatch, draw_match, hash, texture_hash, Copied, Hands};

#[test]
fn a_hash_is_read_only_where_its_whole_value_is_one() {
    assert_eq!(hash("1a2B3c4d"), Some(0x1a2b_3c4d));
    assert_eq!(hash("0x0c62d648"), Some(0x0c62_d648));
    assert_eq!(hash("ffffffffffffffff"), Some(u64::MAX));
    assert_eq!(hash("1a2b3c4d ; the body"), None);
    assert_eq!(hash("-1"), Some(u64::MAX));
    assert_eq!(hash("10000000000000000"), None);
    assert_eq!(hash("0x1000000000000000"), None);
    assert_eq!(texture_hash("c62d648"), Some(0x0c62_d648));
    assert_eq!(texture_hash("123456789abcdef0"), Some(0x9abc_def0));
    assert_eq!(hash("g"), None);
}

#[test]
fn a_copy_names_its_source_past_option_words_in_any_case_and_a_trailing_word() {
    assert_eq!(copy_source("ResourceA"), Some("ResourceA"));
    assert_eq!(copy_source("REF ResourceA"), Some("ResourceA"));
    assert_eq!(copy_source("ResourceA reference"), Some("ResourceA"));
    assert_eq!(copy_source("ref ResourceTexture6 ;17d03603"), Some("ResourceTexture6"));
    let hands = |value| copied(value).map(|copied| copied.hands);
    assert_eq!(copied("ResourceA copy ; the hair"), Some(Copied { source: "ResourceA", hands: Hands::Copy }));
    assert_eq!(hands("ref copy ResourceA"), Some(Hands::Copy));
    assert_eq!(hands("ref ResourceA"), Some(Hands::Reference));
    assert_eq!(hands("copy_desc ref ResourceA"), Some(Hands::Reference));
    assert_eq!(hands("ResourceA"), Some(Hands::Unstated));
    assert_eq!(hands("copy_desc ResourceA"), Some(Hands::Description));
    assert_eq!(copy_source("null"), Some("null"));
    assert_eq!(copy_source("ref"), None);
    assert_eq!(copy_source("junk, ResourceA"), None);
}

#[test]
fn a_dispatch_is_three_whole_counts_and_nothing_else() {
    assert_eq!(dispatch("16, 1,1"), Some([16, 1, 1]));
    assert_eq!(dispatch("16, 1"), None);
    assert_eq!(dispatch("16, 1, 1, 1"), None);
    assert_eq!(dispatch("$groups, 1, 1"), None);
}

#[test]
fn a_priority_past_32_bits_is_the_furthest_they_hold() {
    assert_eq!(["3000000000", "-3000000000", " 7", "x"].map(xxmi_syntax::value::priority), [i32::MAX, i32::MIN, 7, 0]);
}

#[test]
fn a_draw_match_is_the_number_it_opens_with_whatever_follows_and_none_where_it_compares_or_names_a_field() {
    assert_eq!(["7", "= 7", "7 ; the body", "+7", "body", ""].map(draw_match), [Some(7), Some(7), Some(7), Some(7), Some(0), Some(0)]);
    assert_eq!(["99999999999", "-1"].map(draw_match), [Some(1_215_752_191), Some(u32::MAX)]);
    assert_eq!(["> 7", "!7", "width", "width * 2"].map(draw_match), [None; 4]);
}
