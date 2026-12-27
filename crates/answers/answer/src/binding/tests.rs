// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use super::{bind, At, Role, Statement};
use crate::call::Bound;
use xxmi_logic::{Compare, Condition};

#[test]
fn a_resource_is_stated_and_filed_once_for_each_place_and_part_it_is_bound_at_under_every_way_binding_it() {
    let light = Role::new("lightmap");
    let way = |skin: i32| Bound { condition: Condition::term("skin", Compare::Eq, skin), registers: Vec::new(), roles: Vec::new(), pictures: Vec::new(), swaps: Vec::new(), stood: Vec::new() };
    let (mut one, mut none) = (way(1), way(0));
    let named = Statement { resource: String::from("r"), role: Some(light), register: None, components: vec![2], condition: Condition::never(), binds: false };
    let (mut stated, mut bound) = (vec![named], Vec::new());
    bind(&mut one, At::Role(light), ("r", "r.dds", 3), 2, (&mut stated, &mut bound));
    bind(&mut none, At::Role(light), ("r", "r.dds", 3), 2, (&mut stated, &mut bound));
    bind(&mut none, At::Register(5), ("r", "r.dds", 3), 2, (&mut stated, &mut bound));
    bind(&mut one, At::Role(light), ("r", "r.dds", 3), 7, (&mut stated, &mut bound));
    assert_eq!((none.roles, none.registers), (vec![(light, Some(String::from("r")))], vec![(5, Some(String::from("r")))]));
    let at = |skin: i32| BTreeMap::from([(String::from("skin"), skin)]);
    let said: Vec<_> = stated.iter().map(|s| (s.role.map(Role::word), s.register, &s.components[..], s.condition.holds(&at(0)), s.condition.holds(&at(1)), s.binds)).collect();
    assert_eq!(said, [(Some("lightmap"), None, &[2][..], false, false, false), (Some("lightmap"), None, &[2], true, true, true), (None, Some(5), &[2], true, false, true), (Some("lightmap"), None, &[7], false, true, true)]);
    let filed: Vec<_> = bound.iter().map(|b| (b.role.map(Role::word), b.slot, &b.components[..], b.file.as_str(), b.priority)).collect();
    assert_eq!(filed, [(Some("lightmap"), None, &[2][..], "r.dds", 3), (None, Some(5), &[2], "r.dds", 3), (Some("lightmap"), None, &[7], "r.dds", 3)]);
}
