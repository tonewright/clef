// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key in the two spellings the host meets: the loader's, which a `[Key*]` section is written and read in
//! ([`of_ini`], [`in_ini`]), and the one a keyboard prints, which a description holds ([`printed`], [`read`]).
//!
//! A press fires the key equal to it, with exactly its modifiers held. What a binding forbids
//! (`no_ctrl`, `no_modifiers`) reads as nothing, as a key already refuses every modifier it does not name. The
//! numbers are
//! Windows' virtual-key codes because that is what the dialect names, not because anything here calls Windows.

mod bindable;
mod ini;
mod names;
mod printed;

pub use bindable::{bindable, binds, captured, Bindable};
pub use ini::{fires, in_ini, named, of_ini};
pub use printed::{printed, read};

/// A key and exactly the modifiers held with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub struct Key {
    /// The virtual-key code.
    pub vk: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Key {
    /// The key with nothing held.
    pub fn bare(vk: u32) -> Key {
        Key { vk, ctrl: false, alt: false, shift: false }
    }

    fn hold(&mut self, vk: u32, held: bool) -> bool {
        match vk {
            0x11 | 0xA2 | 0xA3 => self.ctrl = held,
            0x12 | 0xA4 | 0xA5 => self.alt = held,
            0x10 | 0xA0 | 0xA1 => self.shift = held,
            _ => return false,
        }
        true
    }
}

/// One of a mod's keys as a press finds it: whether its forward and its `back` bindings are the press, and whether it
/// is held rather than pressed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fit {
    pub forward: bool,
    pub back: bool,
    pub held: bool,
}

/// Which way a key fires on a press: forward where its `key` is the press, by `back` (`Some(true)`) otherwise; none
/// where neither is, nor for a held key, as holding is not pressing.
pub fn fired(fit: Fit) -> Option<bool> {
    match fit {
        Fit { held: true, .. } => None,
        Fit { forward: true, .. } => Some(false),
        Fit { back, .. } => back.then_some(true),
    }
}

#[cfg(test)]
mod tests;
