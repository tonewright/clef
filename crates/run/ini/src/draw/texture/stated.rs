// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini says its textures are and where they go: the files its overrides swap in by hash, then each resource it
//! names a role for or binds at a register.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_texture::roles::{components_of, Roles};

use super::{applied, filed, held, Role, Statement, TextureBinding};
use crate::draw::ini::Ini;
use crate::draw::lists::Slotted;
use crate::draw::overrides::Override;
use crate::draw::walked::{self, Walked};
use crate::draw::{Condition, Draws};

pub(in crate::draw) struct Stating<'a> {
    pub(in crate::draw) ini: Ini<'a>,
    pub(in crate::draw) walked: &'a [Walked],
    pub(in crate::draw) files: &'a BTreeMap<Arc<str>, String>,
    pub(in crate::draw) roles: &'a Roles,
    pub(in crate::draw) slots: &'a Slotted,
    pub(in crate::draw) runs: &'a BTreeMap<u32, Vec<String>>,
}

impl Stating<'_> {
    pub(in crate::draw) fn state(&self, out: &mut Draws, overrides: Vec<Override>) {
        let Ini { conditions, namespace, .. } = self.ini;
        let mut claimed: BTreeSet<String> = BTreeSet::new();
        out.textures = overrides.into_iter().flat_map(|one| one.resolve(self.files, self.roles, &mut claimed, (conditions, namespace))).collect();
        let named: BTreeSet<&String> = self.roles.targets().chain(self.slots.keys()).collect();
        for target in named {
            let Some(file) = filed(target, self.files.get(target.as_str()).map(String::as_str)) else { continue };
            // What a line says a slot is holds whether or not an override supplies the file: a mod says it once and
            // switches the file underneath by hash. The file itself is bound always, as when it is live is the
            // statement's to say; one an override claims comes from that override's branches alone, which a binding
            // that is always live would outrank.
            self.state_roles(target, out);
            self.state_registers(target, out);
            if let Some(declared) = self.roles.get(target).filter(|_| !claimed.contains(target)) {
                out.textures.push(TextureBinding { components: components_of(file, Some(declared)), role: Some(declared.role), ..bound(target, file) });
            }
            for &(slot, component, _) in self.slots.get(target).into_iter().flatten() {
                out.textures.push(TextureBinding { components: vec![component], slot: Some(slot), ..bound(target, file) });
            }
        }
        held(self.walked, self.files, &claimed, namespace, (&mut out.statements, &mut out.textures));
    }

    fn state_roles(&self, target: &str, out: &mut Draws) {
        for declared in self.roles.of(target) {
            let components: Vec<u32> = declared.components.iter().copied().collect();
            let binds = applied(self.walked, declared.role, target, &components);
            out.statements.push(Statement { resource: target.to_string(), role: Some(declared.role), register: None, components, condition: declared.when.clone(), binds });
        }
    }

    fn state_registers(&self, target: &str, out: &mut Draws) {
        let (framework, declared) = (self.ini.host.framework(), self.roles.get(target).map(|declared| declared.role));
        for (slot, component, when) in self.slots.get(target).into_iter().flatten() {
            // A register a library the part runs declares as a sheet is that sheet, unless the author named the resource's
            // role; one nobody speaks for is stated as the register it is.
            let sheet = self.runs.get(component).into_iter().flatten().find_map(|pass| framework.sheet(pass, *slot));
            let role = match (sheet, declared) {
                (Some(sheet), declared) => Some(declared.unwrap_or(sheet)),
                (None, Some(_)) => None,
                (None, None) => self.role_held(target, *component, *slot),
            };
            out.statements.push(Statement { resource: target.to_string(), role, register: role.is_none().then_some(*slot), components: vec![*component], condition: when.clone(), binds: true });
        }
    }

    fn role_held(&self, target: &str, component: u32, register: u32) -> Option<Role> {
        let framework = self.ini.host.framework();
        let ways = walked::calls(self.walked).filter(|call| call.component == component).flat_map(|call| call.bound.iter().flatten());
        let ways = ways.filter(|way| way.registers.iter().any(|(at, bound)| *at == register && bound.as_deref() == Some(target)));
        let mut held = ways.map(|way| way.roles.iter().find(|(role, at)| at.as_deref() == Some(target) && framework.leaves_at(*role, register)).map(|(role, _)| *role));
        let first = held.next()??;
        held.all(|role| role == Some(first)).then_some(first)
    }
}

fn bound(target: &str, file: &str) -> TextureBinding {
    TextureBinding { file: file.to_string(), resource: target.to_string(), hash: None, priority: 0, section: String::new(), role: None, components: Vec::new(), condition: Condition::always(), slot: None }
}
