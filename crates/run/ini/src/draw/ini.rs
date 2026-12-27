// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One ini as its draws are read: its text, what its lines run under, and its place among the mod's others.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::Conditions;
use xxmi_host::Host;
use xxmi_syntax::Document;

use super::blending::Run;
use super::lists::Elsewhere;
use super::Condition;

#[derive(Clone, Copy)]
pub(super) struct Ini<'a> {
    pub(super) source: &'a str,
    pub(super) document: &'a Document<'a>,
    pub(super) namespace: Option<&'a str>,
    pub(super) conditions: &'a Conditions,
    pub(super) host: &'a dyn Host,
    pub(super) elsewhere: &'a Elsewhere<'a>,
    pub(super) here: usize,
    pub(super) parts: &'a BTreeMap<String, u32>,
}

impl<'a> Ini<'a> {
    pub(super) fn hop(self, entry: Option<usize>) -> impl Fn(&Run) -> Condition + 'a {
        move |run| run.there.clone().unwrap_or_else(|| self.conditions.within(entry, run.at))
    }

    pub(super) fn across(&self, name: &str) -> String {
        xxmi_program::across(self.namespace, name)
    }

    pub(super) fn part_at(&self, row: usize) -> Option<u32> {
        self.parts.iter().find(|(name, _)| self.conditions.entry(name) == Some(row)).map(|(_, &id)| id)
    }

    pub(super) fn skins(&self) -> BTreeSet<String> {
        self.conditions.remaps().into_iter().flat_map(|r| r.palettes).flat_map(|p| [p.palette, p.skeleton]).flatten().collect()
    }
}
