// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Everything a run asks of what the game binds in the parts drawn, answered: runs of the same programs that differ
//! only in what the game binds come out alike where these do.

use xxmi_logic::expr::Value;
use xxmi_program::Program;
use xxmi_facts::Facts;

use crate::filters::entry_sets_pinned;
use crate::Host;

#[derive(Clone, PartialEq)]
/// What the runs of one ini of a load set ask of the game, but the registers [`Program::game_binds`] is asked of.
pub struct Asked {
    atoms: Vec<Vec<Vec<Value>>>,
    open: Vec<Vec<(String, Vec<f64>)>>,
    targets: Vec<Option<f64>>,
    looks: Option<Facts>,
}

impl Asked {
    /// The answers for `programs[home]`, run beside the rest of `programs`, those it reaches.
    pub fn of(programs: &[&Program], hosts: &[&dyn Host], home: usize) -> Self {
        let own = programs[home];
        let under = hosts[home].framework().tags();
        let ranges = own.ranges();
        let targets = |program: &Program| program.index.atoms.iter().zip(&program.index.sighted).filter(|(_, sighted)| **sighted).map(|(name, _)| program.colour_target(name)).collect::<Vec<_>>();
        Self {
            atoms: programs.iter().zip(hosts).map(|(program, host)| entry_sets_pinned(program, *host, own, Some(&[]))).collect(),
            open: ranges.iter().map(|&range| own.open_atoms(under, range)).collect(),
            targets: programs.iter().flat_map(|program| targets(program)).collect(),
            looks: own.looks_tested().map(|_| own.seen().clone()),
        }
    }
}
