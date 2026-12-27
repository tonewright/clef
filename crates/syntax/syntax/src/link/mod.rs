// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod files;
#[cfg(any(test, feature = "fixture"))]
pub mod fixture;
mod include;
mod loader;
mod paths;
mod reach;
mod registry;
mod resolve;

pub use files::Files;
pub use include::{excluded, glob, ini, ini_named, load, miscased, walked, Include, Loaded, BUILT_IN, EXCLUDED};
pub use loader::{loader_of, loaders_in, MAIN};
pub use paths::{locations, moved, paths, shaders, Location};
pub use reach::Reached;
pub use registry::{Beside, Registry};
pub use resolve::Resolver;

use std::collections::HashMap;

use crate::document::{Document, Fate, Origin};
use crate::section::SectionKind;
use crate::statement::{self, List, Part, Statement};

/// One file the loader reads, by its path relative to the loader's folder.
pub struct File<'s> {
    pub path: String,
    pub document: Document<'s>,
    pub origin: Origin,
}

impl<'s> File<'s> {
    pub fn parse(loaded: &'s Loaded) -> Self {
        Self { path: loaded.path.clone(), document: Document::parse(&loaded.bytes, loaded.origin), origin: loaded.origin }
    }
}

/// A section as the loader registers it across every file: its parts in load order.
#[derive(Debug, Clone)]
pub struct Entry {
    pub key: Vec<u8>,
    pub kind: SectionKind,
    pub parts: Vec<(u32, u32)>,
}

/// What became of a file's kept section once every file is registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Linked {
    Registered(u32),
    Merged(u32),
    Duplicate(u32),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Global {
    pub locked: bool,
    pub file: u32,
}

/// Every file the loader reads, with namespaces, the section registry and globals decided across them.
pub struct LoadSet<'s> {
    files: Vec<File<'s>>,
    namespaces: Vec<Vec<u8>>,
    pub(crate) entries: Vec<Entry>,
    index: HashMap<Vec<u8>, u32>,
    fates: HashMap<(u32, u32), Linked>,
    pub(crate) globals: HashMap<Vec<u8>, Global>,
    redeclared: Vec<(u32, u32)>,
}

fn lower(bytes: &[u8]) -> Vec<u8> {
    bytes.to_ascii_lowercase()
}

fn namespace(document: &Document, path: &str, origin: Origin) -> Vec<u8> {
    let path: &[u8] = if origin == Origin::Included { path.as_bytes() } else { b"" };
    crate::namespace::of_file(document.declared_namespace(), path).to_vec()
}

/// The name a section is registered under as the loader spells it (IH `get_namespaced_section_name`): its prefix as
/// the table spells it, `\<namespace>\` and the rest as written; one of no prefix kind, or in no namespace, as written.
pub fn spelled_name(name: &[u8], namespace: &[u8]) -> Vec<u8> {
    match SectionKind::of(name).prefix() {
        Some(prefix) if !namespace.is_empty() => {
            let mut key = Vec::with_capacity(name.len() + namespace.len() + 2);
            key.extend_from_slice(prefix.as_bytes());
            key.push(b'\\');
            key.extend_from_slice(namespace);
            key.push(b'\\');
            key.extend_from_slice(&name[prefix.len()..]);
            key
        }
        _ => name.to_vec(),
    }
}

/// [`spelled_name`] lowercased, as names are compared: a `run` names a section so in its own namespace first, then as
/// written.
pub fn registered_name(name: &[u8], namespace: &[u8]) -> Vec<u8> {
    let mut key = spelled_name(name, namespace);
    key.make_ascii_lowercase();
    key
}

/// [`spelled_name`] of text: what a hash's TextureOverride sections are ordered by.
pub fn spelled(name: &str, namespace: &str) -> String {
    String::from_utf8(spelled_name(name.as_bytes(), namespace.as_bytes())).unwrap_or_else(|bad| String::from_utf8_lossy(bad.as_bytes()).into_owned())
}

/// [`registered_name`] of text.
pub fn registered(name: &str, namespace: &str) -> String {
    let mut key = spelled(name, namespace);
    key.make_ascii_lowercase();
    key
}

/// The section a `run`'s value names, lowercased, by its name in its own file: a kind a `run` names written in
/// `namespace` (`CommandList\<namespace>\Draw`) as `commandlistdraw`; any other as written.
pub fn run_target(value: &str, namespace: Option<&str>) -> String {
    let target = value.trim().to_ascii_lowercase();
    let (kind, rest) = SectionKind::split(&target);
    let prefix = target.len() - rest.len();
    match kind.run().and_then(|_| rest.strip_prefix('\\')?.strip_prefix(namespace?)?.strip_prefix('\\')) {
        Some(name) => format!("{}{name}", &target[..prefix]),
        None => target,
    }
}

impl<'s> LoadSet<'s> {
    /// Link files in the order the loader reads them.
    pub fn new(files: Vec<File<'s>>) -> Self {
        let namespaces = files.iter().map(|file| namespace(&file.document, &file.path, file.origin)).collect();
        let mut set = Self {
            files,
            namespaces,
            entries: Vec::new(),
            index: HashMap::new(),
            fates: HashMap::new(),
            globals: HashMap::new(),
            redeclared: Vec::new(),
        };
        set.register_sections();
        set.register_globals();
        set
    }

    fn register_sections(&mut self) {
        for (file, entry) in self.files.iter().enumerate() {
            let namespace = &self.namespaces[file];
            for (section, s) in entry.document.sections().iter().enumerate() {
                if s.fate != Fate::Kept {
                    continue;
                }
                let key = registered_name(entry.document.text(s.name), namespace);
                let at = (file as u32, section as u32);
                if s.kind == SectionKind::Include {
                    self.fates.insert(at, Linked::Registered(self.entries.len() as u32));
                    self.entries.push(Entry { key, kind: s.kind, parts: vec![at] });
                    continue;
                }
                let fate = match self.index.get(&key) {
                    None => {
                        let index = self.entries.len() as u32;
                        self.index.insert(key.clone(), index);
                        self.entries.push(Entry { key, kind: s.kind, parts: vec![at] });
                        Linked::Registered(index)
                    }
                    Some(&index) if !namespace.is_empty() && s.kind.prefix().is_none() => {
                        self.entries[index as usize].parts.push(at);
                        Linked::Merged(index)
                    }
                    Some(&index) => Linked::Duplicate(index),
                };
                self.fates.insert(at, fate);
            }
        }
    }

    fn register_globals(&mut self) {
        let Some(&constants) = self.index.get(b"constants".as_slice()) else { return };
        let parts = self.entries[constants as usize].parts.clone();
        for (file, section) in parts {
            let lines: Vec<u32> = self.files[file as usize].document.body(section).map(|(line, _)| line).collect();
            for line in lines {
                let resolver = Resolver::new(self, file);
                let declared = statement::declaration(&self.files[file as usize].document, line, &resolver);
                let Some(Statement::Global { name, locked, .. }) = declared else { continue };
                let name = self.files[file as usize].document.text(name);
                let key = resolve::variable_key(name, &self.namespaces[file as usize]);
                match self.globals.entry(key) {
                    std::collections::hash_map::Entry::Occupied(_) => self.redeclared.push((file, line)),
                    std::collections::hash_map::Entry::Vacant(slot) => {
                        slot.insert(Global { locked, file });
                    }
                }
            }
        }
    }

    pub fn files(&self) -> &[File<'s>] {
        &self.files
    }

    pub fn namespace(&self, file: u32) -> &[u8] {
        &self.namespaces[file as usize]
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The fate of a file's section in the registry; `None` for a section its own file already dropped or merged.
    pub fn fate(&self, file: u32, section: u32) -> Option<Linked> {
        self.fates.get(&(file, section)).copied()
    }

    /// `[Constants]` lines whose global was already declared, as `(file, line)`.
    pub fn redeclared(&self) -> &[(u32, u32)] {
        &self.redeclared
    }

    pub fn resolver(&self, file: u32) -> Resolver<'_, 's> {
        Resolver::new(self, file)
    }

    pub(crate) fn entry_named(&self, key: &[u8]) -> Option<&Entry> {
        self.index.get(key).map(|&index| &self.entries[index as usize])
    }

    pub(crate) fn global(&self, key: &[u8]) -> Option<Global> {
        self.globals.get(key).copied()
    }

    /// Read a registered command list with every part's own names; `[Present]` gathered from every file is one list.
    pub fn list(&self, entry: u32) -> List {
        let resolvers: Vec<Resolver> = self.entries[entry as usize].parts.iter().map(|&(file, _)| Resolver::new(self, file)).collect();
        let parts: Vec<Part> = self.entries[entry as usize]
            .parts
            .iter()
            .zip(&resolvers)
            .map(|(&(file, section), names)| Part { document: &self.files[file as usize].document, section, names })
            .collect();
        statement::read_parts(&parts)
    }
}
