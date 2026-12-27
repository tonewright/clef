// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Names, as a program reads them: which slot a `$name` is, in which namespace,
//! and which names a file declares before it uses them.

use std::hash::BuildHasher;

use fx_hash::{FxBuild, FxMap, FxSet};
use xxmi_syntax::{Register, Stage};

use xxmi_logic::{expr::{Names, Node}};

#[derive(Default)]
pub(super) struct Namer {
    pub(super) slots: FxMap<String, usize>,
    pub(super) names: Vec<String>,
    /// By the name's hash; see [`Namer::intern_hashed`].
    pub(super) atoms: FxMap<u64, usize>,
    pub(super) atom_names: Vec<String>,
    pub(super) declared: FxSet<String>,
    pub(super) pressed: FxSet<String>,
    pub(super) locals: FxMap<String, FxSet<String>>,
    pub(super) namespace: Option<String>,
    /// The section being read, lowercased.
    pub(super) section: String,
    /// Whether it declares any local, so most names skip the lookup.
    pub(super) has_locals: bool,
    pub(super) buffer: String,
    pub(super) key: String,
    pub(super) nodes: Vec<Node>,
    /// Every slot or resource a command list binds or reads a binding from, lowercased, by position; keyed by hash.
    pub(super) bindings: FxMap<u64, usize>,
    pub(super) binding_names: Vec<String>,
    pub(super) range: Option<(Option<u32>, Option<u32>)>,
    /// Whether no line of the file sets `$object_detected` to anything but 0, so a read of it is the mod drawn.
    pub(super) presence_unset: bool,
    pub(super) pools: PoolUses,
    pub(super) sighted: FxSet<usize>,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum PoolBy {
    Every,
    Variable(usize),
}

pub(super) enum PoolAt {
    Read { node: usize, written: String },
    Write(usize),
}

#[derive(Default)]
pub(super) struct PoolUses {
    pub(super) uses: Vec<(usize, PoolBy, PoolAt)>,
    pub(super) others: Vec<String>,
    pub(super) unread: Vec<(String, u32)>,
}

impl Namer {
    pub(super) fn register(&mut self, raw: &str) -> usize {
        let lower = raw.to_ascii_lowercase();
        let (register, format) = lower.strip_suffix("->format").map_or((lower.as_str(), ""), |register| (register, "->format"));
        let Some((held, Some(at))) = xxmi_syntax::slot(register) else { return self.atom(raw) };
        let named = match held.spells(at, register) {
            true => std::borrow::Cow::Borrowed(lower.as_str()),
            false => std::borrow::Cow::Owned(format!("{}{format}", held.name(at))),
        };
        let sighted = !format.is_empty() && held == Register::Output;
        let target = sighted || held == Register::Output && at > 0;
        let atom = match self.range {
            Some((first, count)) if held == Register::Texture(Stage::Pixel) || target => self.atom(&xxmi_facts::atoms::qualified(&named, first, count)),
            _ => self.atom(&named),
        };
        if sighted {
            self.sighted.insert(atom);
        }
        atom
    }

    fn intern(map: &mut FxMap<String, usize>, names: &mut Vec<String>, key: &str) -> usize {
        if let Some(&at) = map.get(key) {
            return at;
        }
        names.push(key.to_string());
        map.insert(key.to_string(), names.len() - 1);
        names.len() - 1
    }

    /// [`Self::intern`] with one allocation per new name rather than two: the map holds the name's hash, and a
    /// collision steps to the next key. For the names nothing outside a reading looks up by text.
    fn intern_hashed(map: &mut FxMap<u64, usize>, names: &mut Vec<String>, key: &str) -> usize {
        let mut probe = FxBuild::default().hash_one(key);
        loop {
            match map.get(&probe) {
                Some(&at) if names[at] == key => return at,
                Some(_) => probe = probe.wrapping_add(0x9e37_79b9_7f4a_7c15),
                None => {
                    names.push(key.to_string());
                    map.insert(probe, names.len() - 1);
                    return names.len() - 1;
                }
            }
        }
    }

    /// A slot (`ib`, `vb0`, `ps-t3`) or a resource (`ResourceX`), by the position a run binds it at.
    pub(super) fn binding(&mut self, raw: &str) -> u32 {
        self.key.clear();
        self.key.push_str(raw.trim());
        self.key.make_ascii_lowercase();
        if let Some(own) = xxmi_syntax::namespace::own_resource(self.namespace.as_deref(), &self.key) {
            self.key = own;
        }
        Self::intern_hashed(&mut self.bindings, &mut self.binding_names, &self.key) as u32
    }

    /// A shader parameter written as `x87 = …`, apart from `$x87`, which is a variable of the mod.
    pub(super) fn parameter(&mut self, raw: &str) -> usize {
        self.key.clear();
        self.key.push(PARAMETER);
        match xxmi_syntax::ini_param_name(raw.as_bytes()) {
            Some(name) => self.key.push_str(&name),
            None => self.key.push_str(&raw.to_ascii_lowercase()),
        }
        Self::intern(&mut self.slots, &mut self.names, &self.key)
    }

    pub(super) fn pool(&mut self, name: &str) -> usize {
        self.key.clear();
        self.key.push_str(name);
        self.key.make_ascii_lowercase();
        Self::intern(&mut self.slots, &mut self.names, &self.key)
    }

    pub(super) fn named(&mut self, raw: &str, local: bool) -> usize {
        self.buffer.clear();
        self.buffer.push_str(raw);
        self.buffer.make_ascii_lowercase();
        if local {
            let name = std::mem::take(&mut self.buffer);
            let slot = self.local(&name);
            self.buffer = name;
            return slot;
        }
        match &self.namespace {
            Some(ns) if !self.buffer.contains('\\') && self.declared.contains(&self.buffer) => {
                self.key.clear();
                xxmi_syntax::namespace::qualify(&mut self.key, ns, &self.buffer);
                Self::intern(&mut self.slots, &mut self.names, &self.key)
            }
            _ => Self::intern(&mut self.slots, &mut self.names, &self.buffer),
        }
    }

    pub(super) fn local(&mut self, name: &str) -> usize {
        self.key.clear();
        self.key.push_str(&self.section);
        self.key.push('\u{1}');
        self.key.push_str(name);
        Self::intern(&mut self.slots, &mut self.names, &self.key)
    }
}

impl Names for Namer {
    fn variable(&mut self, raw: &str) -> usize {
        self.buffer.clear();
        self.buffer.push_str(raw);
        self.buffer.make_ascii_lowercase();
        let local = self.has_locals && self.locals.get(&self.section).is_some_and(|l| l.contains(&self.buffer));
        self.named(raw, local)
    }

    fn atom(&mut self, raw: &str) -> usize {
        self.buffer.clear();
        self.buffer.push_str(raw);
        self.buffer.make_ascii_lowercase();
        Self::intern_hashed(&mut self.atoms, &mut self.atom_names, &self.buffer)
    }

    fn nodes(&mut self) -> &mut Vec<Node> {
        &mut self.nodes
    }
}

/// Whether a program's name is a section's `local`, which stands for what it was computed from, rather than a variable.
pub fn is_local(name: &str) -> bool {
    name.contains('\u{1}')
}

/// Whether a program's name is an ini param (`x`, `y1`), a shader's parameter, rather than a variable.
pub fn is_parameter(name: &str) -> bool {
    name.starts_with(PARAMETER)
}

/// The ini param a program's name is, as the ini spells it lowercased (`x87`), where it is one.
pub fn parameter_of(name: &str) -> Option<&str> {
    name.strip_prefix(PARAMETER)
}

/// The name the identity of what the game bound at `binding` goes by in a run's conditions.
pub fn identity(binding: &str) -> String {
    format!("{IDENTITY}{binding}")
}

/// Whether a condition's variable is an identity's rather than the ini's.
pub fn is_identity(name: &str) -> bool {
    name.starts_with(IDENTITY)
}

pub(super) const PARAMETER: char = '\u{2}';
const IDENTITY: char = '\u{3}';

pub(crate) fn plain(text: &str, held: Option<(Register, Option<u32>)>) -> std::borrow::Cow<'_, str> {
    match held {
        Some((held, Some(at))) if !held.spells(at, text) => std::borrow::Cow::Owned(held.name(at)),
        _ => std::borrow::Cow::Borrowed(text),
    }
}
