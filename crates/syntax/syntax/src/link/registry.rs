// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashMap;

use super::resolve::{variable_key, Resolver};
use super::{lower, registered_name, LoadSet};
use xxmi_expr::scan::variable_end;
use xxmi_expr::names::{Names, Referent, Variable};
use crate::section::SectionKind;

/// What a load set registered, owned and without its files: the globals and sections a file read
/// beside it can name.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    globals: HashMap<Vec<u8>, bool>,
    sections: HashMap<Vec<u8>, SectionKind>,
}

impl Registry {
    pub fn of(set: &LoadSet) -> Self {
        let globals = set.globals.iter().map(|(key, global)| (key.clone(), global.locked)).collect();
        let sections = set.entries.iter().map(|entry| (entry.key.clone(), entry.kind)).collect();
        Self { globals, sections }
    }

    pub fn globals(&self) -> usize {
        self.globals.len()
    }

    /// Whether the load set declares the variable spelled `$\<namespace>\<name>`, in any case.
    pub fn declares(&self, variable: &str) -> bool {
        self.globals.contains_key(&lower(variable.as_bytes()))
    }

    fn global(&self, key: &[u8]) -> Option<bool> {
        self.globals.get(key).copied()
    }

    fn registered(&self, name: &[u8], namespace: &[u8], kinds: &[SectionKind]) -> bool {
        [registered_name(name, namespace), lower(name)].iter().filter_map(|key| self.sections.get(key)).any(|kind| kinds.contains(kind))
    }
}

/// A file of one load set read beside what others registered: its own set first, then each registry in
/// turn, each in the file's namespace before the name as written.
pub struct Beside<'a, 's> {
    pub own: Resolver<'a, 's>,
    pub registries: &'a [&'a Registry],
}

impl Names for Beside<'_, '_> {
    fn variable(&self, name: &[u8]) -> Variable {
        let own = self.own.variable(name);
        if own != Variable::Missing || name.len() < 2 || name[0] != b'$' || variable_end(name, 1) != name.len() {
            return own;
        }
        let namespaced = variable_key(name, self.own.namespace());
        let bare = lower(name);
        let found = self.registries.iter().find_map(|registry| registry.global(&namespaced).or_else(|| registry.global(&bare)));
        match found {
            Some(true) => Variable::Locked,
            Some(false) => Variable::Free,
            None => Variable::Missing,
        }
    }

    fn section(&self, referent: Referent, name: &[u8]) -> bool {
        if self.own.section(referent, name) {
            return true;
        }
        let namespace = self.own.namespace();
        let registered = |name: &[u8], kinds: &[SectionKind]| self.registries.iter().any(|registry| registry.registered(name, namespace, kinds));
        match referent {
            Referent::Resource => registered(name, &[SectionKind::Resource]),
            Referent::Pool => registered(name, &[SectionKind::Pool]),
            Referent::CommandList => registered(name, &[SectionKind::CommandList, SectionKind::BuiltInCommandList]),
            Referent::CustomShader => registered(name, &[SectionKind::CustomShader, SectionKind::BuiltInCustomShader]),
            Referent::Filter => registered(name, &[SectionKind::Filter]),
            Referent::Preset => {
                let prefixed = [b"preset".as_slice(), name].concat();
                registered(&prefixed, &[SectionKind::Preset]) || registered(name, &[SectionKind::Preset])
            }
        }
    }

    fn namespace_globals(&self) -> Vec<String> {
        self.own.namespace_globals()
    }
}
