// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::resolve::Resolver;
use super::LoadSet;
use crate::document::Fate;
use crate::{statement, Context, Document, Kind, Nodes, SectionKind, Span};
use xxmi_expr::names::{Names, Referent, Variable};

/// The files a file's statements reach, by what they name there.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reached {
    /// Those declaring a list, shader, resource, pool or preset it names.
    pub sections: BTreeSet<u32>,
    /// Those declaring a global it names.
    pub globals: BTreeSet<u32>,
}

struct Reaching<'r, 'a, 's> {
    names: &'r Resolver<'a, 's>,
    reached: RefCell<Reached>,
}

impl Names for Reaching<'_, '_, '_> {
    fn variable(&self, name: &[u8]) -> Variable {
        if let Some(global) = self.names.global(name) {
            self.reached.borrow_mut().globals.insert(global.file);
        }
        self.names.variable(name)
    }

    fn section(&self, referent: Referent, name: &[u8]) -> bool {
        let Some(entry) = self.names.declaring(referent, name) else { return false };
        self.reached.borrow_mut().sections.extend(entry.parts.iter().map(|&(file, _)| file));
        true
    }

    fn namespace_globals(&self) -> Vec<String> {
        self.names.namespace_globals()
    }
}

impl LoadSet<'_> {
    /// What `file`'s statements reach, each name looked up as the loader looks it up: in the file's namespace first,
    /// then as written; `file` among them where it declares what it names.
    pub fn reaches(&self, file: u32) -> Reached {
        let names = self.resolver(file);
        let reaching = Reaching { names: &names, reached: RefCell::new(Reached::default()) };
        let document = &self.files()[file as usize].document;
        for (at, section) in document.sections().iter().enumerate() {
            if section.fate == Fate::Kept {
                statement::read(document, at as u32, &reaching);
            }
            if section.fate == Fate::Kept && section.kind == SectionKind::Key {
                tested(document, at as u32, &reaching);
            }
        }
        reaching.reached.into_inner()
    }
}

// A key tests its `condition`, and a cycle one for each of its values.
fn tested(document: &Document, key: u32, names: &dyn Names) {
    let context = Context { source: document.source(), names, locals: None };
    for (_, line) in document.body(key) {
        let Kind::Entry { key, value } = line.kind else { continue };
        if !document.text(key).eq_ignore_ascii_case(b"condition") {
            continue;
        }
        let mut from = value.from as usize;
        for one in document.text(value).split(|&byte| byte == b',') {
            let (start, end) = (one.iter().position(|b| !b.is_ascii_whitespace()), one.iter().rposition(|b| !b.is_ascii_whitespace()));
            if let (Some(start), Some(end)) = (start, end) {
                _ = xxmi_expr::parse(&context, Span::new(from + start, from + end + 1), &mut Nodes::default());
            }
            from += one.len() + 1;
        }
    }
}
