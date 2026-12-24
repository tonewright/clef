// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// What the files loaded together declare, asked while a line is parsed.
///
/// Names arrive as written; an implementation folds case and tries the file's namespace first.
pub trait Names {
    fn variable(&self, name: &[u8]) -> Variable;
    fn section(&self, referent: Referent, name: &[u8]) -> bool;

    /// The globals any file of the reading file's namespace declares, by name without `$` or namespace, lowercased:
    /// a `$name` written there is one of them before it is the name as written.
    fn namespace_globals(&self) -> Vec<String> {
        Vec::new()
    }
}

/// A global variable as the loader finds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variable {
    Missing,
    Free,
    Locked,
}

/// The kinds of section a statement can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Referent {
    Resource,
    Pool,
    CommandList,
    CustomShader,
    Preset,
    Filter,
}

/// Every name exists: the reading of one file with nothing else loaded beside it.
#[derive(Debug, Default, Clone, Copy)]
pub struct Optimistic;

impl Names for Optimistic {
    fn variable(&self, name: &[u8]) -> Variable {
        let token = name.len() >= 2 && name[0] == b'$' && crate::scan::variable_end(name, 1) == name.len();
        if token {
            Variable::Free
        } else {
            Variable::Missing
        }
    }

    fn section(&self, _referent: Referent, _name: &[u8]) -> bool {
        true
    }
}

/// The local variables in scope while a command list is read, innermost last.
#[derive(Debug, Clone)]
pub struct Scopes {
    locals: Vec<(usize, Box<[u8]>)>,
    depth: usize,
}

impl Default for Scopes {
    fn default() -> Self {
        Self { locals: Vec::new(), depth: 1 }
    }
}

impl Scopes {
    /// No local declared, inside the list's own scope.
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a local of this name, in any case, is in scope.
    pub fn contains(&self, name: &[u8]) -> bool {
        self.locals.iter().any(|(_, local)| local.eq_ignore_ascii_case(name))
    }

    /// Declare a local in the innermost scope.
    pub fn declare(&mut self, name: &[u8]) {
        if self.depth > 0 {
            self.locals.push((self.depth, name.into()));
        }
    }

    /// Open a scope, as an `if` does.
    pub fn open(&mut self) {
        self.depth += 1;
    }

    /// Forget the innermost scope's locals, as an `else` does.
    pub fn clear_innermost(&mut self) {
        let depth = self.depth;
        self.locals.retain(|(level, _)| *level != depth);
    }

    /// Close the innermost scope, as an `endif` does.
    pub fn close(&mut self) {
        self.clear_innermost();
        self.depth = self.depth.saturating_sub(1);
    }

    /// How many scopes are open, the list's own included.
    pub fn depth(&self) -> usize {
        self.depth
    }
}
