// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A resource a way to a draw binds at a role or a register that no line of the draw's own section states: a library's
//! list run before it, or a picture filter's bind resolved to a role.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::{Role, Statement, TextureBinding};
use crate::draw::walked::{self, Walked};
use xxmi_answer::binding::{At, state};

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
