// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A resource a way to a draw binds at a role or a register that no line of the draw's own section states: a library's
//! list run before it, or a picture filter's bind resolved to a role.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Role, Statement, TextureBinding};
use crate::draw::walked::{self, Walked};
use crate::draw::{Bound, Condition};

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
pub(in crate::draw) fn held(walked: &[Walked], files: &BTreeMap<Arc<str>, String>, swapped: &BTreeSet<String>, namespace: Option<&str>, (stated, bound): (&mut Vec<Statement>, &mut Vec<TextureBinding>)) {
    let across = |resource: &str| xxmi_program::across(namespace, resource);
    let written: BTreeSet<(String, Role, u32)> = stated.iter().filter_map(|s| Some((across(&s.resource), s.role?, s))).flat_map(|(resource, role, s)| s.components.iter().map(move |c| (resource.clone(), role, *c))).collect();
    for call in walked::calls(walked) {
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
mod tests;
