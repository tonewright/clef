// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a slot of a draw holds, from what one way to it bound there.

use std::collections::BTreeMap;

use xxmi_eval::{Binding, Conditions, Run};

use super::super::lists::Elsewhere;
use super::super::declared::file_of;
use super::super::{filling, Buffer, Slot};

type Tables<'a> = (&'a BTreeMap<String, Buffer>, &'a BTreeMap<String, String>, &'a BTreeMap<String, Buffer>);

pub(super) struct Known<'a> {
    pub(super) declared: &'a BTreeMap<String, Buffer>,
    pub(super) filled: &'a BTreeMap<String, String>,
    pub(super) described: &'a BTreeMap<String, Buffer>,
    pub(super) elsewhere: &'a Elsewhere<'a>,
    pub(super) here: usize,
    pub(super) namespace: Option<&'a str>,
    pub(super) writers: rest::Writers,
    pub(super) present: rest::Present,
    pub(super) conditions: &'a Conditions,
    parts: &'a BTreeMap<String, u32>,
    positions: Option<u32>,
    pub(super) rests: rest::Rests,
    pub(super) memo: xxmi_logic::symbolic::Memo,
    pub(super) waiting: std::cell::RefCell<std::collections::BTreeSet<String>>,
}

impl<'a> Known<'a> {
    pub(super) fn new((declared, filled, described): Tables<'a>, (elsewhere, here, namespace): (&'a Elsewhere<'a>, usize, Option<&'a str>), (conditions, parts, positions): (&'a Conditions, &'a BTreeMap<String, u32>, Option<u32>)) -> Self {
        Known { declared, filled, described, elsewhere, here, namespace, writers: rest::Writers::default(), present: rest::Present::default(), conditions, parts, positions, rests: rest::Rests::default(), memo: xxmi_logic::symbolic::Memo::new(Vec::new()), waiting: Default::default() }
    }

    pub(super) fn held(&self, run: &Run, slot: Option<u32>) -> Slot {
        match slot.and_then(|slot| run.bound.iter().find(|(had, _)| *had == slot)).map(|(_, held)| held) {
            Some(Binding::Saved(_, Some(row))) if slot.is_some_and(|slot| Some(slot) == self.positions) => self.part_of(*row).map_or(Slot::Game, Slot::Copied),
            None | Some(Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. }) => Slot::Game,
            Some(Binding::Null) => Slot::Nothing,
            Some(Binding::Unknown) => Slot::Unread,
            Some(Binding::Resource(name)) => self.named(name),
        }
    }

    fn part_of(&self, row: usize) -> Option<u32> {
        self.parts.iter().find(|(name, _)| self.conditions.entry(name) == Some(row)).map(|(_, &id)| id)
    }

    pub(super) fn beside(&self, run: &Run, slot: Option<u32>) -> Option<Buffer> {
        let Some(Binding::Resource(name)) = slot.and_then(|slot| run.bound.iter().find(|(had, _)| *had == slot)).map(|(_, held)| held) else { return None };
        match file_of(name, self.declared, self.filled) {
            Some(_) => None,
            None => filling(name, self.filled).find_map(|link| self.elsewhere.buffer(link, self.here)),
        }
    }

    pub(super) fn copied_by_pass(&self, name: &str) -> Option<Buffer> {
        let copied = filling(name, self.filled).filter(|link| self.elsewhere.written.contains(&xxmi_program::across(self.namespace, link))).find_map(|link| self.elsewhere.buffer(link, self.here))?;
        Some(self.declared.values().find(|own| own.file.eq_ignore_ascii_case(&copied.file)).cloned().unwrap_or(copied))
    }

    fn named(&self, name: &str) -> Slot {
        if file_of(name, self.declared, self.filled).is_some() {
            return Slot::File;
        }
        let links: Vec<&str> = filling(name, self.filled).collect();
        let beside = links.iter().find(|link| self.elsewhere.is_beside(link, self.here)).map(|link| Slot::Beside((*link).to_string()));
        let written = || links.iter().find(|link| self.elsewhere.written.contains(&xxmi_program::across(self.namespace, link))).map(|link| Slot::Computed((*link).to_string()));
        beside.or_else(written).unwrap_or(Slot::Nothing)
    }
}

mod rest;

#[cfg(test)]
mod tests;
