// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_logic::{Compare, Condition, Diagram, Union};

use super::by_way;

#[test]
fn a_key_reads_by_rows_where_its_ways_give_it_every_state_where_all_do_and_none_where_two_values_would_meet() {
    let duo = |at: i32| Condition::term("duo", Compare::Eq, at).meaning().clone();
    let way = |when: Diagram<bool>, held: &[(&str, u32)]| (when, held.iter().map(|(key, value)| (key.to_string(), *value)).collect::<Vec<_>>());
    let ways = [way(duo(0), &[("ps-t108", 1), ("ps-t109", 3)]), way(duo(1), &[("ps-t108", 2), ("ps-t109", 3)])];
    let any_of = |ways: &[&Diagram<bool>]| Condition::of(&ways.iter().copied().collect::<Union>().whole());
    let rows = by_way(&ways, &any_of);
    let at = |key: &str, duo: i32| rows.iter().find(|(k, _)| k == key).and_then(|(_, rows)| rows.as_ref()?.at(&BTreeMap::from([(String::from("duo"), duo)])).copied());
    assert_eq!([at("ps-t108", 0), at("ps-t108", 1), at("ps-t109", 7)], [Some(1), Some(2), Some(3)]);
    let met = by_way(&[way(Diagram::always(), &[("ps-t108", 1)]), way(duo(1), &[("ps-t108", 2)])], &any_of);
    assert_eq!(met, [(String::from("ps-t108"), None)]);
}
