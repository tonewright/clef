// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the cursor reaches, settled over every ini of a mod before any is walked: the variables computed from it, the
//! switches a click sets, and each program's clicks for a run that reads a menu's buttons.

use fx_hash::{FxMap, FxSet};
use xxmi_program::{is_local, Program, Reach, Stmt};
use xxmi_menu::Clicks;
use xxmi_logic::expr::{self, Expr};

use super::super::Facts;
use super::is_cursor;

mod table;

const CURSOR: u8 = 1;
const HIT: u8 = 2;
const BOTH: u8 = 3;
const NUMBER: u8 = 4;

/// Marks `from_cursor`, `hit` and `clicked` on `facts`; returns, by program, the locals computed from the cursor and
/// what of it is a click's.
pub(in super::super) fn mark(programs: &[&Program], reach: &[Reach], maps: &[Vec<u32>], facts: &mut [Facts]) -> (Vec<FxSet<usize>>, Vec<Clicks>) {
    let mut locals = vec![FxSet::default(); programs.len()];
    let mut found: Vec<Option<table::Found>> = Vec::with_capacity(programs.len());
    let cursors: Vec<Vec<bool>> = programs.iter().map(|p| p.index.atoms.iter().map(|a| is_cursor(a)).collect()).collect();
    if !cursors.iter().flatten().any(|&c| c) {
        return (locals, vec![Clicks::default(); programs.len()]);
    }
    let (mut first, mut shared) = (vec![usize::MAX; facts.len()], vec![false; facts.len()]);
    for (at, map) in maps.iter().enumerate() {
        for &id in map.iter().filter(|&&id| id != u32::MAX) {
            match first[id as usize] {
                usize::MAX => first[id as usize] = at,
                other => shared[id as usize] |= other != at,
            }
        }
    }
    let mut read: Vec<bool> = cursors.iter().zip(maps).map(|(cursor, map)| cursor.contains(&true) || map.iter().any(|&id| id != u32::MAX && shared[id as usize])).collect();
    let mut spread = true;
    while std::mem::take(&mut spread) {
        for (at, to) in reach.iter().enumerate().flat_map(|(at, reach)| reach.reached().map(move |to| (at, to))) {
            spread |= read[at] != read[to];
            (read[at], read[to]) = (read[at] || read[to], read[at] || read[to]);
        }
    }
    let mut graph = Graph::new(facts);
    let entries: Vec<Vec<(u32, u32)>> = programs.iter().zip(&read).map(|(program, &read)| program.sections.iter().filter(|_| read).map(|_| (graph.node(), graph.node())).collect()).collect();
    let framed = framed(programs, reach);
    let mut local_nodes = Vec::new();
    for (at, ((program, map), cursor)) in programs.iter().zip(maps).zip(&cursors).enumerate() {
        if !read[at] {
            local_nodes.push(FxMap::default());
            found.push(None);
            continue;
        }
        let mut ini = Ini { graph: &mut graph, at, program, reach: &reach[at], map, cursor, entries: &entries, framed: &framed, locals: FxMap::default(), slots: Vec::new(), atoms: Vec::new(), section: usize::MAX, found: table::Found::default() };
        ini.build();
        local_nodes.push(ini.locals);
        found.push(Some(ini.found));
    }
    graph.settle();
    for (id, facts) in facts.iter_mut().enumerate() {
        facts.from_cursor = graph.state[id] & CURSOR != 0;
    }
    for &(under, id) in &graph.sets {
        facts[id as usize].clicked |= graph.state[under as usize] & HIT != 0;
    }
    let steps: Vec<_> = graph.steps.iter().filter(|(under, _)| graph.state[*under as usize] & HIT == 0).map(|(_, step)| step).collect();
    loop {
        let mut changed = false;
        for (id, by) in &steps {
            if !facts[*id as usize].clicked && by.iter().all(|&r| facts[r as usize].clicked) {
                facts[*id as usize].clicked = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (locals, nodes) in locals.iter_mut().zip(local_nodes) {
        locals.extend(nodes.into_iter().filter(|&(_, node)| graph.state[node as usize] != 0).map(|(slot, _)| slot));
    }
    let (mut waited, mut dragged): (FxSet<u32>, FxSet<u32>) = Default::default();
    let mut told: Vec<Option<table::Told>> = found.iter().zip(programs).map(|(found, program)| Some(found.as_ref()?.told(&graph, facts, program.sections.len()))).collect();
    table::through(&found, &mut told);
    let mut clicks = Vec::with_capacity(programs.len());
    for (at, one) in found.iter().enumerate() {
        clicks.push(one.as_ref().map(|found| found.clicks(&graph, &told, at)).unwrap_or_default());
    }
    for told in told.iter().flatten() {
        waited.extend(&told.waited);
        dragged.extend(&told.dragged);
    }
    for ((clicks, cursor), map) in clicks.iter_mut().zip(&cursors).zip(maps) {
        clicks.atoms = (0..cursor.len()).filter(|&atom| cursor[atom]).collect();
        let among = |set: &FxSet<u32>| (0..map.len()).filter(|&slot| map[slot] != u32::MAX && set.contains(&map[slot])).collect();
        (clicks.waits, clicks.drags) = (among(&waited), among(&dragged));
    }
    (locals, clicks)
}

fn framed(programs: &[&Program], reach: &[Reach]) -> FxSet<(usize, usize)> {
    let mut out = FxSet::default();
    let mut open: Vec<(usize, usize)> = programs.iter().enumerate().filter_map(|(q, program)| Some((q, program.section("present")?))).collect();
    while let Some((q, at)) = open.pop() {
        for stmt in &programs[q].sections[at].body {
            let Stmt::Run { to, id, .. } = stmt else { continue };
            open.extend(reach[q].run(q, *to, *id).filter(|&run| out.insert(run)));
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Act {
    Or(u32),
    Click(u32),
    Var(u32, Measured),
    Local(u32, Measured),
}

type Measured = ((u32, u32), bool);

struct Rule {
    reads: (u32, u32),
    within: u32,
    direct: bool,
    act: Act,
}

struct Graph {
    state: Vec<u8>,
    persist: Vec<bool>,
    none: u32,
    rules: Vec<Rule>,
    pool: Vec<u32>,
    sets: Vec<(u32, u32)>,
    steps: Vec<(u32, (u32, Vec<u32>))>,
}

impl Graph {
    fn new(facts: &[Facts]) -> Self {
        let (state, persist) = (vec![0; facts.len()], facts.iter().map(|f| f.persist).collect());
        let (rules, pool, sets, steps) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut graph = Graph { state, persist, none: 0, rules, pool, sets, steps };
        graph.none = graph.node();
        graph
    }

    fn node(&mut self) -> u32 {
        self.state.push(0);
        self.state.len() as u32 - 1
    }

    fn reads<'r>(&'r self, rule: &'r Rule) -> impl Iterator<Item = u32> + 'r {
        std::iter::once(rule.within).chain(self.pool[rule.reads.0 as usize..rule.reads.1 as usize].iter().copied())
    }

    fn numbered(&self, ((from, to), counted): Measured) -> bool {
        counted || self.pool[from as usize..to as usize].iter().any(|&node| self.state[node as usize] & NUMBER != 0)
    }

    fn settle(&mut self) {
        let mut starts = vec![0u32; self.state.len() + 1];
        for rule in &self.rules {
            for node in self.reads(rule) {
                starts[node as usize + 1] += 1;
            }
        }
        for at in 1..starts.len() {
            starts[at] += starts[at - 1];
        }
        let mut readers = vec![0u32; starts[self.state.len()] as usize];
        let mut fill = starts.clone();
        for (at, rule) in self.rules.iter().enumerate() {
            for node in self.reads(rule) {
                readers[fill[node as usize] as usize] = at as u32;
                fill[node as usize] += 1;
            }
        }
        let mut queued: Vec<bool> = self.rules.iter().map(|rule| rule.direct).collect();
        let mut queue: Vec<u32> = (0..self.rules.len() as u32).rev().filter(|&at| queued[at as usize]).collect();
        while let Some(at) = queue.pop() {
            queued[at as usize] = false;
            let rule = &self.rules[at as usize];
            let bits = if rule.direct { BOTH } else { self.reads(rule).fold(0, |bits, n| bits | self.state[n as usize]) & BOTH };
            let number = |measured: Measured| if self.numbered(measured) { NUMBER } else { 0 };
            let (node, gained) = match rule.act {
                Act::Or(node) => (node, bits),
                Act::Click(node) => (node, bits & HIT),
                // A click's test is worked out from where the cursor is through no saved choice, though a copy of one
                // is from the cursor too.
                Act::Var(id, measured) => (id, if self.persist[id as usize] { bits & CURSOR } else { bits } | number(measured)),
                Act::Local(node, measured) => (node, if bits == 0 { 0 } else { BOTH } | number(measured)),
            };
            let now = self.state[node as usize] | gained;
            if now != self.state[node as usize] {
                self.state[node as usize] = now;
                for &reader in &readers[starts[node as usize] as usize..starts[node as usize + 1] as usize] {
                    if !queued[reader as usize] {
                        queued[reader as usize] = true;
                        queue.push(reader);
                    }
                }
            }
        }
    }
}

struct Ini<'a, 'g> {
    graph: &'g mut Graph,
    at: usize,
    program: &'a Program,
    reach: &'a Reach,
    map: &'a [u32],
    cursor: &'a [bool],
    entries: &'a [Vec<(u32, u32)>],
    framed: &'a FxSet<(usize, usize)>,
    locals: FxMap<usize, u32>,
    slots: Vec<usize>,
    atoms: Vec<usize>,
    section: usize,
    found: table::Found,
}

impl Ini<'_, '_> {
    fn build(&mut self) {
        let program = self.program;
        for (k, key) in program.keys().iter().enumerate() {
            let start = self.graph.pool.len() as u32;
            let mut direct = false;
            for &condition in key.conditions.iter().flatten() {
                let (reads, own) = self.reads(Some(condition));
                self.found.tests.push((condition.0, reads, own, usize::MAX));
                direct |= own;
            }
            let reads = (start, self.graph.pool.len() as u32);
            let (pressed, none) = (self.graph.node(), self.graph.none);
            let sets = key.lists.iter().filter_map(|(slot, values)| Some((self.id(*slot)?, values))).flat_map(|(id, values)| values.iter().map(move |value| (id, value.to_bits()))).collect();
            let runs: Vec<(usize, usize)> = (0..key.positions()).filter_map(|at| self.reach.key(self.at, (k, key), at)).collect();
            self.rule(reads, none, direct, Act::Click(pressed));
            for &(q, to) in &runs {
                if self.idle((q, to)) {
                    continue;
                }
                self.rule(reads, none, direct, Act::Or(self.entries[q][to].0));
                self.rule(reads, none, direct, Act::Click(self.entries[q][to].1));
            }
            self.found.keys.push(table::Key { pressed, runs, sets });
            for &(slot, _) in &key.lists {
                if let Some(id) = self.id(slot) {
                    self.graph.sets.push((pressed, id));
                }
            }
        }
        for (at, section) in program.sections.iter().enumerate() {
            let (under, clicked) = self.entries[self.at][at];
            self.section = at;
            self.body(&section.body, under, clicked);
        }
    }

    // What a list another ini runs every frame works out, a frame works out again, so a click that runs it too is not
    // followed there. A value such a list keeps from what the click left is missed.
    fn idle(&self, (q, to): (usize, usize)) -> bool {
        q != self.at && self.framed.contains(&(q, to))
    }

    fn rule(&mut self, reads: (u32, u32), within: u32, direct: bool, act: Act) {
        self.graph.rules.push(Rule { reads, within, direct, act });
    }

    fn id(&self, slot: usize) -> Option<u32> {
        Some(self.map[slot]).filter(|&id| id != u32::MAX)
    }

    fn local(&mut self, slot: usize) -> u32 {
        match self.locals.get(&slot) {
            Some(&node) => node,
            None => {
                let node = self.graph.node();
                self.locals.insert(slot, node);
                node
            }
        }
    }

    fn reads(&mut self, expr: Option<Expr>) -> ((u32, u32), bool) {
        self.read(expr, expr::reads)
    }

    fn measures(&mut self, value: Option<Expr>) -> Measured {
        self.read(value, expr::measures)
    }

    fn read(&mut self, expr: Option<Expr>, walk: fn(&[expr::Node], Expr, &mut Vec<usize>, &mut Vec<usize>)) -> ((u32, u32), bool) {
        let start = self.graph.pool.len() as u32;
        let Some(expr) = expr else { return ((start, start), false) };
        let (mut slots, mut atoms) = (std::mem::take(&mut self.slots), std::mem::take(&mut self.atoms));
        slots.clear();
        atoms.clear();
        walk(&self.program.nodes, expr, &mut slots, &mut atoms);
        for &slot in &slots {
            let node = self.id(slot).unwrap_or_else(|| self.local(slot));
            self.graph.pool.push(node);
        }
        let direct = atoms.iter().any(|&a| self.cursor[a]);
        (self.slots, self.atoms) = (slots, atoms);
        ((start, self.graph.pool.len() as u32), direct)
    }

    fn body(&mut self, body: &[Stmt], under: u32, clicked: u32) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    let mut clicked = clicked;
                    for (condition, inner) in arms {
                        let Some(condition) = *condition else {
                            self.body(inner, under, clicked);
                            continue;
                        };
                        let (arm, here) = (self.graph.node(), self.graph.node());
                        let (reads, direct) = self.reads(Some(condition));
                        self.found.tests.push((condition.0, reads, direct, self.section));
                        self.rule(reads, under, direct, Act::Or(arm));
                        self.rule(reads, clicked, direct, Act::Click(here));
                        clicked = here;
                        self.body(inner, arm, clicked);
                    }
                }
                Stmt::Set { slot, value, id: at, .. } => {
                    let (reads, direct) = self.reads(*value);
                    let measured = self.measures(*value);
                    self.found.reads.push((reads, direct, self.section));
                    let Some(id) = self.id(*slot) else {
                        if is_local(&self.program.index.names[*slot]) {
                            let node = self.local(*slot);
                            self.rule(reads, under, direct, Act::Local(node, measured));
                        }
                        continue;
                    };
                    self.rule(reads, under, direct, Act::Var(id, measured));
                    self.graph.sets.push((clicked, id));
                    self.found.writes.push((clicked, *at, self.section, id, measured));
                    if let Some(number) = value.and_then(|v| v.number(&self.program.nodes)) {
                        self.found.said.push((clicked, id, number.to_bits()));
                    }
                    if let Some(step) = value.and_then(|v| self.step(id, v)) {
                        self.found.steps.push((self.graph.steps.len(), *at));
                        self.graph.steps.push((clicked, step));
                    }
                }
                Stmt::Run { to, id, .. } => {
                    let Some((q, to)) = self.reach.run(self.at, *to, *id) else { continue };
                    let (reads, entry) = (self.reads(None).0, self.entries[q][to]);
                    self.found.runs.push((self.section, (q, to)));
                    if self.idle((q, to)) {
                        continue;
                    }
                    self.rule(reads, under, false, Act::Or(entry.0));
                    self.rule(reads, clicked, false, Act::Click(entry.1));
                }
                _ => {}
            }
        }
    }

    fn step(&mut self, own: u32, value: Expr) -> Option<(u32, Vec<u32>)> {
        self.slots.clear();
        self.atoms.clear();
        expr::measures(&self.program.nodes, value, &mut self.slots, &mut self.atoms);
        if !self.atoms.is_empty() || !self.slots.iter().any(|&s| self.id(s) == Some(own)) {
            return None;
        }
        let by: Vec<u32> = self.slots.iter().map(|&s| self.id(s)).filter(|&r| r != Some(own)).collect::<Option<_>>()?;
        (!by.is_empty()).then_some((own, by))
    }
}
