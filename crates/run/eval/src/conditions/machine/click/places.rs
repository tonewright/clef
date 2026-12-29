// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The places of the cursor a click is read at: a first run with the cursor unknown reads each comparison of a hit
//! test as a sum of the cursor's axes and numbers, and where one turns is a cut of its axis.

use fx_hash::FxMap;

use xxmi_logic::{expr::{Expr, Node, Op, Value}, symbolic::{input, num, Leaf, Sym}, Compare, Diagram};
use super::super::Machine;
use super::super::weigh::BUDGET;
use super::{unknown, NAMES};
use xxmi_menu::Form;

// What a place is worked out from may be one number or another by the inputs: past this many each way, no place is.
const FORMS: usize = 16;

// An input's form only says which axes a test turns on, as a test needing an input holds it rather than cutting: never
// zero, so a cursor divided or scaled by one, as a menu's own zoom does, keeps its axis.
const STAND_IN: f64 = 1.0;

type Needs = (Vec<usize>, Vec<usize>);

impl Machine<'_> {
    pub(super) fn placed(&mut self, sections: &[(usize, bool)], keys: &[usize], within: usize, first: &FxMap<usize, f64>) -> bool {
        let program = self.program;
        loop {
            let (rest, had) = (self.values.clone(), self.state().placed.len());
            self.state().cuts = Default::default();
            self.aside.forms.clear();
            self.frame(sections);
            let hovered = self.values.clone();
            self.state().hover = false;
            self.frame(sections);
            for &k in keys {
                for at in 0..program.keys()[k].positions() {
                    self.values.clone_from(&hovered);
                    if let Some(condition) = xxmi_cycle::entry_at(&program.keys()[k].conditions, at).flatten() {
                        self.scan(condition);
                    }
                    self.press(within, k, at);
                    self.frame(sections);
                }
            }
            self.state().hover = true;
            self.values.clone_from(&rest);
            self.journal.clear();
            let new = self.state().placed[had..].to_vec();
            if new.is_empty() {
                break;
            }
            for cell in new {
                let at = first.get(&cell).copied().unwrap_or(0.0);
                self.values[cell] = Some(num(at));
                self.state().pins.insert(cell, at);
            }
        }
        debug_assert_eq!(self.memo.names().len(), self.values.len());
        let click = self.state();
        for (cuts, places) in click.cuts.iter_mut().zip(&mut click.places) {
            cuts.retain(|cut| cut.is_finite());
            cuts.sort_by(f64::total_cmp);
            cuts.dedup();
            *places = match (cuts.first(), cuts.last()) {
                (Some(first), Some(last)) => std::iter::once(first - 1.0).chain(cuts.windows(2).map(|pair| (pair[0] + pair[1]) / 2.0)).chain([last + 1.0]).collect(),
                _ => vec![-1.0],
            };
        }
        let [across, down] = [click.places[0].len(), click.places[1].len()];
        // A read costs a lookup a place in each value a click changes: a grid past the budget a value is held to costs
        // each of them more than building any one value may.
        if across * down > BUDGET {
            click.over = true;
        }
        if across * down == 1 || click.over {
            return false;
        }
        let places = click.places.clone();
        self.values.untrace();
        for axis in 0..2 {
            let cell = self.memo.name(NAMES[axis].to_string());
            self.fallback.push(input(cell));
            self.held.push(true);
            self.domains.push(Some((0..places[axis].len()).map(|place| place as f64).collect()));
            self.values.push(None);
            self.write_index.push(0);
            self.roles.push(super::super::joined::Role::Variable);
            self.resting.push(false);
        }
        self.state().ready = true;
        self.state().laps = None;
        true
    }

    pub(super) fn initial(&mut self) -> FxMap<usize, f64> {
        let (home, mut out) = (self.at, FxMap::default());
        let programs = self.beside.as_ref().map_or(home..home + 1, |beside| 0..beside.programs.len());
        for q in programs {
            if self.beside.as_ref().is_some_and(|beside| beside.cells[q].is_empty()) {
                continue;
            }
            self.at = q;
            let program = self.here();
            out.extend(program.starts().iter().map(|&(slot, number)| (self.cell(slot), number)));
        }
        self.at = home;
        out
    }

    pub(in super::super) fn pointed(&self, slot: usize) -> Option<Sym> {
        let click = self.click.as_deref()?;
        click.ready.then_some(())?;
        let &(_, axis, across) = click.axes.get(self.running())?.iter().find(|(atom, ..)| *atom == slot)?;
        if let Some(had) = click.points.borrow().get(&(axis, across.to_bits())) {
            return Some(had.clone());
        }
        let read = click.places[axis].iter().enumerate().rev().fold(None, |rest: Option<Sym>, (place, &at)| match rest {
            Some(rest) => Some(Diagram::compare(NAMES[axis], Compare::Eq, place as i32).select(&num(at * across), &rest)),
            None => Some(num(at * across)),
        })?;
        click.points.borrow_mut().insert((axis, across.to_bits()), read.clone());
        Some(read)
    }

    pub(in super::super) fn met(&mut self, condition: Expr, value: &Sym) {
        let at = self.running();
        let click = self.state();
        if !click.ready && click.tables.get(at).is_some_and(|table| table.hits.contains(&condition.0)) && unknown(value) {
            self.scan(condition);
        }
    }

    pub(in super::super) fn computed(&mut self, cell: usize, expr: Option<Expr>, value: &Sym) {
        let click = self.state();
        if !click.press && !click.placing.contains(&cell) && click.turned.iter().any(|(turned, _)| *turned == cell) {
            click.placing.push(cell);
        }
        if self.state().ready {
            return;
        }
        let form = expr.filter(|_| unknown(value)).and_then(|expr| {
            self.scan(expr);
            let mut needs = Needs::default();
            let forms = self.forms(expr, &mut needs);
            let form = forms.first().copied().filter(|form| forms.len() == 1 && (!needs.0.is_empty() || form.moves()))?;
            let mut rests = needs.0;
            rests.sort_unstable();
            rests.dedup();
            Some((form, rests))
        });
        match form {
            Some(form) => _ = self.aside.forms.insert(cell, form),
            None => _ = self.aside.forms.remove(&cell),
        }
    }

    fn scan(&mut self, expr: Expr) {
        let nodes = &self.here().nodes;
        match nodes[expr.0 as usize] {
            Node::Not(inner) | Node::Unary(_, inner) => self.scan(inner),
            Node::Binary(op, left, right) => {
                self.scan(left);
                self.scan(right);
                if !matches!(op, Op::Lt | Op::Le | Op::Gt | Op::Ge | Op::Eq | Op::Ne) {
                    return;
                }
                let mut needs = Needs::default();
                let (lefts, rights) = (self.forms(left, &mut needs), self.forms(right, &mut needs));
                let (needs, placing) = needs;
                let click = self.state();
                for (a, b) in lefts.iter().flat_map(|a| rights.iter().map(move |b| (a, b))) {
                    let Some((axis, at)) = a.cut(*b) else { continue };
                    match needs.is_empty() {
                        true => {
                            click.cuts[axis].push(at);
                            for cell in &placing {
                                if !click.placing.contains(cell) {
                                    click.placing.push(*cell);
                                }
                            }
                        }
                        false => click.hold(&needs),
                    }
                }
            }
            _ => {}
        }
    }

    fn forms(&self, expr: Expr, needs: &mut Needs) -> Vec<Form> {
        let nodes = &self.here().nodes;
        match nodes[expr.0 as usize] {
            Node::Num(n) => vec![Form::number(n)],
            Node::Atom(slot) if self.parameter(slot as usize).is_none() => {
                let Some(axes) = self.click.as_deref().and_then(|click| click.axes.get(self.running())) else { return Vec::new() };
                match axes.iter().find(|(atom, ..)| *atom == slot as usize) {
                    Some(&(_, axis, across)) => vec![Form::along(axis, across)],
                    None => match self.atoms().get(slot as usize) {
                        Some(Value::Num(n)) => vec![Form::number(*n)],
                        _ => Vec::new(),
                    },
                }
            }
            Node::Var(slot) | Node::Atom(slot) => {
                let read = self.parameter(slot as usize).filter(|_| matches!(nodes[expr.0 as usize], Node::Atom(_)));
                let cell = read.unwrap_or_else(|| self.cell(slot as usize));
                let click = self.click.as_deref().expect("a click being read");
                if click.turned.iter().any(|(turned, _)| *turned == cell) {
                    needs.1.push(cell);
                }
                if let Some((form, rests)) = self.aside.forms.get(&cell) {
                    needs.0.extend(rests);
                    return vec![*form];
                }
                let value = self.resolved(cell as u32, &self.values[cell]);
                let mut out: Vec<Form> = Vec::new();
                for leaf in value.leaves() {
                    match leaf {
                        Leaf::Num(n) => out.push(Form::number(*n)),
                        Leaf::Input(slot) | Leaf::Fractional(slot) => {
                            needs.0.push(*slot as usize);
                            out.push(Form::number(STAND_IN));
                        }
                        _ => {}
                    }
                }
                if !click.dragged.is_empty() && !out.is_empty() && out.len() <= FORMS && unknown(&value) {
                    let (names, region) = (self.memo.names(), value.map(|leaf| leaf.is_unknown() || matches!(leaf, Leaf::Sighted(_))));
                    let past = region.support();
                    needs.0.extend(click.dragged.iter().filter(|&&cell| past.iter().any(|name| names[cell].eq_ignore_ascii_case(name))));
                }
                out.truncate(if out.len() > FORMS { 0 } else { FORMS });
                out
            }
            Node::Unary(xxmi_logic::expr::Unary::Minus, inner) => self.forms(inner, needs).into_iter().map(|form| -form).collect(),
            Node::Binary(op, left, right) => {
                let (lefts, rights) = (self.forms(left, needs), self.forms(right, needs));
                if lefts.len() * rights.len() > FORMS {
                    return Vec::new();
                }
                lefts.iter().flat_map(|a| rights.iter().filter_map(move |b| a.with(op, *b))).collect()
            }
            _ => Vec::new(),
        }
    }
}
