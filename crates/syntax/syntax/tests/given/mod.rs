// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(dead_code)]

use xxmi_syntax::statement::{self, List, Statement};
use xxmi_syntax::{Document, Kind, Names, Optimistic, Origin, Referent, SectionKind, Variable};

pub struct Declared {
    pub variables: &'static [&'static str],
    pub locked: &'static [&'static str],
    pub sections: &'static [(Referent, &'static str)],
}

impl Names for Declared {
    fn variable(&self, name: &[u8]) -> Variable {
        let matches = |list: &[&str]| list.iter().any(|v| v.as_bytes().eq_ignore_ascii_case(name));
        if matches(self.locked) {
            Variable::Locked
        } else if matches(self.variables) {
            Variable::Free
        } else {
            Variable::Missing
        }
    }

    fn section(&self, referent: Referent, name: &[u8]) -> bool {
        self.sections.iter().any(|(r, s)| *r == referent && s.as_bytes().eq_ignore_ascii_case(name))
    }
}

pub fn document(source: &str) -> Document<'_> {
    Document::parse(source.as_bytes(), Origin::Included)
}

pub fn kinds(source: &str) -> Vec<Kind> {
    document(source).lines().iter().map(|l| l.kind).collect()
}

pub fn list_with<'a>(document: &Document<'a>, names: &dyn Names) -> List {
    let section = document
        .sections()
        .iter()
        .position(|s| s.kind != SectionKind::Unknown && s.kind.is_command_list())
        .expect("a command list section");
    statement::read(document, section as u32, names)
}

pub fn statements(source: &str) -> Vec<Statement> {
    let document = document(source);
    list_with(&document, &Optimistic).lines.iter().map(|l| l.statement).collect()
}

pub fn statements_with(source: &str, names: &dyn Names) -> Vec<Statement> {
    let document = document(source);
    list_with(&document, names).lines.iter().map(|l| l.statement).collect()
}

pub fn recognised(source: &str) -> Vec<bool> {
    statements(source).iter().map(|s| *s != Statement::Unrecognised).collect()
}
