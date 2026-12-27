// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{pack, unpack};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Name(String);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pair(Name, Name);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Around(Pair);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Within(Name);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Shape {
    Bare,
    One(Around),
    Two(u32, Option<i32>),
    Named { at: BTreeMap<String, Vec<f64>>, letter: char, small: f32 },
}

fn all() -> Vec<Shape> {
    let around = Around(Pair(Name("hat".into()), Name("coat".into())));
    let at = BTreeMap::from([("hat".into(), vec![0.0, -0.5, f64::MAX]), (String::new(), Vec::new())]);
    vec![Shape::Bare, Shape::One(around.clone()), Shape::One(around), Shape::Two(u32::MAX, Some(i32::MIN)), Shape::Two(0, None), Shape::Named { at, letter: 'é', small: 0.1 }]
}

#[test]
fn what_is_packed_is_unpacked_the_same() {
    let bytes = pack(&all()).unwrap();
    assert_eq!(unpack::<Vec<Shape>>(&bytes).unwrap(), all());
    let same = (Around(Pair(Name("0".into()), Name("0".into()))), Within(Name("0".into())), Within(Name("hat".into())));
    assert_eq!(unpack::<(Around, Within, Within)>(&pack(&same).unwrap()).unwrap(), same, "parts of two types may be the same bytes");
    let wide = (true, u64::MAX, i64::MIN, (), [7u8; 3]);
    assert_eq!(unpack::<(bool, u64, i64, (), [u8; 3])>(&pack(&wide).unwrap()).unwrap(), wide);
}

#[test]
fn a_text_and_a_newtype_held_in_many_places_are_written_once() {
    let long = Name("a name of some length".into());
    let [one, many] = [1, 100].map(|count| pack(&vec![long.clone(); count]).unwrap().len());
    assert_eq!(many - one, 99);
}

#[test]
fn bytes_cut_short_changed_or_followed_by_more_never_panic_and_are_refused_where_they_are_no_data() {
    let bytes = pack(&all()).unwrap();
    for end in 0..bytes.len() {
        assert!(unpack::<Vec<Shape>>(&bytes[..end]).is_err(), "cut at {end}");
    }
    for at in 0..bytes.len() {
        for bit in 0..8 {
            let mut changed = bytes.clone();
            changed[at] ^= 1 << bit;
            let _ = unpack::<Vec<Shape>>(&changed);
        }
    }
    assert!(unpack::<Vec<Shape>>(&[&bytes[..], &[0]].concat()).is_err());
}

#[test]
fn a_part_that_holds_itself_is_refused() {
    #[derive(Debug, Deserialize)]
    struct Endless(#[allow(dead_code)] Option<Box<Endless>>);
    assert!(unpack::<Endless>(&[0, 1, 2, 1, 0, 0]).is_err());
}

#[test]
fn few_bytes_that_say_one_thing_over_and_over_or_more_than_a_part_holds_are_refused() {
    let endless = [&[0u8, 0][..], &[0xff, 0xff, 0xff, 0xff, 0x7f]].concat();
    assert!(unpack::<Vec<()>>(&endless).is_err());
    let name = pack(&Name("hat".into())).unwrap();
    assert_eq!(name, [1, 3, b'h', b'a', b't', 1, 1, 0, 0]);
    assert!(unpack::<Name>(&[1, 3, b'h', b'a', b't', 1, 2, 0, 0, 0]).is_err());
}
