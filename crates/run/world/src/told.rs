// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Worlds ready made: one that knows nothing, one a function answers for, and a table of the parts.

use xxmi_facts::Seen;

use crate::{Question, Reply, World};

/// A world nothing is known of.
#[derive(Debug, Default, Clone, Copy)]
pub struct Silent;

/// A world this function answers for.
pub struct Replying<F>(pub F);

impl World for Silent {
    fn reply(&self, _: &Question) -> Reply {
        Reply::Unknown
    }
}

impl<F: Fn(&Question) -> Reply + Sync> World for Replying<F> {
    fn reply(&self, question: &Question) -> Reply {
        (self.0)(question)
    }
}

impl World for Seen {
    fn reply(&self, question: &Question) -> Reply {
        let told = match *question {
            Question::Texture { part, register } => Some(Reply::Texture(self.texture(part, register))),
            Question::Binds { part, register } => Some(Reply::Is(self.texture(part, register).binds)),
            Question::Bytes { part, register } => self.size(part, register).map(Reply::Number),
            Question::Target { part, register } => self.target(part, register).map(Reply::Number),
            Question::Tagged { part, register, hash } => self.tagged(part, register, hash).map(Reply::Is),
            Question::Looks => self.looks().told().map(|(variable, values)| Reply::Looks(variable.to_string(), values.to_vec())),
            Question::LookBinds { part, register } => self.looks().bound(part, register).map(|by_look| Reply::Bound(by_look.to_vec())),
            Question::Distances { part, register, dhash } => self.looks().distances(part, register, dhash).map(Reply::Distances),
            Question::Holds { .. } | Question::Weighs { .. } | Question::Loses { .. } | Question::Laid { .. } => None,
        };
        told.unwrap_or(Reply::Unknown)
    }
}
