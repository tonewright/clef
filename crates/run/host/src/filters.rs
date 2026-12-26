// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a register test, `ps` and any other name a condition reads hold in a run: the tags `xxmi-program` reads, laid
//! over the framework's own, then what the host states.

use xxmi_framework_table::Framework;
use xxmi_logic::expr::Value;
use xxmi_logic::symbolic::{self, Sym};
use xxmi_program::{Filters, Program, Range};

use crate::Host;

/// The tags the framework's own inis give shaders and textures, which every mod's own lie over; none where there is
/// no framework or its inis tag nothing.
pub fn filters(framework: Option<&Framework>) -> &'static Filters {
    static NONE: Filters = Filters::NONE;
    framework.and_then(|framework| framework.filters).map_or(&NONE, |filters| filters())
}

/// As [`filters`], for the framework `host` is run under.
pub fn of(host: &dyn Host) -> &'static Filters {
    filters(host.framework())
}

fn atom(program: &Program, host: &dyn Host, name: &str) -> Value {
    let own = || program.read_atom(of(host), name).or_else(|| program.picture_atom(name));
    own().or_else(|| program.target_atom(name).map(Value::Num)).or_else(|| bones(program, host, name)).or_else(|| host.atom(name).map(Value::Num)).unwrap_or(Value::Unknown)
}

/// What atom `slot` of `program` holds where only the game's pass can say: the target a draw is sighted by.
pub fn sighted(program: &Program, atoms: &[Value], slot: usize) -> Option<Sym> {
    (atoms[slot] == Value::Unknown && program.index.sighted.get(slot) == Some(&true)).then(|| symbolic::sighted(program.colour_target(&program.index.atoms[slot])))
}

fn bones(program: &Program, host: &dyn Host, name: &str) -> Option<Value> {
    let merger = host.merger().filter(|merger| merger.marked_at.iter().any(|at| at.eq_ignore_ascii_case(name)))?;
    program.marked(merger.bone_buffer?)
}

fn atoms_in(program: &Program, host: &dyn Host, entry: Option<Range>) -> Vec<Value> {
    program.atoms_in(of(host), entry, &|name| atom(program, host, name))
}

/// What each entry's atoms are held at, by name, in the order of [`entry_sets`].
pub type Pins = [Pinned];

/// What a part's atoms are held at, by name.
pub type Pinned = Vec<(String, Value)>;

/// As [`entry_sets_in`], for `program`'s own parts, each entry's atoms `pins` names held at what it says.
pub fn entry_sets(program: &Program, host: &dyn Host, pins: Option<&Pins>) -> Vec<Vec<Value>> {
    entry_sets_pinned(program, host, program, pins)
}

/// The atoms' values `program` reads with no part entered, then in each of `home`'s parts by the order of
/// [`Program::ranges`].
pub fn entry_sets_in(program: &Program, host: &dyn Host, home: &Program) -> Vec<Vec<Value>> {
    entry_sets_pinned(program, host, home, None)
}

/// As [`entry_sets`], for `home`'s parts.
pub fn entry_sets_pinned(program: &Program, host: &dyn Host, home: &Program, pins: Option<&Pins>) -> Vec<Vec<Value>> {
    let ranges = if home.reads_registers() || pins.is_some() { home.ranges() } else { Vec::new() };
    let entries: Vec<Option<Range>> = std::iter::once(None).chain(ranges.into_iter().map(Some)).collect();
    let mut sets: Vec<Vec<Value>> = entries.iter().map(|&entry| atoms_in(program, host, entry)).collect();
    for ((set, &entry), pinned) in sets.iter_mut().zip(&entries).zip(pins.into_iter().flatten()) {
        for (at, atom) in program.index.atoms.iter().enumerate() {
            let read = xxmi_program::resolved(atom, entry);
            if let Some((_, value)) = pinned.iter().find(|(name, _)| *name == read) {
                set[at] = *value;
            }
        }
    }
    sets
}
