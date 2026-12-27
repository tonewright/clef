// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sheets a run swaps in by the game texture's hash at a register its checks decide.

use xxmi_eval::{Binding, Conditions, Run};

pub(super) type Swapped = Vec<(u32, Vec<(u32, String)>)>;

pub(super) fn worn(run: &Run, sheets: &[Option<u32>], conditions: &Conditions) -> Swapped {
    let mut out: Swapped = Vec::new();
    for &(slot, table) in &run.swaps {
        let (Some(register), Some(swap)) = (sheets.get(slot as usize).copied().flatten(), conditions.swap(table)) else { continue };
        let resource = |held: Binding| if let Binding::Resource(name) = held { Some(name.to_string()) } else { None };
        let named: Vec<(u32, String)> = swap.named.iter().filter(|(_, held)| *held != swap.otherwise).filter_map(|&(hash, held)| Some((hash, resource(held)?))).collect();
        if !named.is_empty() {
            out.push((register, named));
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests;
