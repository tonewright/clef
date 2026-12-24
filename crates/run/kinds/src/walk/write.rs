// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A write: what a variable, a local or a drive is set to, and under what.

use xxmi_logic::expr::{self, Expr, Node, Op};

use super::super::{Class, Drive, OVERRIDE};
use super::within::Take;
use super::{held, numbers, Local, Stack, Target, Walk};

impl Walk<'_> {
    /// What a local now stands for, written under `guards` of its own section.
    pub(super) fn local(&mut self, slot: usize, value: Option<Expr>, guards: &[u32], cursor: bool) {
        let (mut slots, mut atoms) = (std::mem::take(&mut self.slots), std::mem::take(&mut self.atoms));
        slots.clear();
        atoms.clear();
        let mut local = self.locals.remove(&slot).unwrap_or_default();
        if let Some(value) = value {
            expr::reads(&self.program.nodes, value, &mut slots, &mut atoms);
            let mut literals = Vec::new();
            numbers(&self.program.nodes, value, &mut literals);
            local.fraction |= literals.iter().any(|n| n.fract() != 0.0);
        }
        local.cursor |= cursor
            || self.cursor_locals.contains(&slot)
            || atoms.iter().any(|&a| self.cursor[a])
            || guards.iter().any(|&g| self.facts[g as usize].from_cursor);
        for &read in &slots {
            match (self.map[read], self.locals.get(&read)) {
                (u32::MAX, Some(inner)) => {
                    local.from.extend(&inner.from);
                    local.guards.extend(&inner.guards);
                    local.cursor |= inner.cursor;
                    local.fraction |= inner.fraction;
                }
                (u32::MAX, None) => {}
                (id, _) => {
                    local.from.push(id);
                    local.cursor |= self.facts[id as usize].from_cursor;
                }
            }
        }
        local.guards.extend(guards);
        for list in [&mut local.from, &mut local.guards] {
            if list.len() > 32 {
                list.sort_unstable();
                list.dedup();
            }
        }
        self.locals.insert(slot, local);
        (self.slots, self.atoms) = (slots, atoms);
    }

    pub(super) fn set(&mut self, slot: usize, value: Option<Expr>, classes: u8, stack: &Stack) {
        let drive = match self.targets[slot] {
            Target::Nothing => None,
            Target::Local => {
                let own: Vec<u32> = match stack.blind.is_empty() {
                    true => stack.guards[stack.called..].to_vec(),
                    false => stack.guards.iter().enumerate().skip(stack.called).filter(|(at, _)| !stack.blinded(*at, slot)).map(|(_, guard)| *guard).collect(),
                };
                self.local(slot, value, &own, stack.cursor);
                return;
            }
            Target::ShapeKeyId => {
                let id = value.and_then(|v| held::number(self.program, v, self.map, self.held, &self.unknown));
                self.shapekey = id.filter(|n| *n >= 0.0 && n.fract() == 0.0).map(|n| n as u32);
                None
            }
            Target::Drives(None) => self.shapekey.map(Drive::ShapeKey),
            Target::Drives(Some(Drive::Shader)) => Some(self.own[self.here].iter().find(|(param, _)| *param == slot).map_or(Drive::Shader, |&(_, key)| Drive::OwnKey(key))),
            Target::Drives(drive) => drive,
        };
        if let (Some(drive), Some(value)) = (drive, value) {
            let (mut slots, mut atoms) = (std::mem::take(&mut self.slots), std::mem::take(&mut self.atoms));
            slots.clear();
            atoms.clear();
            expr::reads(&self.program.nodes, value, &mut slots, &mut atoms);
            let mut ids = Vec::new();
            self.ids_of(&slots, &mut ids);
            // A guard over a write of a variable only says when that value is sent again, which a menu does every
            // frame it is open; the variable is what decides the weight. A guard chooses only a value spelled here.
            let guards_choose = ids.is_empty();
            for id in ids {
                let facts = &mut self.facts[id as usize];
                if !facts.drives.contains(&drive) {
                    facts.drives.push(drive);
                }
            }
            // A caller's guard chooses only where every caller has it: a list the menu runs again, and loading runs
            // too, is not the menu's choice. A key's condition says when it can be pressed, never what it writes.
            let chooses = |at: usize, guard: u32| guards_choose && (at >= stack.called || stack.every.contains(&guard));
            for (at, &guard) in stack.guards.iter().enumerate() {
                if !chooses(at, guard) {
                    continue;
                }
                let facts = &mut self.facts[guard as usize];
                if !facts.chooses.contains(&drive) {
                    facts.chooses.push(drive);
                }
            }
            (self.slots, self.atoms) = (slots, atoms);
        }
        let Some(id) = self.id(slot) else { return };
        let read = value.and_then(|v| v.variable(&self.program.nodes));
        let source = read.and_then(|s| self.id(s));
        if let Some((from, read)) = source.zip(read) {
            self.facts[id as usize].takes.push(Take::new(from, (self.at, self.program), read, &stack.within));
        }
        match source.filter(|_| self.pushed(slot)) {
            Some(from) => self.facts[id as usize].copies.push(from),
            None if classes != Class::Constants as u8 => self.facts[id as usize].written = true,
            None => {}
        }
        let nodes = &self.program.nodes;
        let (mut reads, mut atoms) = (std::mem::take(&mut self.slots), std::mem::take(&mut self.atoms));
        reads.clear();
        atoms.clear();
        if let Some(value) = value {
            expr::reads(nodes, value, &mut reads, &mut atoms);
        }
        let through_locals = |pick: fn(&Local) -> bool| reads.iter().filter_map(|s| self.locals.get(s)).any(pick);
        let cursor = stack.cursor || atoms.iter().any(|&a| self.cursor[a]) || through_locals(|l| l.cursor);
        let local_fraction = through_locals(|l| l.fraction);
        let mut reads_ids: Vec<u32> = Vec::new();
        self.ids_of(&reads, &mut reads_ids);
        // What a step adds is what its value is computed from, and not the guards a local in it was set under.
        let mut sources: Vec<u32> = Vec::new();
        if reads_ids.contains(&id) {
            for &slot in &reads {
                match self.map[slot] {
                    u32::MAX => sources.extend(self.locals.get(&slot).into_iter().flat_map(|local| &local.from)),
                    read => sources.push(read),
                }
            }
        }
        (self.slots, self.atoms) = (reads, atoms);
        let reads = reads_ids;
        let constant = value.and_then(|v| v.number(nodes));
        let own = reads.contains(&id);
        let (flips, fractional, operands) = match value.map(|v| nodes[v.0 as usize]) {
            Some(Node::Binary(Op::Sub, l, r)) if l.number(nodes) == Some(1.0) && r.variable(nodes) == Some(slot) => (true, false, Vec::new()),
            _ if own => {
                let mut literals = Vec::new();
                numbers(nodes, value.unwrap(), &mut literals);
                let fractional = local_fraction || literals.iter().any(|n| n.fract() != 0.0);
                (false, fractional, sources.into_iter().filter(|&r| r != id).collect())
            }
            _ => (false, false, Vec::new()),
        };
        let counts = own && !flips && !fractional && operands.is_empty();
        for &read in &reads {
            self.facts[read as usize].read = true;
        }
        let alone = |clock: usize| self.atoms.iter().all(|&a| a == clock) && self.slots.iter().all(|&s| self.map[s] != u32::MAX);
        let frame = |v: Expr| self.clock.is_some_and(|clock| alone(clock) && expr::comes_round(nodes, v, clock));
        let clocked = classes == Class::Present as u8 && stack.within.is_empty() && stack.guards.is_empty() && value.is_some_and(frame);
        let facts = &mut self.facts[id as usize];
        facts.clocked |= clocked;
        facts.unclocked |= !clocked && classes != Class::Constants as u8;
        facts.assigned = true;
        facts.classes |= classes;
        facts.unlooked |= classes & OVERRIDE != 0 && !stack.looked;
        facts.under_cursor |= cursor;
        facts.computed |= constant.is_none();
        // Once per block, not once per write: an exporter's toggle list is fifty
        // writes under one guard.
        if facts.epoch != stack.epoch {
            facts.epoch = stack.epoch;
            match stack.blind.is_empty() {
                true => facts.guards.extend(&stack.guards),
                false => facts.guards.extend(stack.guards.iter().enumerate().filter(|(at, _)| !stack.blinded(*at, slot)).map(|(_, guard)| *guard)),
            }
        }
        facts.reads.extend(reads.iter().filter(|&&r| r != id));
        facts.flips |= flips;
        facts.counts |= counts;
        facts.derived |= constant.is_none() && !counts;
        facts.fractional_step |= fractional;
        facts.step_operands.extend(operands);
        if let Some(n) = constant {
            facts.constants.push(n);
            if classes != Class::Constants as u8 {
                facts.played.push(n);
            }
            if stack.compared.contains(&id) {
                facts.clamps.push(n);
            }
        }
    }
}
