// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use fx_hash::FxMap;

use super::super::super::symbolic::{input, Sym};
use super::super::Inputs;

pub(super) type Cells<'a> = (&'a mut [Sym], &'a mut [bool], &'a mut [Option<Box<[f64]>>]);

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
                (fallback[cell], domains[cell]) = (input(cell as u32), inputs.switch(source).map(|values| values.clone().into()));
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
