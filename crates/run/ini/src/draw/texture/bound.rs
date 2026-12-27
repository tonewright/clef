// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A resource a way to a draw binds at a role or a register that no line of the draw's own section states: a library's
//! list run before it, or a picture filter's bind resolved to a role.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Role, Statement, TextureBinding};
use crate::draw::{Bound, Condition, DrawCall};

/// Where a way binds a resource: a role, or a pixel register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum At {
    Role(Role),
    Register(u32),
}

impl At {
    fn role(self) -> Option<Role> {
        match self {
            At::Role(role) => Some(role),
            At::Register(_) => None,
        }
    }

    fn register(self) -> Option<u32> {
        match self {
            At::Register(register) => Some(register),
            At::Role(_) => None,
        }
    }
}

/// `way` to the draw of `component` binding `resource`, whose file is `file`, at `at`: the way's bind, the statement
/// binding it under the way's condition, and the file's binding at `priority` where none binds it there yet.
pub fn bind(way: &mut Bound, at: At, (resource, file, priority): (&str, &str, i32), component: u32, (stated, bound): (&mut Vec<Statement>, &mut Vec<TextureBinding>)) {
    match at {
        At::Role(role) => way.roles.push((role, Some(resource.to_string()))),
        At::Register(register) => way.registers.push((register, Some(resource.to_string()))),
    }
    way.roles.sort();
    way.registers.sort();
    state(&way.condition, at, (resource, file, priority), component, (stated, bound));
}

/// Each sheet a way to a draw holds at a role that no statement gives the draw's part, stated there: a library's list
/// set it through a resource that only points at it. A `swapped` resource is its hash's to place.
pub(in crate::draw) fn held(calls: &[DrawCall], files: &BTreeMap<Arc<str>, String>, swapped: &BTreeSet<String>, namespace: Option<&str>, (stated, bound): (&mut Vec<Statement>, &mut Vec<TextureBinding>)) {
    let across = |resource: &str| xxmi_program::across(namespace, resource);
    let written: BTreeSet<(String, Role, u32)> = stated.iter().filter_map(|s| Some((across(&s.resource), s.role?, s))).flat_map(|(resource, role, s)| s.components.iter().map(move |c| (resource.clone(), role, *c))).collect();
    for call in calls {
        for way in call.bound.iter().flatten() {
            for (role, resource) in &way.roles {
                let Some(resource) = resource.as_deref().filter(|r| !swapped.contains(*r)) else { continue };
                let Some(file) = files.get(resource).filter(|_| !written.contains(&(across(resource), *role, call.component))) else { continue };
                state(&way.condition, At::Role(*role), (resource, file, 0), call.component, (stated, bound));
            }
        }
    }
}

fn state(when: &Condition, at: At, (resource, file, priority): (&str, &str, i32), component: u32, (stated, bound): (&mut Vec<Statement>, &mut Vec<TextureBinding>)) {
    let same = |s: &&mut Statement| s.binds && s.resource == resource && (s.role, s.register) == (at.role(), at.register()) && s.components == [component];
    match stated.iter_mut().find(same) {
        Some(had) => had.condition = had.condition.or(when),
        None => stated.push(Statement { resource: resource.to_string(), role: at.role(), register: at.register(), components: vec![component], condition: when.clone(), binds: true }),
    }
    if !bound.iter().any(|b| b.resource == resource && (b.role, b.slot) == (at.role(), at.register()) && b.components == [component]) {
        let (role, slot) = (at.role(), at.register());
        bound.push(TextureBinding { file: file.to_string(), resource: resource.to_string(), hash: None, priority, section: String::new(), role, components: vec![component], condition: Condition::always(), slot });
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{bind, At, Role, Statement};
    use crate::draw::{Bound, Compare, Condition};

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
}
