// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `checktextureoverride` run at one identity of the game's texture, pinned as an input is:
//! none pinned is a texture no section names.

use xxmi_bound::game_slot;
use xxmi_program::{identity, DEPTH};
use xxmi_logic::expr::Value;

use super::{Machine, Phase};

impl Machine<'_> {
    pub(super) fn check(&mut self, target: u32, phase: Phase, depth: usize) {
        if self.checking > 0 || depth >= DEPTH || self.at != self.home {
            return;
        }
        let (p, program) = (self.at, self.programs[self.at]);
        let cell = self.cells[p][target as usize];
        let Value::Num(held) = self.bound.get(cell).copied().flatten().unwrap_or(self.unbound[cell]) else { return };
        let Some(&at) = game_slot(held).and_then(|cell| self.own[p].get(&cell)) else { return };
        let binding = &program.index.bindings[at as usize];
        let pinned = self.identities[p].get(&identity(binding)).copied().unwrap_or(0);
        let Some((_, sections)) = program.checks.admitted(program, self.entry).into_iter().find(|(of, _)| *of == pinned) else { return };
        self.checking += 1;
        for at in sections {
            self.this = (program.checks.draws_this(at) && xxmi_syntax::pixel_texture(binding).is_some()).then_some(cell);
            self.part(at, phase, depth + 1);
            self.this = None;
        }
        self.checking -= 1;
    }

    pub(super) fn target_of(&self, to: u32) -> Option<usize> {
        let program = self.programs[self.at];
        if program.index.this == Some(to) {
            return self.this;
        }
        let here = self.checking == 0 || program.index.bindings.get(to as usize).is_some_and(|name| program.own_resource(name));
        here.then(|| self.cells[self.at][to as usize])
    }
}
