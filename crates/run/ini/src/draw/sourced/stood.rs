// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a way to a draw binds at a pixel constant buffer that a pass of the mod's own wrote, or a copy of what
//! it wrote: a resource standing in at the game's register.

use std::collections::BTreeMap;

use xxmi_eval::{Binding, Conditions, Run};
use xxmi_syntax::{Register, Stage};

use super::super::lists::Elsewhere;
use super::super::Stood;

pub(super) fn worn(run: &Run, conditions: &Conditions, (filled, elsewhere): (&BTreeMap<String, String>, &Elsewhere)) -> Vec<Stood> {
    run.wrote
        .iter()
        .filter_map(|&(slot, statement)| {
            let register = conditions.named(slot)?;
            let (Register::Constants(Stage::Pixel), Some(_)) = xxmi_syntax::slot(register)? else { return None };
            let held = run.bound.iter().find(|(at, _)| *at == slot).and_then(|(_, held)| match held {
                Binding::Resource(name) => Some(*name),
                _ => None,
            });
            let rows = held.and_then(|name| super::super::filling(name, filled).find(|link| conditions.wrote_by(statement).any(|wrote| wrote == *link)));
            let (pass, run, told) = match conditions.pass_away(statement) {
                Some(away) => (elsewhere.pass_named(away)?, None, elsewhere.alone(away)),
                None => (conditions.pass_run_by(statement)?, Some(statement), true),
            };
            Some(Stood { at: register.to_string(), pass: pass.to_string(), run, rows: rows.filter(|_| told).map(xxmi_syntax::namespace::unqualified) })
        })
        .collect()
}

#[cfg(test)]
mod tests;
