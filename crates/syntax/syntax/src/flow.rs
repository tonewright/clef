// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// One entry of a command list's blocks, flat and in file order, over indices into its lines.
///
/// An `If` is followed by its `then` entries, a `Split` where its `else` stood, then its `otherwise`
/// entries; the counts cover every entry nested inside. An `If` never closed has no entries of its
/// own, and what was written under it follows as its siblings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    Line(u32),
    If { head: u32, then: u32, otherwise: u32, end: Option<u32> },
    Split(u32),
    Else(u32),
}

#[derive(Clone, Copy)]
struct Open {
    at: usize,
    placeholder: Option<usize>,
    elseif: bool,
}

/// The loader's rewrite of a flat command list as `if`, `else` and `endif` arrive (CL `_ParseEndIfCommand`).
pub(crate) struct FlowBuilder {
    items: Vec<Flow>,
    open: Stack,
}

const INLINE: usize = 16;

/// The open `if`s, held inline while shallow so a list without deep nesting allocates nothing for them.
struct Stack {
    inline: [Open; INLINE],
    len: usize,
    deeper: Vec<Open>,
}

impl Stack {
    fn new() -> Self {
        Self { inline: [Open { at: 0, placeholder: None, elseif: false }; INLINE], len: 0, deeper: Vec::new() }
    }

    fn push(&mut self, open: Open) {
        if self.len < INLINE {
            self.inline[self.len] = open;
        } else {
            self.deeper.push(open);
        }
        self.len += 1;
    }

    fn pop(&mut self) -> Option<Open> {
        self.len = self.len.checked_sub(1)?;
        Some(if self.len < INLINE { self.inline[self.len] } else { self.deeper.pop()? })
    }

    fn last_mut(&mut self) -> Option<&mut Open> {
        match self.len {
            0 => None,
            len if len <= INLINE => Some(&mut self.inline[len - 1]),
            _ => self.deeper.last_mut(),
        }
    }
}

impl FlowBuilder {
    #[cfg(test)]
    pub(crate) fn with_capacity(lines: usize) -> Self {
        Self::reusing(Vec::new(), lines)
    }

    pub(crate) fn reusing(mut items: Vec<Flow>, lines: usize) -> Self {
        items.clear();
        items.reserve(lines);
        Self { items, open: Stack::new() }
    }

    pub(crate) fn statement(&mut self, index: u32) {
        self.items.push(Flow::Line(index));
    }

    fn push_open(&mut self, index: u32, elseif: bool) {
        self.open.push(Open { at: self.items.len(), placeholder: None, elseif });
        self.items.push(Flow::If { head: index, then: 0, otherwise: 0, end: None });
    }

    pub(crate) fn open(&mut self, index: u32) {
        self.push_open(index, false);
    }

    pub(crate) fn elseif(&mut self, index: u32) {
        self.otherwise(index);
        self.push_open(index, true);
    }

    pub(crate) fn otherwise(&mut self, index: u32) {
        if let Some(innermost) = self.open.last_mut() {
            innermost.placeholder.get_or_insert(self.items.len());
        }
        self.items.push(Flow::Else(index));
    }

    /// Close the nearest open `if`, and every `elif` chained to it; `false` where one is missing, as the loader warns.
    pub(crate) fn close(&mut self, index: u32) -> bool {
        loop {
            let Some(innermost) = self.open.pop() else { return false };
            let end = self.items.len();
            let (then, otherwise) = match innermost.placeholder {
                Some(split) => {
                    if let Flow::Else(line) = self.items[split] {
                        self.items[split] = Flow::Split(line);
                    }
                    (split - innermost.at - 1, end - split - 1)
                }
                None => (end - innermost.at - 1, 0),
            };
            if let Flow::If { head, .. } = self.items[innermost.at] {
                self.items[innermost.at] = Flow::If { head, then: then as u32, otherwise: otherwise as u32, end: Some(index) };
            }
            if !innermost.elseif {
                return true;
            }
        }
    }

    pub(crate) fn finish(self) -> Vec<Flow> {
        self.items
    }
}

#[cfg(test)]
mod tests {
    use super::{Flow, FlowBuilder};

    #[test]
    fn an_else_if_chain_nests_in_the_else_of_the_if_before_it() {
        let mut flow = FlowBuilder::with_capacity(8);
        flow.open(0);
        flow.statement(1);
        flow.elseif(2);
        flow.statement(3);
        flow.otherwise(4);
        flow.statement(5);
        assert!(flow.close(6));
        assert_eq!(
            flow.finish(),
            vec![
                Flow::If { head: 0, then: 1, otherwise: 4, end: Some(6) },
                Flow::Line(1),
                Flow::Split(2),
                Flow::If { head: 2, then: 1, otherwise: 1, end: Some(6) },
                Flow::Line(3),
                Flow::Split(4),
                Flow::Line(5),
            ]
        );
    }

    #[test]
    fn a_second_else_stays_inside_the_first_as_a_placeholder() {
        let mut flow = FlowBuilder::with_capacity(8);
        flow.open(0);
        flow.otherwise(1);
        flow.statement(2);
        flow.otherwise(3);
        flow.statement(4);
        assert!(flow.close(5));
        assert_eq!(
            flow.finish(),
            vec![Flow::If { head: 0, then: 0, otherwise: 3, end: Some(5) }, Flow::Split(1), Flow::Line(2), Flow::Else(3), Flow::Line(4)]
        );
    }

    #[test]
    fn an_endif_with_nothing_open_closes_nothing() {
        let mut flow = FlowBuilder::with_capacity(2);
        flow.statement(0);
        assert!(!flow.close(1));
    }

    #[test]
    fn an_if_never_closed_leaves_its_body_beside_it() {
        let mut flow = FlowBuilder::with_capacity(2);
        flow.open(0);
        flow.statement(1);
        assert_eq!(flow.finish(), vec![Flow::If { head: 0, then: 0, otherwise: 0, end: None }, Flow::Line(1)]);
    }

    #[test]
    fn ten_thousand_chained_elifs_close_without_recursion() {
        let mut flow = FlowBuilder::with_capacity(20_002);
        flow.open(0);
        for index in 1..=10_000 {
            flow.elseif(index);
        }
        assert!(flow.close(10_001));
    }
}
