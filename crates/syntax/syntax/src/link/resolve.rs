// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{lower, registered_name, Entry, Global, LoadSet};
use xxmi_expr::scan::variable_end;
use xxmi_expr::names::{Names, Referent, Variable};
use crate::section::SectionKind;

/// The key a global is stored under: `$\<namespace>\name` in a namespaced file, lowercased (IH `get_namespaced_var_name_lower`).
pub(crate) fn variable_key(name: &[u8], namespace: &[u8]) -> Vec<u8> {
    if namespace.is_empty() || name.len() < 2 {
        return lower(name);
    }
    let mut key = Vec::with_capacity(name.len() + namespace.len() + 3);
    key.extend_from_slice(b"$\\");
    key.extend_from_slice(namespace);
    key.push(b'\\');
    key.extend_from_slice(&name[1..]);
    lower(&key)
}

/// One file's view of the load set: names resolve in its namespace first, then as written.
pub struct Resolver<'a, 's> {
    set: &'a LoadSet<'s>,
    file: u32,
}

impl<'a, 's> Resolver<'a, 's> {
    pub(crate) fn new(set: &'a LoadSet<'s>, file: u32) -> Self {
        Self { set, file }
    }

    pub(crate) fn namespace(&self) -> &[u8] {
        self.set.namespace(self.file)
    }

    fn registered(&self, name: &[u8], kinds: &[SectionKind]) -> Option<&'a Entry> {
        let namespaced = registered_name(name, self.namespace());
        [namespaced, lower(name)]
            .iter()
            .filter_map(|key| self.set.entry_named(key))
            .find(|entry| kinds.contains(&entry.kind))
    }

    pub(crate) fn declaring(&self, referent: Referent, name: &[u8]) -> Option<&'a Entry> {
        sought(referent, name, |name, kinds| self.registered(name, kinds))
    }

    pub(crate) fn global(&self, name: &[u8]) -> Option<Global> {
        if name.len() < 2 || name[0] != b'$' || variable_end(name, 1) != name.len() {
            return None;
        }
        self.set.global(&variable_key(name, self.namespace())).or_else(|| self.set.global(&lower(name)))
    }
}

pub(super) fn sought<T>(referent: Referent, name: &[u8], find: impl Fn(&[u8], &[SectionKind]) -> Option<T>) -> Option<T> {
    match referent {
        Referent::Resource => find(name, &[SectionKind::Resource]),
        Referent::Pool => find(name, &[SectionKind::Pool]),
        Referent::CommandList => find(name, &[SectionKind::CommandList, SectionKind::BuiltInCommandList]),
        Referent::CustomShader => find(name, &[SectionKind::CustomShader, SectionKind::BuiltInCustomShader]),
        Referent::Filter => find(name, &[SectionKind::Filter]),
        Referent::Preset => find(&[b"preset".as_slice(), name].concat(), &[SectionKind::Preset]).or_else(|| find(name, &[SectionKind::Preset])),
    }
}

impl Names for Resolver<'_, '_> {
    fn variable(&self, name: &[u8]) -> Variable {
        match self.global(name) {
            Some(global) if global.locked => Variable::Locked,
            Some(_) => Variable::Free,
            None => Variable::Missing,
        }
    }

    fn section(&self, referent: Referent, name: &[u8]) -> bool {
        self.declaring(referent, name).is_some()
    }

    fn namespace_globals(&self) -> Vec<String> {
        if self.namespace().is_empty() {
            return Vec::new();
        }
        let prefix = variable_key(b"$_", self.namespace());
        let prefix = &prefix[..prefix.len() - 1];
        self.set.globals.keys().filter_map(|key| key.strip_prefix(prefix)).map(|name| String::from_utf8_lossy(name).into_owned()).collect()
    }
}
