// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::{FxMap, FxSet};
use xxmi_logic::expr::{reads, Expr};
use xxmi_program::{held_of, parameter_of, same_of, Program, Reach, Side, Source, Stmt};

/// What the lines of a load set read and write that the run of one of its inis may not know.
#[derive(Debug, Clone, Default)]
pub struct Unsure {
    cells: FxSet<usize>,
    checked: FxSet<usize>,
    read: FxMap<(usize, u32), Vec<usize>>,
    tests: FxMap<(usize, u32), Test>,
}

/// A test that reads what a run may not know, with what its arms and those after it may do.
#[derive(Debug, Clone, Default)]
pub(crate) struct Test {
    pub(crate) reads: Vec<usize>,
    /// The cells they write themselves, in order; `None` where they run a list or a check's sections, which may write any.
    pub(crate) writes: Option<Vec<usize>>,
    pub(crate) enters: Vec<Entered>,
}

/// A draw a line is, by its program and statement, or the section it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Entered {
    Draw(usize, usize),
    Section(usize, usize),
}

pub(crate) fn entered(reach: &[Reach], q: usize, stmt: &Stmt) -> Option<Entered> {
    match stmt {
        Stmt::Line { id, draws: true, .. } => Some(Entered::Draw(q, *id)),
        Stmt::Run { to, id, .. } => to.map(|to| (q, to)).or_else(|| reach[q].runs.get(id).copied()).map(|(program, at)| Entered::Section(program, at)),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Cell(usize),
    Section(usize, usize),
    Arm(usize),
}

struct Lines<'a> {
    programs: &'a [&'a Program],
    reach: &'a [Reach],
    home: usize,
    place: &'a dyn Fn(usize, usize) -> Option<usize>,
    /// What each holds the value or the running of, and whether a check that runs the reader's own sections tells it.
    follow: FxMap<Node, Vec<(Node, bool)>>,
    arms: usize,
    /// The ini parameters a line of any of the inis writes, by the name a line reads one by.
    parameters: FxMap<&'a str, usize>,
}

impl Unsure {
    /// What a run of `home` may not know. `place` numbers each program's variables and then its bindings among the load
    /// set's, `None` for one the run holds nothing of.
    pub fn of(programs: &[&Program], reach: &[Reach], home: usize, place: &dyn Fn(usize, usize) -> Option<usize>) -> Self {
        let named = |q: usize| programs[q].index.names.iter().enumerate().filter_map(move |(slot, name)| Some((parameter_of(name)?, place(q, slot)?)));
        let parameters = (0..programs.len()).flat_map(named).collect();
        let mut lines = Lines { programs, reach, home, place, follow: FxMap::default(), arms: 0, parameters };
        for (q, program) in programs.iter().enumerate() {
            for (at, section) in program.sections.iter().enumerate() {
                lines.body(q, &section.body, Node::Section(q, at));
            }
        }
        let theirs = |q: usize| programs[q].overrides().map(move |(at, _)| (Node::Section(q, at), false));
        let others = (0..programs.len()).filter(|&q| q != home).flat_map(theirs).collect();
        let runnable = |q: usize| programs[q].checks.runnable().iter().map(move |&at| (q, at));
        let checked = (0..programs.len()).flat_map(runnable).filter(|&at| !lines.draws(at)).map(|(q, at)| (Node::Section(q, at), q == home)).collect();
        let checked = lines.followed(checked);
        let mut cells = lines.followed(others);
        cells.extend(&checked);
        let mut out = Self { cells, checked, ..Self::default() };
        if !out.cells.is_empty() {
            for (q, program) in programs.iter().enumerate() {
                program.sections.iter().for_each(|section| Stmt::each(&section.body, &mut |stmt| out.find(&lines, q, stmt)));
            }
        }
        out
    }

    pub(crate) fn holds(&self, cell: usize) -> bool {
        self.cells.contains(&cell)
    }

    pub(crate) fn read(&self, program: usize, expr: Expr) -> &[usize] {
        self.read.get(&(program, expr.0)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn checked(&self, cell: usize) -> bool {
        self.checked.contains(&cell)
    }

    pub(crate) fn test(&self, program: usize, test: Expr) -> Option<&Test> {
        self.tests.get(&(program, test.0))
    }

    fn find(&mut self, lines: &Lines<'_>, q: usize, stmt: &Stmt) {
        let mut unsure = |expr: Expr| {
            let cells: Vec<usize> = lines.reads(q, expr).into_iter().filter(|cell| self.cells.contains(cell)).collect();
            if !cells.is_empty() {
                self.read.insert((q, expr.0), cells.clone());
            }
            cells
        };
        match stmt {
            Stmt::Set { value: Some(value), .. } => _ = unsure(*value),
            Stmt::If(arms) => {
                let tests: Vec<(u32, Vec<usize>)> = arms.iter().filter_map(|(test, _)| Some((test.as_ref()?.0, unsure((*test)?)))).filter(|(_, reads)| !reads.is_empty()).collect();
                if tests.is_empty() {
                    return;
                }
                let does = lines.does(q, arms);
                for (test, reads) in tests {
                    let met = self.tests.entry((q, test)).or_insert_with(|| Test { writes: Some(Vec::new()), ..Test::default() });
                    met.reads = reads;
                    met.enters.extend(&does.enters);
                    met.writes = met.writes.take().zip(does.writes.as_ref()).map(|(mut had, writes)| {
                        had.extend(writes);
                        had.sort_unstable();
                        had
                    });
                }
            }
            _ => {}
        }
    }
}

impl Lines<'_> {
    fn variable(&self, q: usize, slot: usize) -> Option<usize> {
        (self.place)(q, slot)
    }

    fn binding(&self, q: usize, at: usize) -> Option<usize> {
        let index = &self.programs[q].index;
        xxmi_syntax::slot(&index.bindings[at]).is_none().then(|| (self.place)(q, index.names.len() + at)).flatten()
    }

    fn reads(&self, q: usize, expr: Expr) -> Vec<usize> {
        let (program, mut slots, mut atoms) = (self.programs[q], Vec::new(), Vec::new());
        reads(&program.nodes, expr, &mut slots, &mut atoms);
        let side = |side: Side| match side {
            Side::Variable(slot) => self.variable(q, slot),
            Side::Binding(at) => self.binding(q, at),
        };
        let mut out: Vec<usize> = slots.iter().filter_map(|&slot| self.variable(q, slot)).collect();
        for atom in atoms {
            let name = &program.index.atoms[atom];
            out.extend(self.parameters.get(name.as_str()));
            let alone = program.index.resources.get(atom).copied().flatten().map(|(at, _)| at as usize);
            out.extend(alone.or_else(|| held_of(name)).and_then(|at| self.binding(q, at)));
            out.extend(same_of(name).into_iter().flat_map(|(left, right)| [side(left), side(right)]).flatten());
        }
        out
    }

    fn written(&self, q: usize, stmt: &Stmt) -> Option<usize> {
        match stmt {
            Stmt::Set { slot, .. } => self.variable(q, *slot),
            Stmt::Bind { to, .. } => self.binding(q, *to as usize),
            _ => None,
        }
    }

    fn ran(&self, q: usize, stmt: &Stmt) -> Option<(usize, usize)> {
        entered(self.reach, q, stmt).and_then(|at| if let Entered::Section(program, at) = at { Some((program, at)) } else { None })
    }

    fn body(&mut self, q: usize, body: &[Stmt], under: Node) {
        for stmt in body {
            if let Some(cell) = self.written(q, stmt).map(Node::Cell) {
                let from = match stmt {
                    Stmt::Set { value: Some(value), .. } => self.reads(q, *value),
                    Stmt::Bind { from: Source::Binding(at), .. } => self.binding(q, *at as usize).into_iter().collect(),
                    _ => Vec::new(),
                };
                let told = matches!(stmt, Stmt::Set { slot, .. } if q == self.home && self.programs[q].checks.decides(*slot));
                from.into_iter().for_each(|from| self.to(Node::Cell(from), cell, false));
                self.to(under, cell, told);
            }
            if let Some((program, at)) = self.ran(q, stmt) {
                self.to(under, Node::Section(program, at), false);
            }
            let Stmt::If(arms) = stmt else { continue };
            let mut before = under;
            for (test, body) in arms {
                self.arms += 1;
                let arm = Node::Arm(self.arms);
                self.to(before, arm, false);
                for cell in test.map(|test| self.reads(q, test)).unwrap_or_default() {
                    self.to(Node::Cell(cell), arm, false);
                }
                self.body(q, body, arm);
                before = arm;
            }
        }
    }

    fn to(&mut self, from: Node, to: Node, told: bool) {
        self.follow.entry(from).or_default().push((to, told));
    }

    fn followed(&self, mut left: Vec<(Node, bool)>) -> FxSet<usize> {
        let mut seen = FxSet::default();
        while let Some((node, tells)) = left.pop() {
            if seen.insert((node, tells)) {
                let next = self.follow.get(&node).into_iter().flatten().filter(|(_, told)| !(tells && *told));
                left.extend(next.map(|&(next, _)| (next, tells && !matches!(next, Node::Cell(_)))));
            }
        }
        seen.into_iter().filter_map(|(node, _)| if let Node::Cell(cell) = node { Some(cell) } else { None }).collect()
    }

    fn does(&self, q: usize, arms: &[(Option<Expr>, Vec<Stmt>)]) -> Test {
        let (mut writes, mut runs, mut enters) = (Vec::new(), false, Vec::new());
        for (_, body) in arms {
            Stmt::each(body, &mut |stmt| {
                writes.extend(self.written(q, stmt));
                runs |= matches!(stmt, Stmt::Run { .. } | Stmt::Check { .. });
                enters.extend(entered(self.reach, q, stmt));
            });
        }
        Test { reads: Vec::new(), writes: (!runs).then_some(writes), enters }
    }

    // A section that draws, in another ini's list too, is matched by the buffer of the draw it stands in for, not by a
    // texture.
    fn draws(&self, from: (usize, usize)) -> bool {
        let (mut left, mut seen, mut draws) = (vec![from], FxSet::default(), false);
        while let Some((q, at)) = left.pop().filter(|_| !draws) {
            if seen.insert((q, at)) {
                Stmt::each(&self.programs[q].sections[at].body, &mut |stmt| {
                    draws |= matches!(stmt, Stmt::Line { draws: true, .. });
                    left.extend(self.ran(q, stmt));
                });
            }
        }
        draws
    }
}
