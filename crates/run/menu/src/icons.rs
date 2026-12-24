// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use xxmi_syntax::SectionKind;

use xxmi_logic::expr::{self, Expr, Node, Op};
use xxmi_program::{Program, Source, Stmt};

/// A resource bound to a texture slot under one test or more, with the whole of what it is bound under.
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    /// The resource's section name without its kind, as the ini writes it.
    pub resource: String,
    /// The slot it is bound to, lowercased, as `ps-t100`.
    pub slot: String,
    /// Each variable a test it is bound under holds at one number: its name first, then each variable set from it
    /// alone, as `$current = $counter` sets one.
    pub equal: Vec<(Vec<String>, f64)>,
    /// Those of `equal` held in one test with another, as `$over == 1 && $pressed == 1` holds both.
    pub beside: Vec<(Vec<String>, f64)>,
    /// Each variable an arm passed over before its own tests at one number alone, named likewise: it is bound where
    /// that variable is not at that number.
    pub apart: Vec<(Vec<String>, f64)>,
    /// Every variable the tests it is bound under read, those of the arms passed over before its own included.
    pub reads: Vec<String>,
    /// Each variable of `equal` the program sets from one other alone, and nowhere else, where the rest of `equal`
    /// holds: its name, that other's and the number, as `$state = $skirt` under `$row == 3` makes `$state == 1` the
    /// skirt at 1 on row 3.
    pub stands: Vec<Stands>,
}

/// A state an icon is bound under that stands for a switch at a number.
#[derive(Debug, Clone, PartialEq)]
pub struct Stands {
    pub state: String,
    pub switch: String,
    pub at: f64,
}

impl Icon {
    /// Where it is bound among a list's rows: each variable of `equal` but `tested` with its number, by name.
    pub fn place(&self, tested: Option<&str>) -> Vec<(String, f64)> {
        let mut out: Vec<(String, f64)> = self.equal.iter().filter(|(names, _)| tested.is_none_or(|tested| !names[0].eq_ignore_ascii_case(tested))).map(|(names, at)| (names[0].to_ascii_lowercase(), *at)).collect();
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        out
    }

    /// Each row it is bound on: the place its state leaves and the switch that state stands for.
    pub fn rows(&self) -> impl Iterator<Item = (Vec<(String, f64)>, &str)> {
        self.stands.iter().map(|stands| (self.place(Some(&stands.state)), stands.switch.as_str())).filter(|(place, _)| !place.is_empty())
    }
}

type Tested = (Expr, bool);

struct Write {
    from: Option<usize>,
    number: bool,
    at: usize,
    held: Vec<(usize, f64)>,
}

/// Every resource `program` binds to a texture slot under a test, once a binding, with every test it is bound under:
/// never in a section the game's own draw runs, or one such a section runs, as a character's texture is.
pub fn icons(program: &Program) -> Vec<Icon> {
    Of(program).icons()
}

struct Of<'p>(&'p Program);

impl Of<'_> {
    fn icons(&self) -> Vec<Icon> {
        let mut found: Vec<(Vec<Tested>, String, String)> = Vec::new();
        let games = self.the_game_s();
        for section in self.0.sections.iter().zip(&games).filter(|(_, game_s)| !**game_s).map(|(section, _)| section) {
            self.bound(&section.body, &mut Vec::new(), &mut found);
        }
        let mut writes: BTreeMap<usize, Vec<Write>> = BTreeMap::new();
        for section in &self.0.sections {
            self.writes_under(&section.body, &mut Vec::new(), &mut writes);
        }
        let copies: Vec<(usize, usize)> = writes.iter().flat_map(|(to, each)| each.iter().filter_map(|w| Some((*to, w.from?)))).collect();
        let named = |slot: usize| self.0.index.names[slot].clone();
        let set_from = |counter: usize| std::iter::once(counter).chain(copies.iter().filter(move |(_, from)| *from == counter).map(|(to, _)| *to)).map(named).collect();
        found
            .into_iter()
            .map(|(tests, slot, resource)| {
                let (mut held, mut beside, mut apart) = (Vec::new(), Vec::new(), Vec::new());
                for (test, _) in tests.iter().filter(|(_, holds)| *holds) {
                    let from = held.len();
                    self.equal(*test, &mut held);
                    if held.len() > from + 1 {
                        beside.extend_from_slice(&held[from..]);
                    }
                }
                tests.iter().filter(|(test, holds)| !holds && matches!(self.0.nodes[test.0 as usize], Node::Binary(Op::Eq, ..))).for_each(|(test, _)| self.equal(*test, &mut apart));
                let set = |terms: Vec<(usize, f64)>| -> Vec<(Vec<String>, f64)> { terms.into_iter().map(|(slot, value)| (set_from(slot), value)).collect() };
                let stands = held.iter().filter_map(|&(slot, at)| Some(Stands { state: named(slot), switch: named(copied_from(&writes, slot, &held)?), at })).collect();
                let (mut slots, mut atoms) = (Vec::new(), Vec::new());
                tests.iter().for_each(|(test, _)| expr::reads(&self.0.nodes, *test, &mut slots, &mut atoms));
                slots.sort_unstable();
                slots.dedup();
                Icon { resource, slot, equal: set(held), beside: set(beside), apart: set(apart), reads: slots.into_iter().map(named).collect(), stands }
            })
            .collect()
    }

    fn the_game_s(&self) -> Vec<bool> {
        fn runs(body: &[Stmt], out: &mut Vec<usize>) {
            for stmt in body {
                match stmt {
                    Stmt::If(arms) => arms.iter().for_each(|(_, inner)| runs(inner, out)),
                    Stmt::Run { to: Some(to), .. } => out.push(*to),
                    _ => {}
                }
            }
        }
        let mut games: Vec<bool> = self.0.sections.iter().map(|section| section.kind.is_override()).collect();
        let mut left: Vec<usize> = (0..games.len()).filter(|&at| games[at]).collect();
        let mut to = Vec::new();
        while let Some(at) = left.pop() {
            runs(&self.0.sections[at].body, &mut to);
            for next in to.drain(..) {
                if !games[next] {
                    games[next] = true;
                    left.push(next);
                }
            }
        }
        games
    }

    fn bound(&self, body: &[Stmt], tests: &mut Vec<Tested>, out: &mut Vec<(Vec<Tested>, String, String)>) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    let (from, mut passed) = (tests.len(), Vec::new());
                    for (test, inner) in arms {
                        tests.extend(passed.iter().map(|&test| (test, false)));
                        tests.extend(test.map(|test| (test, true)));
                        self.bound(inner, tests, out);
                        tests.truncate(from);
                        passed.extend(*test);
                    }
                }
                Stmt::Bind { to, from: Source::Binding(from), .. } if !tests.is_empty() => {
                    let (slot, resource) = (&self.0.index.bindings[*to as usize], &self.0.index.bindings[*from as usize]);
                    let texture = matches!(xxmi_syntax::slot(slot), Some((xxmi_syntax::Register::Texture(_), Some(_))));
                    let (kind, name) = SectionKind::split(self.0.index.spelled(resource));
                    if texture && kind == SectionKind::Resource && !name.is_empty() {
                        out.push((tests.clone(), slot.clone(), name.to_string()));
                    }
                }
                _ => {}
            }
        }
    }

    fn writes_under(&self, body: &[Stmt], held: &mut Vec<(usize, f64)>, out: &mut BTreeMap<usize, Vec<Write>>) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    for (test, inner) in arms {
                        let from = held.len();
                        test.iter().for_each(|test| self.equal(*test, held));
                        self.writes_under(inner, held, out);
                        held.truncate(from);
                    }
                }
                Stmt::Set { slot, value, .. } => {
                    let from = value.and_then(|value| value.variable(&self.0.nodes)).filter(|from| from != slot);
                    let number = value.is_some_and(|value| value.number(&self.0.nodes).is_some());
                    let at = out.values().map(Vec::len).sum();
                    out.entry(*slot).or_default().push(Write { from, number, at, held: held.clone() });
                }
                _ => {}
            }
        }
    }

    fn equal(&self, test: Expr, out: &mut Vec<(usize, f64)>) {
        match self.0.nodes[test.0 as usize] {
            Node::Binary(Op::And, left, right) => {
                self.equal(left, out);
                self.equal(right, out);
            }
            Node::Binary(Op::Eq, left, right) => {
                let one = |a: Expr, b: Expr| Some((a.variable(&self.0.nodes)?, b.number(&self.0.nodes)?));
                out.extend(one(left, right).or_else(|| one(right, left)));
            }
            _ => {}
        }
    }
}

fn copied_from(writes: &BTreeMap<usize, Vec<Write>>, slot: usize, held: &[(usize, f64)]) -> Option<usize> {
    let writes = writes.get(&slot)?;
    let within = |inner: &[(usize, f64)], outer: &[(usize, f64)]| inner.iter().all(|term| outer.contains(term));
    let elsewhere = |w: &Write| w.held.iter().any(|&(at, n)| held.iter().any(|&(had, m)| had == at && m != n));
    let copies: Vec<&Write> = writes.iter().filter(|w| w.from.is_some() && !w.held.is_empty() && within(&w.held, held)).collect();
    let from = copies.first()?.from;
    let reset = |w: &Write| w.number && copies.iter().all(|copy| w.at < copy.at && w.held.len() < copy.held.len() && within(&w.held, &copy.held));
    writes.iter().all(|w| w.from == from && within(&w.held, held) || elsewhere(w) || reset(w)).then_some(from?)
}
