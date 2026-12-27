// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a section's name says about a texture: the part and role a resource swapped by hash alone paints where its
//! name is a part's override section and a role word the framework spells.

use std::collections::BTreeMap;

use super::{Statement, TextureBinding};
use xxmi_syntax::SectionKind;

/// Each texture swapped by hash alone given the part and role its resource's name says, where a part's override
/// section and a role word the framework spells name it, and a statement of it where it had no role.
pub fn by_name(textures: &mut [TextureBinding], statements: &mut Vec<Statement>, parts: &BTreeMap<String, u32>, host: &dyn xxmi_host::Host) {
    for bound in textures.iter_mut().filter(|b| b.components.is_empty()) {
        let (SectionKind::Resource, named) = SectionKind::split(&bound.resource) else { continue };
        let part = parts.iter().filter_map(|(section, &id)| {
            let (SectionKind::TextureOverride, part) = SectionKind::split(section) else { return None };
            Some((part.len(), id, host.framework().role_of("", named.strip_prefix(part)?)?))
        });
        let Some((_, id, role)) = part.max_by_key(|(len, _, _)| *len) else { continue };
        bound.components = vec![id];
        if bound.role.is_none() {
            bound.role = Some(role);
            let condition = bound.condition.clone();
            statements.push(Statement { resource: bound.resource.clone(), role: Some(role), register: None, components: vec![id], condition, binds: false });
        }
    }
}
