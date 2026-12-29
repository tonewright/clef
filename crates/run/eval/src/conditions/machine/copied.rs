// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;

use xxmi_logic::symbolic::{input, unknown, Sym};
use xxmi_given::Inputs;

pub(super) type Cells<'a> = (&'a mut [Sym], &'a mut [bool], &'a mut [Option<Box<[f64]>>]);

pub(super) fn fractional(values: &[f64]) -> bool {
    values.iter().any(|value| value.fract() != 0.0)
}

// Conditions use integers. A fractional switch cannot safely take either side of an integer comparison.
pub(super) fn switch(cell: usize, values: &[f64], domain: &mut Option<Box<[f64]>>) -> Sym {
    *domain = Some(values.into());
    if fractional(values) { unknown() } else { input(cell as u32) }
}

pub(super) fn answer(named: &mut [String], inputs: &Inputs, (fallback, held, domains): Cells<'_>) {
    if inputs.copies.is_empty() {
        return;
    }
    let mut cells: FxMap<&str, usize> = named.iter().enumerate().map(|(cell, name)| (name.as_str(), cell)).collect();
    let mut renamed = Vec::new();
    for (cell, name) in named.iter().enumerate() {
        let Some(source) = inputs.switch_copied(name) else { continue };
        match cells.get(source.as_str()) {
            Some(&from) => (fallback[cell], domains[cell]) = (fallback[from].clone(), domains[from].clone()),
            None => {
                fallback[cell] = switch(cell, &inputs.values[source], &mut domains[cell]);
                cells.insert(source, cell);
                renamed.push((cell, source.clone()));
            }
        }
        held[cell] = true;
    }
    for (cell, source) in renamed {
        named[cell] = source;
    }
}

pub(super) fn answered<'a>(inputs: &'a Inputs, name: &'a String) -> &'a String {
    inputs.switch_copied(name).unwrap_or(name)
}
