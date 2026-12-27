// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! One program walked in the context of what runs each section: every fact a variable's kind is decided from.

use fx_hash::{FxMap, FxSet};
use xxmi_program::{is_local, is_parameter, Program, Stmt, ToggleKind};
use xxmi_host::Host;
use xxmi_framework_table::Writes;
use xxmi_logic::expr::{self, Expr, Node, Op, Value};
use xxmi_syntax::SectionKind;

use super::{Class, Context, Drive, Facts};

mod alike;
pub(super) mod clicks;
pub(super) mod held;
pub(super) mod within;

/// What writing a name does with the value written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Nothing,
    /// A section's `local`, which stands for what it was computed from.
    Local,
    ShapeKeyId,
    Drives(Option<Drive>),
}

fn target(name: &str, host: &dyn Host) -> Target {
    if is_local(name) {
        return Target::Local;
    }
    match host.writes(name) {
        Some(Writes::ShapeKeyId) => Target::ShapeKeyId,
        Some(Writes::ShapeKeyValue) => Target::Drives(None),
        Some(Writes::MeshScale) => Target::Drives(Some(Drive::MeshScale)),
        Some(Writes::Lane(n)) => Target::Drives(Some(Drive::OwnKey(n))),
        None if is_parameter(name) => Target::Drives(Some(Drive::Shader)),
        None => Target::Nothing,
    }
}

fn is_cursor(atom: &str) -> bool {
    atom.starts_with("cursor") || atom.starts_with("mouse")
}

pub(super) struct Walk<'a> {
    at: usize,
    program: &'a Program,
    map: &'a [u32],
    pressed: &'a [usize],
    facts: &'a mut Vec<Facts>,
    /// By atom: whether it is the cursor.
    cursor: Vec<bool>,
    clock: Option<usize>,
    looked: bool,
    /// By slot: what writing it does with the value.
    targets: Vec<Target>,
    /// By section: the ini params only it weighs a key of the mod's own pass by, each with the key.
    own: Vec<Vec<(usize, u32)>>,
    here: usize,
    slots: Vec<usize>,
    atoms: Vec<usize>,
    epochs: u32,
    /// The `shapekey_id` last set to a number, or to what comes to one over `held`, which a `shapekey_value` after it
    /// moves.
    shapekey: Option<u32>,
    /// By variable, the number it holds for good.
    held: &'a [Option<f64>],
    /// By atom: nothing known of it.
    unknown: Vec<Value>,
    /// By a local's slot, the variables it was computed from and the guards it was set under: reading it reads them.
    locals: FxMap<usize, Local>,
    /// The locals computed from the cursor anywhere in the file, from the pre-pass that runs before `locals` is filled.
    cursor_locals: FxSet<usize>,
}

#[derive(Default)]
struct Local {
    from: Vec<u32>,
    /// Only the section's own: a caller's guards are on the stack of every write that reads it already.
    guards: Vec<u32>,
    /// Computed from the cursor, or set under a test of it.
    cursor: bool,
    /// Holds a number no integer step takes.
    fraction: bool,
}

impl<'a> Walk<'a> {
    /// A walk of `program`, its names mapped to the mod's variables by `map`, those holding one number for good at `held`.
    pub(super) fn new(
        (at, program): (usize, &'a Program),
        (map, pressed, held): (&'a [u32], &'a [usize], &'a [Option<f64>]),
        cursor_locals: FxSet<usize>,
        facts: &'a mut Vec<Facts>,
        epochs: u32,
        host: &dyn Host,
    ) -> Self {
        let params: Vec<(usize, &String)> = program.index.names.iter().enumerate().filter(|(_, name)| is_parameter(name)).collect();
        let own = |section: &str| params.iter().filter_map(|&(slot, name)| Some((slot, host.weighs(section, name)?))).collect();
        Walk {
            at,
            program,
            map,
            pressed,
            facts,
            cursor: program.index.atoms.iter().map(|a| is_cursor(a)).collect(),
            clock: program.index.atoms.iter().position(|a| a == "time"),
            looked: program.looks_tested().is_some(),
            targets: program.index.names.iter().map(|name| target(name, host)).collect(),
            own: program.sections.iter().map(|section| own(&section.name)).collect(),
            here: 0,
            slots: Vec::new(),
            atoms: Vec::new(),
            epochs,
            shapekey: None,
            held,
            unknown: vec![Value::Unknown; program.index.atoms.len()],
            locals: FxMap::default(),
            cursor_locals,
        }
    }

    fn id(&self, slot: usize) -> Option<u32> {
        Some(self.map[slot]).filter(|&id| id != u32::MAX)
    }

    fn pushed(&self, slot: usize) -> bool {
        xxmi_syntax::namespace::foreign(&self.program.index.names[slot], self.program.namespace().into_iter())
    }

    /// Every fact the program states, and the epoch the next program's blocks start from.
    pub(super) fn run(mut self) -> u32 {
        let program = self.program;
        let mut contexts = vec![Context::default(); program.sections.len()];
        for (at, section) in program.sections.iter().enumerate() {
            let class = match section.kind {
                SectionKind::Constants => Class::Constants,
                SectionKind::Present => Class::Present,
                SectionKind::ShaderOverride | SectionKind::ShaderRegex => {
                    contexts[at].classes |= if section.shows { 0 } else { Class::Watcher as u8 };
                    Class::Unshaped
                }
                SectionKind::TextureOverride => {
                    match (section.geometry, section.shaped, section.shows) {
                        (true, true, _) => Class::Geometry,
                        (true, false, _) => Class::Unshaped,
                        (false, _, true) => Class::Texture,
                        (false, _, false) => Class::Watcher,
                    }
                }
                _ => continue,
            };
            contexts[at].classes |= class as u8;
            contexts[at].every = Some(Vec::new());
            contexts[at].unlooked = true;
        }
        for key in program.keys() {
            let glides = key.lists.iter().filter(|_| key.glides).map(|(slot, _)| *slot);
            for id in key.unread.iter().copied().chain(glides).filter_map(|slot| self.id(slot)).collect::<Vec<_>>() {
                self.facts[id as usize].open = true;
            }
            let (mut guards, mut cursor) = (Vec::new(), false);
            for &condition in key.conditions.iter().flatten() {
                self.condition(condition, &mut guards, &mut Vec::new(), &mut cursor);
            }
            for &to in key.runs.iter().flatten() {
                merge(
                    &mut contexts[to],
                    &Context { classes: Class::Key as u8, guards: guards.clone(), cursor, every: Some(Vec::new()), unlooked: true },
                );
            }
            for (slot, values) in &key.lists {
                if let Some(id) = self.id(*slot) {
                    let facts = &mut self.facts[id as usize];
                    // One value on a key that is not held is a reset button, and a
                    // reset does not make a slider a key.
                    if values.len() > 1 || key.kind == ToggleKind::Hold {
                        facts.key_values.extend(values);
                    } else {
                        facts.constants.extend(values);
                    }
                    facts.classes |= Class::Key as u8;
                    facts.assigned = true;
                }
            }
        }
        for &to in self.pressed {
            merge(&mut contexts[to], &Context { classes: Class::Key as u8, every: Some(Vec::new()), unlooked: true, ..Context::default() });
        }

        let mut calls: Vec<Vec<(usize, Context)>> = vec![Vec::new(); program.sections.len()];
        for (at, section) in program.sections.iter().enumerate() {
            self.calls(&section.body, &mut Context { unlooked: true, ..Context::default() }, &mut calls[at]);
        }
        self.locals.clear();
        let mut pending: Vec<usize> = (0..contexts.len()).filter(|&at| contexts[at].classes != 0).collect();
        while let Some(from) = pending.pop() {
            for (to, local) in &calls[from] {
                let mut reaching = contexts[from].clone();
                reaching.guards.extend(&local.guards);
                if let Some(every) = &mut reaching.every {
                    for &guard in &local.guards {
                        if !every.contains(&guard) {
                            every.push(guard);
                        }
                    }
                }
                reaching.cursor |= local.cursor;
                reaching.unlooked &= local.unlooked;
                if merge(&mut contexts[*to], &reaching) {
                    pending.push(*to);
                }
            }
        }

        for (at, section) in program.sections.iter().enumerate() {
            let context = &contexts[at];
            if context.classes == 0 {
                let mut unseen = Vec::new();
                xxmi_program::written(&section.body, &mut |slot| unseen.extend(self.id(slot)));
                unseen.into_iter().for_each(|id| self.facts[id as usize].open = true);
                continue;
            }
            self.epochs += 1;
            self.here = at;
            self.shapekey = None;
            let mut stack = Stack {
                guards: context.guards.clone(),
                compared: Vec::new(),
                cursor: context.cursor,
                looked: !context.unlooked,
                epoch: self.epochs,
                called: context.guards.len(),
                every: context.every.clone().unwrap_or_default(),
                blind: Vec::new(),
                within: Vec::new(),
            };
            self.body(&section.body, context.classes, &mut stack);
        }
        for slot in 0..program.index.names.len() {
            if let Some(id) = self.id(slot) {
                self.facts[id as usize].checked |= program.checks.decides(slot);
                self.facts[id as usize].unchecked |= program.checks.elsewhere(slot);
            }
        }
        if let Some(at) = program.section("constants") {
            for stmt in &program.sections[at].body {
                if let Stmt::Set { slot, value: Some(value), .. } = stmt {
                    if let (Some(id), Some(n)) = (self.id(*slot), value.number(&program.nodes)) {
                        self.facts[id as usize].default.get_or_insert(n);
                    }
                }
            }
        }
        self.epochs
    }

    fn calls(&mut self, body: &[Stmt], local: &mut Context, out: &mut Vec<(usize, Context)>) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    let depth = local.guards.len();
                    let (cursor, unlooked) = (local.cursor, local.unlooked);
                    for (condition, inner) in arms {
                        if let Some(condition) = condition {
                            local.unlooked &= !self.condition(*condition, &mut local.guards, &mut Vec::new(), &mut local.cursor);
                        }
                        self.calls(inner, local, out);
                    }
                    local.guards.truncate(depth);
                    (local.cursor, local.unlooked) = (cursor, unlooked);
                }
                Stmt::Run { to: Some(to), .. } => out.push((*to, local.clone())),
                Stmt::Set { slot, value, .. } if self.targets[*slot] == Target::Local => {
                    self.local(*slot, *value, &local.guards, local.cursor);
                }
                _ => {}
            }
        }
    }

    fn body(&mut self, body: &'a [Stmt], classes: u8, stack: &mut Stack<'a>) {
        for stmt in body {
            match stmt {
                Stmt::If(arms) => {
                    let (guards, compared, cursor, looked) = (stack.guards.len(), stack.compared.len(), stack.cursor, stack.looked);
                    let mut slots = std::mem::take(&mut self.slots);
                    let alike = alike::written_alike(&self.program.nodes, arms, &mut slots);
                    self.slots = slots;
                    let blinds = !alike.is_empty();
                    if blinds {
                        stack.blind.push(Blind { guards: guards..guards, slots: alike });
                    }
                    for (condition, inner) in arms {
                        self.epochs += 1;
                        stack.epoch = self.epochs;
                        let within = stack.within.len();
                        if let Some(condition) = condition {
                            stack.within.push(within::Arm::new(*condition, inner));
                            let mut compared = Vec::new();
                            let before = stack.guards.len();
                            stack.looked |= self.condition(*condition, &mut stack.guards, &mut compared, &mut stack.cursor);
                            for &guard in &stack.guards[before..] {
                                self.facts[guard as usize].read = true;
                            }
                            for (id, n) in compared {
                                self.facts[id as usize].compared.push(n);
                                stack.compared.push(id);
                            }
                        }
                        if let Some(blind) = stack.blind.last_mut().filter(|_| blinds) {
                            blind.guards.end = stack.guards.len();
                        }
                        self.body(inner, classes, stack);
                        stack.within.truncate(within);
                    }
                    if blinds {
                        stack.blind.pop();
                    }
                    stack.guards.truncate(guards);
                    stack.compared.truncate(compared);
                    (stack.cursor, stack.looked) = (cursor, looked);
                    self.epochs += 1;
                    stack.epoch = self.epochs;
                }
                Stmt::Set { slot, value, post, .. } => {
                    let number = value.is_some_and(|v| v.number(&self.program.nodes).is_some());
                    if let Some(id) = self.id(*slot).filter(|_| *post && number && classes & Class::Present as u8 != 0) {
                        self.facts[id as usize].cleared = true;
                    }
                    self.set(*slot, *value, classes, stack)
                }
                Stmt::Line { shows: true, .. } => self.shows(stack),
                _ => {}
            }
        }
    }

    fn shows(&mut self, stack: &Stack) {
        for &guard in &stack.guards {
            self.facts[guard as usize].shows_under = true;
        }
    }

    /// The variables `slots` read, a local standing for what it was computed from.
    fn ids_of(&self, slots: &[usize], out: &mut Vec<u32>) {
        for &slot in slots {
            match self.map[slot] {
                u32::MAX if !self.locals.is_empty() => {
                    if let Some(local) = self.locals.get(&slot) {
                        out.extend(&local.from);
                        out.extend(&local.guards);
                    }
                }
                u32::MAX => {}
                id => out.push(id),
            }
        }
    }
    /// Every variable a condition reads onto `guards`, every one it compares
    /// against a number onto `compared`, and whether it asks about the cursor;
    /// whether the game's looks answer it apart.
    fn condition(&mut self, condition: Expr, guards: &mut Vec<u32>, compared: &mut Vec<(u32, f64)>, cursor: &mut bool) -> bool {
        let nodes = &self.program.nodes;
        let (mut slots, mut atoms) = (std::mem::take(&mut self.slots), std::mem::take(&mut self.atoms));
        slots.clear();
        atoms.clear();
        expr::reads(nodes, condition, &mut slots, &mut atoms);
        self.ids_of(&slots, guards);
        let looked = self.looked && self.program.told_by_look(condition);
        *cursor |= atoms.iter().any(|&a| self.cursor[a]) || slots.iter().filter_map(|s| self.locals.get(s)).any(|l| l.cursor);
        let mut pairs = Vec::new();
        comparisons(nodes, condition, &mut pairs);
        compared.extend(pairs.into_iter().filter_map(|(slot, n)| Some((self.id(slot)?, n))));
        (self.slots, self.atoms) = (slots, atoms);
        looked
    }
}

struct Stack<'a> {
    guards: Vec<u32>,
    /// How many of `guards` came from what runs the section, and those of them on every path that does.
    called: usize,
    every: Vec<u32>,
    compared: Vec<u32>,
    cursor: bool,
    looked: bool,
    /// Which block the guards are for; bumped whenever they change.
    epoch: u32,
    blind: Vec<Blind>,
    within: Vec<within::Arm<'a>>,
}

struct Blind {
    guards: std::ops::Range<usize>,
    slots: Vec<usize>,
}

impl Stack<'_> {
    fn blinded(&self, at: usize, slot: usize) -> bool {
        self.blind.iter().any(|blind| blind.guards.contains(&at) && blind.slots.contains(&slot))
    }
}

fn merge(into: &mut Context, from: &Context) -> bool {
    let every = |c: &Context| c.every.as_ref().map(Vec::len);
    let before = (into.classes, into.guards.len(), into.cursor, into.unlooked, every(into));
    into.classes |= from.classes;
    into.cursor |= from.cursor;
    into.unlooked |= from.unlooked;
    match (&mut into.every, &from.every) {
        (None, Some(theirs)) => into.every = Some(theirs.clone()),
        (Some(mine), Some(theirs)) => mine.retain(|g| theirs.contains(g)),
        _ => {}
    }
    for &guard in &from.guards {
        if into.guards.len() < 64 && !into.guards.contains(&guard) {
            into.guards.push(guard);
        }
    }
    before != (into.classes, into.guards.len(), into.cursor, into.unlooked, every(into))
}

fn numbers(nodes: &[Node], expr: Expr, out: &mut Vec<f64>) {
    match nodes[expr.0 as usize] {
        Node::Num(n) => out.push(n),
        Node::Var(_) | Node::Atom(_) => {}
        Node::Not(inner) | Node::Neg(inner) | Node::Unary(_, inner) => numbers(nodes, inner, out),
        Node::Binary(_, l, r) => {
            numbers(nodes, l, out);
            numbers(nodes, r, out);
        }
    }
}

/// Every `$x op number` and `number op $x` in a condition.
fn comparisons(nodes: &[Node], expr: Expr, out: &mut Vec<(usize, f64)>) {
    if let Node::Binary(op, l, r) = nodes[expr.0 as usize] {
        match op {
            Op::Eq | Op::Ne | Op::Lt | Op::Le | Op::Gt | Op::Ge => {
                if let (Some(slot), Some(n)) = (l.variable(nodes), r.number(nodes)) {
                    out.push((slot, n));
                } else if let (Some(n), Some(slot)) = (l.number(nodes), r.variable(nodes)) {
                    out.push((slot, n));
                }
            }
            _ => {
                comparisons(nodes, l, out);
                comparisons(nodes, r, out);
            }
        }
    }
}

mod write;
