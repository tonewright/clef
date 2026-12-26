// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Key spellings and the loader's response to a press.

pub use key_chord::{bindable, binds, captured, named, printed, read, Bindable, Key};
pub use key_chord::xxmi::{in_ini, of_ini};

/// Whether the binding `spec` fires on `press`: its key with exactly its modifiers held.
pub fn fires(spec: &str, press: Key) -> bool {
    of_ini(spec) == Some(press)
}

/// Which bindings match the press and whether the key is already held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Fit {
    pub forward: bool,
    pub back: bool,
    pub held: bool,
}

/// Return `Some(false)` for forward or `Some(true)` for back. Forward wins a tie.
/// A held key or an unmatched press returns `None`.
pub fn fired(fit: Fit) -> Option<bool> {
    match fit {
        Fit { held: true, .. } => None,
        Fit { forward: true, .. } => Some(false),
        Fit { back, .. } => back.then_some(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_binding_fires_only_with_exactly_its_modifiers_held() {
        assert!(fires("ctrl alt VK_UP", Key { vk: 0x26, ctrl: true, alt: true, shift: false }));
        assert!(!fires("ctrl alt VK_UP", Key { vk: 0x26, ctrl: true, alt: true, shift: true }));
    }

    #[test]
    fn a_key_fires_forward_where_its_key_is_the_press_by_back_otherwise_and_a_held_one_never() {
        let fit = |forward, back| Fit { forward, back, held: false };
        let ways: Vec<_> = [fit(true, true), fit(false, true), fit(false, false)].into_iter().map(fired).collect();
        assert_eq!(ways, [Some(false), Some(true), None]);
        assert_eq!(fired(Fit { held: true, ..fit(true, false) }), None);
    }
}
