// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::Diagram;
use xxmi_program::PictureCells;

use super::super::super::symbolic::{num, Leaf, Sym};
use super::super::super::NULL;
use super::beside::{Beside, Cell};
use super::Machine;
use crate::{shared_binding, Program, Stmt};

pub(super) fn cells(program: &Program, slots: usize, beside: Option<&Beside>) -> PictureCells {
    if !program.binds_pictures() && beside.is_none_or(|b| !b.programs.iter().any(|p| p.binds_pictures())) {
        return PictureCells::default();
    }
    let extra = beside.map_or(&[][..], |b| &b.extra[..]);
    let count = program.index.bindings.len();
    let own: Vec<String> = (0..count).map(|at| shared_binding(program, at)).collect();
    let extra = extra.iter().enumerate().filter_map(|(at, cell)| match cell {
        Cell::Binding(name) => Some((slots + count + at, name.as_str())),
        Cell::Variable { .. } => None,
    });
    PictureCells::of(own.iter().enumerate().map(|(at, name)| (slots + at, name.as_str())).chain(extra))
}

impl Machine<'_> {
    pub(super) fn pictured(&mut self, stmt: &Stmt) {
        let offset = self.here().index.names.len();
        match *stmt {
            Stmt::Picture { filter, from, .. } => self.picture(self.cell(offset + filter as usize), from.map(|from| self.cell(offset + from as usize))),
            Stmt::Snapshot { restore: false, .. } => self.snapshot(),
            Stmt::Snapshot { restore: true, .. } => self.restore(),
            _ => {}
        }
    }

    pub(super) fn picture_entered(&mut self) {
        if let Some(flag) = self.pictured.flag {
            self.values[flag] = None;
        }
    }

    fn taken(&self, flag: usize) -> Diagram<bool> {
        self.held(flag).map(|leaf| *leaf == Leaf::Num(NULL))
    }

    fn held(&self, cell: usize) -> Sym {
        self.resolved(cell as u32, &self.values[cell])
    }

    fn snapshot(&mut self) {
        let Some(flag) = self.pictured.flag else { return };
        let taken = self.taken(flag);
        for at in 0..self.pictured.saved.len() {
            let (slot, saved) = self.pictured.saved[at];
            let kept = taken.select(&self.held(saved), &self.held(slot));
            self.assign(saved, Some(kept));
        }
        self.assign(flag, Some(num(NULL)));
    }

    fn restore(&mut self) {
        let Some(flag) = self.pictured.flag else { return };
        let taken = self.taken(flag);
        if taken.is_never() {
            return;
        }
        for at in 0..self.pictured.saved.len() {
            let (slot, saved) = self.pictured.saved[at];
            let back = taken.select(&self.held(saved), &self.held(slot));
            self.assign(slot, Some(back));
        }
        for at in 0..self.pictured.pictures.len() {
            self.assign(self.pictured.pictures[at].1, None);
        }
    }

    fn picture(&mut self, filter: usize, from: Option<usize>) {
        self.snapshot();
        let bound = from.map_or_else(|| num(NULL), |from| self.held(from));
        let slots = self.program.index.names.len();
        for (stands, region) in self.held(filter).regions() {
            let Leaf::Num(n) = *stands else { continue };
            let Some(picture) = crate::standing(n).and_then(|at| self.pictured.picture(slots + at)) else { continue };
            let now = self.held(picture);
            self.assign(picture, Some(region.select(&bound, &now)));
        }
    }
}
