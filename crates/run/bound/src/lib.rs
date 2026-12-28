// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a slot or a resource holds as an ini runs, spelled as the one number the run's algebra works in: null, what the
//! game bound at a slot and the cell a copy of it was saved into, or a resource and the pass that wrote into it. [`Holdings`] keeps what every slot holds at each draw, and [`Window`]
//! which slots were bound since the pass run before.

mod holdings;
mod window;

pub use holdings::{Holding, Holdings, Shot, When};
pub use window::Window;

/// What a slot holds once bound to null.
pub const NULL: f64 = 0.0;

// A slot the game bound holds a number from GAME up to OWN, and a resource of the mod's its place past OWN.
const GAME: f64 = 1.0;
const OWN: f64 = 2.0;
// A slot is told in the 24 bits below the point and a cell in the 24 below those: an f64 holds 52.
const SAVED: f64 = (1u64 << 24) as f64;

/// What a binding holds until a line binds it, by its place among the bindings: a `[Resource*]` or a `[Filter*]` itself, a slot what
/// the game bound there, told apart by the slot, so a copy of it bound at another register says which it was.
pub fn unbound(binding: &str, at: usize) -> f64 {
    match xxmi_program::holds_itself(binding) {
        true => resource(at),
        false => GAME + (at as f64 + 1.0) / SAVED,
    }
}

/// What the resource at the place `at` among the bindings holds of itself.
pub fn resource(at: usize) -> f64 {
    at as f64 + OWN
}

/// The place among the bindings of the binding whose own value a run's number is, as [`unbound`] spells it, whether
/// or not a pass wrote into it since.
pub fn standing(value: f64) -> Option<usize> {
    (value >= OWN).then_some((value - OWN) as usize)
}

/// Whether a run's number is what some slot the game bound holds, as [`unbound`] spells it.
pub fn is_game(value: f64) -> bool {
    (GAME..OWN).contains(&value)
}

/// The place among the bindings of the slot whose game texture a run's number is, saved or not, as [`unbound`] spells it.
pub fn game_slot(value: f64) -> Option<usize> {
    is_game(value).then(|| slot_of(value).checked_sub(1)).flatten()
}

// `value`, a slot's of the game's, as a copy of it saved into `cell` holds it.
// A save keeps the cell it is saved into below the slot's own bits, so a slot saved into one cell by many overrides
// stays one value; both fit an f64's mantissa exactly.
pub fn saved(value: f64, cell: usize) -> f64 {
    value + (cell as f64 + 1.0) / (SAVED * SAVED)
}

/// The slot `value` was bound at, by its place among the bindings plus one.
pub fn slot_of(value: f64) -> usize {
    ((value - GAME) * SAVED).floor() as usize
}

/// `value` with the cell it was saved into taken off.
pub fn unsaved_of(value: f64) -> f64 {
    GAME + slot_of(value) as f64 / SAVED
}

/// The cell `value` was saved into, where it is a copy.
pub fn cell_of(value: f64) -> Option<usize> {
    let below = (value - GAME) * SAVED - slot_of(value) as f64;
    ((below * SAVED).round() as usize).checked_sub(1)
}

/// `held`, a resource, marked as what the pass run by statement `run` wrote; unmarked past the runs a mark has room for.
pub fn wrote(held: f64, run: usize) -> f64 {
    match run + 1 < SAVED as usize {
        true => held.trunc() + (run as f64 + 1.0) / SAVED,
        false => held,
    }
}

/// The run whose pass wrote what `value` marks, where one did.
pub fn writer(value: f64) -> Option<usize> {
    (value >= OWN).then(|| ((value.fract() * SAVED).round() as usize).checked_sub(1)).flatten()
}

#[cfg(test)]
mod tests;
