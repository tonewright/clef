// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a slot of a draw holds, from what one way to it bound there.

use xxmi_eval::{Binding, Run};

use super::super::buffers::Buffers;
use super::super::ini::Ini;
use super::super::{Buffer, DrawSource, Slot, STREAMS};

pub(super) struct Known<'a> {
    pub(super) ini: Ini<'a>,
    pub(super) buffers: &'a Buffers,
    pub(super) writers: rest::Writers,
    pub(super) present: rest::Present,
    positions: Option<u32>,
    pub(super) rests: rest::Rests,
    waiting: std::sync::Mutex<std::collections::BTreeSet<String>>,
}

pub(super) struct Streams {
    pub(super) index: Slot,
    pub(super) vertex: [Slot; STREAMS],
    pub(super) beside: DrawSource,
}

impl Streams {
    pub(super) fn game(&self) -> bool {
        self.vertex.iter().all(|held| *held == Slot::Game)
    }

    pub(super) fn computed(&self) -> bool {
        self.vertex.iter().any(|held| matches!(held, Slot::Computed(_)))
    }
}

impl<'a> Known<'a> {
    pub(super) fn new(ini: Ini<'a>, buffers: &'a Buffers, positions: Option<u32>) -> Self {
        Known { ini, buffers, writers: rest::Writers::default(), present: rest::Present::default(), positions, rests: rest::Rests::default(), waiting: Default::default() }
    }

    pub(super) fn waiting(self) -> std::collections::BTreeSet<String> {
        self.waiting.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(super) fn held(&self, run: &Run, slot: Option<u32>) -> Slot {
        match slot.and_then(|slot| run.bound.iter().find(|(had, _)| *had == slot)).map(|(_, held)| held) {
            Some(Binding::Saved(_, Some(row))) if slot.is_some_and(|slot| Some(slot) == self.positions) => self.ini.part_at(*row).map_or(Slot::Game, Slot::Copied),
            None | Some(Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. }) => Slot::Game,
            Some(Binding::Null) => Slot::Nothing,
            Some(Binding::Unknown) => Slot::Unread,
            Some(Binding::Resource(name)) => self.named(name),
        }
    }

    pub(super) fn streams(&self, run: &Run, index: Option<u32>, vertex: &[Option<u32>; STREAMS]) -> Streams {
        let beside = DrawSource { index: self.beside(run, index), vertex: vertex.map(|at| self.beside(run, at)) };
        Streams { index: self.held(run, index), vertex: vertex.map(|at| self.held(run, at)), beside }
    }

    fn beside(&self, run: &Run, slot: Option<u32>) -> Option<Buffer> {
        let Some(Binding::Resource(name)) = slot.and_then(|slot| run.bound.iter().find(|(had, _)| *had == slot)).map(|(_, held)| held) else { return None };
        match self.buffers.declared(name) {
            Some(_) => None,
            None => self.theirs(name),
        }
    }

    pub(super) fn copied_by_pass(&self, name: &str) -> Option<Buffer> {
        let copied = self.buffers.links(name).filter(|link| self.written(link)).find_map(|link| self.ini.elsewhere.resources.buffer(link, self.ini.here))?;
        Some(self.buffers.every().find(|own| own.file.eq_ignore_ascii_case(&copied.file)).cloned().unwrap_or(copied))
    }

    pub(super) fn theirs(&self, name: &str) -> Option<Buffer> {
        self.buffers.links(name).find_map(|link| self.ini.elsewhere.resources.buffer(link, self.ini.here))
    }

    fn written(&self, link: &str) -> bool {
        self.ini.elsewhere.written.contains(&self.ini.across(link))
    }

    fn named(&self, name: &str) -> Slot {
        if self.buffers.declared(name).is_some() {
            return Slot::File;
        }
        let links: Vec<&str> = self.buffers.links(name).collect();
        let beside = links.iter().find(|link| self.ini.elsewhere.resources.is_beside(link, self.ini.here)).map(|link| Slot::Beside((*link).to_string()));
        let written = || links.iter().find(|link| self.written(link)).map(|link| Slot::Computed((*link).to_string()));
        beside.or_else(written).unwrap_or(Slot::Nothing)
    }
}

mod rest;

#[cfg(test)]
mod tests;
