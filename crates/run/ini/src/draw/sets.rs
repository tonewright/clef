// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The vertex buffers a mod binds apart from its draws.
//!
//! A ZZMI mod draws through the index buffer's override and binds the object's vertex buffers in overrides of their
//! own, matched by the vertex buffers' hashes (`vb0 = ResourcePosition` under `[TextureOverride…Blend]`). Which
//! index buffer goes with which of them is the game's pairing and no line states it; here the resources' names pair
//! them, an index buffer's resource named after the set it draws from. A name is a seed and not an authority: the
//! caller proves it against the buffers (the index check) or replaces it by what an object table knows.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{binding, buffer_of, Buffer, DrawCall};
use xxmi_syntax::{Register, SectionKind};

/// The vertex buffers an object's draws were paired with, which an exporter binds in overrides of their own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VertexSet {
    /// The override that binds the first of them, lowercased.
    pub section: String,
    /// The hash that override matches, lowercased, where it states one.
    pub hash: Option<String>,
    /// By slot.
    pub buffers: BTreeMap<u32, Buffer>,
    /// The `[Resource*]` each slot was bound to, lowercased.
    pub resources: BTreeMap<u32, String>,
    /// The hash of the override that binds each slot, where it states one.
    pub hashes: BTreeMap<u32, String>,
}

/// A vertex buffer an override binds apart from the draws, which a draw of its object reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoundApart {
    pub slot: u32,
    /// The `[Resource*]` bound, lowercased.
    pub resource: String,
    pub buffer: Buffer,
    /// The override that binds it, lowercased, and the hash it matches, where it states one.
    pub section: String,
    pub hash: Option<String>,
}

/// What the walk of an ini gathers for [`VertexSet`]s and for pairing them.
#[derive(Default)]
pub(super) struct Sets {
    bound: BTreeMap<String, Vec<(u32, String)>>,
    index_of: BTreeMap<u32, String>,
    indexes: Vec<String>,
    runs: BTreeMap<String, String>,
}

impl Sets {
    /// A line of an override that is no part: the vertex buffers it binds.
    pub(super) fn line(&mut self, section: &str, assign: Option<(&str, &str)>) {
        let Some((slot, target)) = assign.and_then(binding) else { return };
        if let (Register::Vertex, slot) = slot {
            let held = self.bound.entry(section.to_string()).or_default();
            if !held.iter().any(|(had, name)| *had == slot && *name == target) {
                held.push((slot, target));
            }
        }
    }

    /// A line that runs a command list: what the list binds is what the override that runs it does.
    pub(super) fn run(&mut self, section: &str, assign: Option<(&str, &str)>) {
        if let Some((_, target)) = assign.filter(|(key, _)| xxmi_syntax::statement::run_phase(key.trim().as_bytes()).is_some()) {
            self.runs.entry(target.trim().to_ascii_lowercase()).or_insert_with(|| section.to_string());
        }
    }

    /// A line of a part's section: the index buffer it binds, the first of them.
    pub(super) fn part_line(&mut self, part: u32, assign: Option<(&str, &str)>) {
        if let Some(((Register::Index, _), target)) = assign.and_then(binding) {
            self.index_line(assign);
            self.index_of.entry(part).or_insert(target);
        }
    }

    /// A line of any section: an index buffer a draw may be bound to.
    pub(super) fn index_line(&mut self, assign: Option<(&str, &str)>) {
        if let Some(((Register::Index, _), target)) = assign.and_then(binding) {
            if !self.indexes.contains(&target) {
                self.indexes.push(target);
            }
        }
    }

    fn caller(&self, section: &str) -> String {
        let mut at = section;
        for _ in 0..8 {
            match self.runs.get(at) {
                Some(by) if by != at => at = by,
                _ => break,
            }
        }
        at.to_string()
    }

    /// Every vertex buffer an override binds apart from the draws, a file's, each once at its slot.
    pub(super) fn apart(&self, hashes: &BTreeMap<String, String>, declared: &BTreeMap<String, Buffer>, filled: &BTreeMap<String, String>, described: &BTreeMap<String, Buffer>) -> Vec<BoundApart> {
        let mut out: Vec<BoundApart> = Vec::new();
        for (section, (slot, resource)) in self.bound.iter().flat_map(|(section, slots)| slots.iter().map(move |one| (section, one))) {
            let Some(buffer) = buffer_of(resource, declared, filled, described) else { continue };
            if !out.iter().any(|had| had.slot == *slot && had.buffer == buffer) {
                let section = self.caller(section);
                out.push(BoundApart { slot: *slot, resource: resource.clone(), buffer, hash: hashes.get(&section).cloned(), section });
            }
        }
        out
    }

    /// Each call takes, at every vertex slot it leaves unbound, the buffer whose resource shares the longest name
    /// with the resource of the index buffer it draws, case and punctuation aside: what an exporter files an object's buffers under starts with what
    /// it files the object's index buffers under. Of resources that share as much, the one with the least left over is the object's own (`11Position` before `11wbPosition` for `11AIB`); a slot where two stand equal is left unbound. A call that binds some slots itself is paired only where its own agree with the names. A name ending in `.0`, `.1` and so on is of that variant and pairs only with those of its own.
    ///
    /// The sets this made, one for each distinct set of resources: the section that binds the first of them, its
    /// hash, and the buffers by slot.
    pub(super) fn pair(
        &self,
        calls: &mut [DrawCall],
        hashes: &BTreeMap<String, String>,
        declared: &BTreeMap<String, Buffer>,
        filled: &BTreeMap<String, String>,
        described: &BTreeMap<String, Buffer>,
    ) -> Vec<VertexSet> {
        let mut by_slot: BTreeMap<u32, Vec<(&String, &String)>> = BTreeMap::new();
        for (section, slots) in &self.bound {
            for (slot, name) in slots {
                by_slot.entry(*slot).or_default().push((name, section));
            }
        }
        let mut made: Vec<VertexSet> = Vec::new();
        let open = |call: &DrawCall| by_slot.keys().any(|slot| call.source.vertex.get(*slot as usize).is_some_and(Option::is_none));
        for call in calls.iter_mut().filter(|call| open(call)) {
            let drawn = call.source.index.as_ref();
            let named = self.indexes.iter().find(|name| drawn.is_some() && buffer_of(name, declared, filled, described).as_ref() == drawn);
            let Some(index) = named.or_else(|| self.index_of.get(&call.component)) else { continue };
            let mut resources: BTreeMap<u32, (String, String)> = BTreeMap::new();
            for (slot, all) in &by_slot {
                let found: Vec<(&String, &String)> = all.iter().filter(|(name, _)| variant(name) == variant(index)).copied().collect();
                let shared = |name: &String| words(name).zip(words(index)).take_while(|(a, b)| a == b).count();
                let best = found.iter().map(|(name, _)| shared(name)).max().unwrap_or(0);
                let rest = |name: &String| words(name).count() - shared(name);
                let nearest = found.iter().filter(|(name, _)| shared(name) == best).map(|(name, _)| rest(name)).min().unwrap_or(0);
                let tied: Vec<&(&String, &String)> = found.iter().filter(|(name, _)| shared(name) == best && rest(name) == nearest).collect();
                if best > SectionKind::Resource.prefix().map_or(0, str::len) && tied.iter().all(|(name, _)| *name == tied[0].0) {
                    resources.insert(*slot, (tied[0].0.clone(), tied[0].1.clone()));
                }
            }
            let mut buffers: BTreeMap<u32, Buffer> = resources.iter().filter_map(|(slot, (name, _))| Some((*slot, buffer_of(name, declared, filled, described)?))).collect();
            let kept: Vec<Option<&Buffer>> = buffers.iter().filter_map(|(slot, buffer)| Some((buffer, call.source.vertex.get(*slot as usize)?.as_ref()?))).map(|(buffer, bound)| (bound == buffer).then_some(bound)).collect();
            let binds = call.source.vertex.iter().any(Option::is_some);
            if kept.iter().any(Option::is_none) || (binds && kept.is_empty()) {
                continue;
            }
            for (slot, buffer) in &buffers {
                if let Some(at) = call.source.vertex.get_mut(*slot as usize).filter(|at| at.is_none()) {
                    *at = Some(buffer.clone());
                    let copied = call.slots.iter().any(|way| matches!(way.position, super::Slot::Copied(_)));
                    call.slots.iter_mut().filter(|_| *slot == 0 && !copied).for_each(|way| way.position = super::Slot::File);
                }
            }
            buffers.retain(|slot, buffer| call.source.vertex.get(*slot as usize).and_then(Option::as_ref) == Some(buffer));
            resources.retain(|slot, _| buffers.contains_key(slot));
            let names: BTreeMap<u32, String> = resources.iter().map(|(slot, (name, _))| (*slot, name.clone())).collect();
            if !buffers.is_empty() && !made.iter().any(|set| set.resources == names) {
                let section = resources.values().next().map(|(_, section)| section.clone()).unwrap_or_default();
                let section = self.caller(&section);
                let by_slot: BTreeMap<u32, String> = resources.iter().filter(|(slot, _)| buffers.contains_key(slot)).filter_map(|(slot, (_, from))| Some((*slot, hashes.get(&self.caller(from))?.clone()))).collect();
                made.push(VertexSet { hash: hashes.get(&section).cloned(), section, buffers, resources: names, hashes: by_slot });
            }
        }
        made
    }
}

fn variant(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(_, tail)| tail).filter(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
}

fn words(name: &str) -> impl Iterator<Item = char> + '_ {
    name.chars().filter(|c| c.is_alphanumeric()).map(|c| c.to_ascii_lowercase())
}

/// What every one of `names` starts with, where that is more than a word's start: not the first digits of a number each
/// goes on with, as `Resource005` and `Resource006` share no word.
pub fn prefix<'a>(names: impl Iterator<Item = &'a String>) -> Option<String> {
    let all: Vec<&String> = names.collect();
    let first = *all.first()?;
    let mut length = first.len();
    for name in &all {
        length = length.min(first.bytes().zip(name.bytes()).take_while(|(a, b)| a == b).count());
    }
    let digit = |at: usize| move |name: &&String| name.as_bytes().get(at).is_some_and(u8::is_ascii_digit);
    if all.iter().all(digit(length)) {
        length = first[..length].trim_end_matches(|c: char| c.is_ascii_digit()).len();
    }
    (length > SectionKind::Resource.prefix().map_or(0, str::len)).then(|| first[..length].to_string())
}

#[cfg(test)]
mod tests;
