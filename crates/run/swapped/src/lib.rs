// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a run's slots hold where the game texture's own identity decides it: a run asks which hash the game binds as it
//! asks a switch, and what it told of that is read back as tables by the hash.

use std::sync::Arc;

use fx_hash::FxMap;
use xxmi_bound::{is_game, Holding, Shot, When};
use xxmi_logic::beside::{fixed_where, one_beside};
use xxmi_logic::symbolic::{Leaf, Sym};
use xxmi_logic::Diagram;
use xxmi_program::{identity, is_identity, Program};

/// The tables a run's slots read as.
#[derive(Debug, Clone, Default)]
pub struct Swaps {
    /// The hashes the checked sections name, ascending.
    pub hashes: Vec<u32>,
    /// By table, the slot it is of, and what that holds where the game binds none of `hashes`, then each of them.
    pub tables: Vec<(u32, Vec<Leaf>)>,
}

impl Swaps {
    /// The value a slot holds that reads as `table`.
    pub fn cut(table: u32) -> Leaf {
        Leaf::Num(-f64::from(table) - 1.0)
    }

    /// The table `leaf` is.
    pub fn table(&self, leaf: Leaf) -> Option<u32> {
        let Leaf::Num(n) = leaf else { return None };
        (n < 0.0).then(|| (-n - 1.0) as u32).filter(|&table| (table as usize) < self.tables.len())
    }

    /// `leaf`, or what the table it is holds where the game binds a texture no section names.
    pub fn otherwise(&self, leaf: Leaf) -> Leaf {
        self.table(leaf).map_or(leaf, |table| self.tables[table as usize].1[0])
    }

    /// The tables `shots`, draws of `program`, hold, each put in the place of what it is read from.
    pub fn of<'m>(program: &Program, shots: impl Iterator<Item = &'m mut Shot>) -> Self {
        let (index, mut swaps) = (&program.index, Self { hashes: program.checks.named().to_vec(), tables: Vec::new() });
        if swaps.hashes.is_empty() {
            return swaps;
        }
        let mut interned: FxMap<(u32, Vec<Leaf>), u32> = FxMap::default();
        let mut made: FxMap<Holding, Holding> = FxMap::default();
        for (path, bound) in shots {
            if identified(path) {
                *path = path.exists(is_identity);
            }
            if !bound.iter().any(|(_, value)| identified(value)) {
                continue;
            }
            let mut read = |(slot, value): &(u32, Sym)| {
                if !identified(value) {
                    return (*slot, value.clone());
                }
                let named = index.bindings.get(*slot as usize).filter(|name| xxmi_syntax::pixel_texture(name).is_some());
                let table = named.and_then(|name| swapped((*slot, value), &identity(name), &mut swaps, &mut interned));
                (*slot, table.unwrap_or_else(|| fixed_where(value, is_identity, 0)))
            };
            *bound = Arc::clone(made.entry(Arc::clone(bound)).or_insert_with(|| bound.iter().map(&mut read).collect()));
        }
        swaps
    }
}

/// Whether a texture's identity decides `value` anywhere.
pub fn identified<T>(value: &Diagram<T>) -> bool {
    value.support().iter().any(|name| is_identity(name))
}

/// Takes the identities from when each statement of `program` ran: a draw's whichever the game binds, any other's where it
/// binds a texture no section names.
pub fn unnamed(program: &Program, ran: &mut FxMap<usize, When>) {
    if program.checks.named().is_empty() {
        return;
    }
    let statements = program.index.statements.max(1);
    for (at, when) in ran.iter_mut().filter(|(_, when)| identified(when)) {
        *when = match program.index.draws.get(at % statements).copied().unwrap_or(false) {
            true => when.exists(is_identity),
            false => fixed_where(when, is_identity, 0),
        };
    }
}

fn swapped((slot, value): (u32, &Sym), own: &str, swaps: &mut Swaps, interned: &mut FxMap<(u32, Vec<Leaf>), u32>) -> Option<Sym> {
    let other = |name: &str| is_identity(name) && name != own;
    let others = value.support().into_iter().any(other);
    if others && !value.support().contains(&own) {
        return None;
    }
    let first = fixed_where(value, is_identity, 0).map(|leaf| vec![*leaf]);
    let game = |leaf: &Leaf| matches!(leaf, Leaf::Num(n) if is_game(*n));
    let value = &if others { one_beside(value, other, swaps.hashes.len() as i32).map(|(none, one)| one.filter(|_| game(none)).unwrap_or(*none)) } else { value.clone() };
    let rows = (1..=swaps.hashes.len() as i32).fold(first, |rows, k| rows.apply(&value.fixed(own, k), |row, leaf| row.iter().copied().chain([*leaf]).collect()));
    let mut cut: FxMap<&Vec<Leaf>, u32> = FxMap::default();
    for row in rows.leaves().filter(|row| row.iter().any(|leaf| *leaf != row[0])) {
        let next = swaps.tables.len() as u32;
        let at = *interned.entry((slot, row.clone())).or_insert_with(|| {
            swaps.tables.push((slot, row.clone()));
            next
        });
        cut.insert(row, at);
    }
    Some(rows.map(|row| cut.get(row).map_or(row[0], |&at| Swaps::cut(at))))
}
