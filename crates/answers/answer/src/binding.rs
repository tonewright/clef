// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Recording a texture binding and the conditions under which it is reached.

use xxmi_logic::Condition;
use crate::{call::Bound, role::Role, texture::{Statement, TextureBinding}};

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

/// Record a binding already present on a draw, joining its condition to earlier ways.
pub fn state(when: &Condition, at: At, (resource, file, priority): (&str, &str, i32), component: u32, (stated, bound): (&mut Vec<Statement>, &mut Vec<TextureBinding>)) {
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
