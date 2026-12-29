// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::{Compare, Diagram};
use xxmi_program::{held_of, identity, same_of, Side};

use xxmi_logic::symbolic::{lost, unknown, Leaf, Sym};
use super::super::{cell_of, game_slot, is_game, slot_of, standing};
use super::Machine;
use xxmi_bound::NULL;

impl Machine<'_> {
    pub(super) fn same(&self, atom: usize) -> Option<Sym> {
        let program = self.here();
        let (left, right) = same_of(program.index.atoms.get(atom)?)?;
        let offset = program.index.names.len();
        let cell = |side: Side| match side {
            Side::Binding(at) => self.cell(offset + at),
            Side::Variable(slot) => self.cell(slot),
        };
        let held = |side: Side| self.resolved(cell(side) as u32, &self.values[cell(side)]);
        let swapping = |game: f64, own: f64| -> Option<Sym> {
            let (own, slot) = (standing(own)?, game_slot(game)?);
            let swaps = program.checks.swapping(own, slot)?;
            if swaps.is_empty() {
                return (!program.checks.rebound(own)).then(|| truth(false));
            }
            if cell_of(game).is_some() || !self.home() {
                return Some(truth(true));
            }
            let name = identity(&program.index.bindings[slot]);
            let is = swaps.iter().fold(Diagram::never(), |all, &(_, k)| all.or(&Diagram::compare(&name, Compare::Eq, k as i32)));
            Some(is.map(|is| Leaf::Num(f64::from(u8::from(*is)))))
        };
        let captured = |copy: f64| cell_of(copy).and_then(|cell| self.saver(cell)).filter(|saver| !saver.kept && saver.parted && self.parted).map(|_| slot_of(copy));
        let register = |side: Side| match side {
            Side::Binding(_) => self.fallback[cell(side)].constant().and_then(|&leaf| if let Leaf::Num(n) = leaf { is_game(n).then(|| slot_of(n)) } else { None }),
            Side::Variable(_) => None,
        };
        let drawn = |held: Leaf, side: Side, copy: Leaf| drawn((held, register(side)), copy, &captured);
        let right_held = held(right);
        Some(held(left).bind(|&a| right_held.bind(|&b| drawn(a, left, b).or_else(|| drawn(b, right, a)).map_or_else(|| same(a, b, &swapping), truth))))
    }

    pub(super) fn emptied(&self, atom: usize) -> Option<Sym> {
        let index = &self.here().index;
        let (at, declared_empty) = (*index.resources.get(atom)?)?;
        let cell = self.cell(index.names.len() + at as usize);
        let (held, unfilled) = (self.values[cell].as_ref()?, self.fallback[cell].constant());
        let target = !xxmi_syntax::is_resource(&index.bindings[at as usize]);
        let game = |leaf: &Leaf| matches!(leaf, Leaf::Num(n) if is_game(*n));
        let filled = |leaf: &Leaf| match leaf {
            leaf if target && game(leaf) => Leaf::Unknown,
            Leaf::Num(n) => Leaf::Num(f64::from(u8::from(*n != NULL && !(declared_empty && Some(leaf) == unfilled)))),
            Leaf::Lost => Leaf::Lost,
            _ => Leaf::Unknown,
        };
        held.leaves().any(|leaf| matches!(leaf, Leaf::Lost | Leaf::Num(NULL)) || *leaf == Leaf::Unknown && self.picture_sources.get(&(cell as u32)) == Some(&true) || target && !game(leaf)).then(|| held.map(filled))
    }

    pub(super) fn held_read(&self, atom: usize) -> Option<Sym> {
        let program = self.here();
        let at = held_of(program.index.atoms.get(atom)?)?;
        let cell = self.cell(program.index.names.len() + at);
        Some(self.resolved(cell as u32, &self.values[cell]))
    }
}

fn truth(same: bool) -> Sym {
    Diagram::leaf(Leaf::Num(f64::from(u8::from(same))))
}

// What the game binds, or a copy of it saved for a later draw, is told apart only by the slot it came from: two such
// values may or may not be one texture, and one is a resource of the mod's only where a hash section's `this` swaps
// that resource in at a slot a check names, as the import places a hash's sheet.
fn same(left: Leaf, right: Leaf, swapping: &dyn Fn(f64, f64) -> Option<Sym>) -> Sym {
    let (left, right) = match (left, right) {
        (Leaf::Num(left), Leaf::Num(right)) => (left, right),
        (Leaf::Lost, _) | (_, Leaf::Lost) => return lost(),
        _ => return unknown(),
    };
    let answer = match (is_game(left), is_game(right)) {
        _ if left < 0.0 || right < 0.0 => None,
        (false, false) => Some(truth(left == right)),
        (true, false) => swapping(left, right),
        (false, true) => swapping(right, left),
        (true, true) => None,
    };
    answer.unwrap_or_else(unknown)
}

// Assumes every part sharing the command list binds each texture at one register; a form that moves them is not told
// apart. Joined unknown ways can leave a sheet where the testing way holds the game's, so a sheet answers only "not".
fn drawn((held, register): (Leaf, Option<usize>), copy: Leaf, captured: &dyn Fn(f64) -> Option<usize>) -> Option<bool> {
    let (Leaf::Num(copy), Some(register)) = (copy, register) else { return None };
    let from = captured(copy)?;
    match held {
        Leaf::Num(game) if is_game(game) => cell_of(game).is_none().then(|| slot_of(game) == from),
        _ => (register != from).then_some(false),
    }
}
