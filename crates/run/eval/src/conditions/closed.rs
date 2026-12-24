// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The values a program's closed inputs hold: an arm no state of them reaches, an `else` past every value a key
//! cycles through, is never taken by the loader, and the run never forks on it.

use xxmi_logic::Reach;

use super::Inputs;

pub(super) fn reach(inputs: &Inputs) -> Reach {
    let whole = |values: &Vec<f64>| values.iter().map(|&v| (v.fract() == 0.0 && v.abs() < f64::from(i32::MAX)).then_some(v as i32)).collect::<Option<Vec<i32>>>();
    Reach::new(inputs.closed.iter().filter_map(|name| Some((name.clone(), whole(inputs.switch(name)?)?))))
}
