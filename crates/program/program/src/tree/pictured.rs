// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_syntax::statement::{Phase, Statement};
use xxmi_syntax::Span;

use super::Lower;
use crate::pictures::{pictured, SNAPSHOT};
use crate::{Source, Stmt};

impl Lower<'_, '_> {
    pub(super) fn pictured(&mut self, at: u32) -> Option<Stmt> {
        let line = self.list.lines[at as usize];
        let post = line.phase == Phase::Post;
        match line.statement {
            Statement::Picture { filter, source, .. } => {
                let filter = self.filter(filter);
                self.namer.binding(SNAPSHOT);
                let from = source.map(|source| self.namer.binding(self.text(source)));
                Some(Stmt::Picture { filter, from, post })
            }
            Statement::CopyFilter { destination, source } => {
                let to = self.filter(destination);
                let from = source.map_or(Source::Own, |source| Source::Binding(self.filter(source)));
                Some(Stmt::Bind { to, from, unless_null: false, post })
            }
            Statement::SnapshotTextures | Statement::RestoreTextures => {
                self.namer.binding(SNAPSHOT);
                Some(Stmt::Snapshot { restore: line.statement == Statement::RestoreTextures, post })
            }
            _ => None,
        }
    }

    fn filter(&mut self, name: Span) -> u32 {
        let at = self.namer.binding(self.text(name));
        let spelled = pictured(&self.namer.binding_names[at as usize]);
        self.namer.binding(&spelled);
        at
    }
}
