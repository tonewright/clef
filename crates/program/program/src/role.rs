// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mod says one of its textures is for, and the line that says it.

use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex, PoisonError};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The word a game calls one of its texture roles, as a library's table spells it.
///
/// Only a word: what it means, and whether the game has it, is the game's (`xxmi-game`). Ordered by the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Role(&'static str);

impl Serialize for Role {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

static WORDS: LazyLock<Mutex<BTreeSet<&'static str>>> = LazyLock::new(Mutex::default);

/// A word read is kept once for as long as the process lives.
impl<'de> Deserialize<'de> for Role {
    fn deserialize<D: Deserializer<'de>>(read: D) -> Result<Self, D::Error> {
        let word = String::deserialize(read)?;
        let mut words = WORDS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(had) = words.get(word.as_str()) {
            return Ok(Self(had));
        }
        let kept: &'static str = Box::leak(word.into_boxed_str());
        words.insert(kept);
        Ok(Self(kept))
    }
}

impl Role {
    /// The role called `word`.
    pub const fn new(word: &'static str) -> Self {
        Self(word)
    }

    /// The word.
    pub const fn word(self) -> &'static str {
        self.0
    }
}

/// What a mod's `Resource\<namespace>\<Spelled> = ref <target>` line says, before a library says what the spelling is.
///
/// Not a guess: it is an author naming a resource in a shared library's namespace, which states the role outright.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Declared {
    /// Lowercased.
    pub namespace: String,
    /// Lowercased.
    pub spelled: String,
    /// The `[Resource*]` it copies, lowercased.
    pub target: String,
}

/// The binding a library's list sets a role into, `<namespace>\<role>`: one no line of an ini binds, so the copy never
/// meets a slot a mod binds itself.
pub(crate) fn set_into(namespace: &str, spelled: &str) -> String {
    format!("{namespace}\\{spelled}")
}

/// A role a library's list sets into a binding of its own, from a resource a mod binds it in.
pub struct Applied<'a> {
    /// The library's namespace, lowercased.
    pub namespace: &'a str,
    /// The role as the mod spells it, lowercased.
    pub spelled: &'a str,
    /// The binding the list sets the role into.
    pub slot: usize,
    /// The binding the mod names it by, `Resource\<namespace>\<role>`.
    pub resource: usize,
}

/// Each binding of `bindings` naming a library's role, with the binding the list sets that role into.
pub fn applied<'a, 'b>(bindings: &'b [&'a str]) -> impl Iterator<Item = Applied<'a>> + 'b {
    let at: fx_hash::FxMap<&str, usize> = bindings.iter().enumerate().rev().map(|(slot, name)| (*name, slot)).collect();
    bindings.iter().enumerate().filter_map(move |(resource, name)| {
        let (namespace, spelled) = role_resource(name)?;
        let slot = *at.get(set_into(namespace, spelled).as_str())?;
        Some(Applied { namespace, spelled, slot, resource })
    })
}

pub(crate) fn role_resource(binding: &str) -> Option<(&str, &str)> {
    let mut parts = binding.strip_prefix("resource\\")?.split('\\');
    let (namespace, spelled) = (parts.next()?, parts.next()?);
    parts.next().is_none().then_some((namespace, spelled))
}

/// `Resource\RabbitFX\Diffuse = ref ResourceTexture1` -- an author naming what one of their textures is for.
///
/// The namespace and the spelling are read and not checked: which words mean a role is the library's, and a second
/// library offering `\Whatever\Diffuse` reads the same way. `= null` is skipped, since a library's own ini clears these
/// between draws and a clear is not a declaration.
pub fn declared_role(line: &str) -> Option<Declared> {
    let (key, value) = xxmi_syntax::bytes::entry(line.as_bytes(), xxmi_syntax::Span::new(0, line.len()))?;
    declared_role_of((&line[key.from as usize..key.to as usize], &line[value.from as usize..value.to as usize]))
}

/// [`declared_role`], of a line already read as its key and its value.
pub fn declared_role_of((key, value): (&str, &str)) -> Option<Declared> {
    if !key.as_bytes().get(..9).is_some_and(|head| head.eq_ignore_ascii_case(b"resource\\")) {
        return None;
    }
    let mut parts = key.split('\\');
    if !parts.next()?.trim().eq_ignore_ascii_case("Resource") {
        return None;
    }
    let namespace = parts.next()?.trim().to_ascii_lowercase();
    let spelled = parts.next()?.trim().to_ascii_lowercase();
    if parts.next().is_some() {
        return None;
    }
    let target = xxmi_syntax::value::copy_source(value)?.to_ascii_lowercase();
    xxmi_syntax::is_resource(&target).then_some(Declared { namespace, spelled, target })
}
