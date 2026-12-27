// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which textures a mod supplies and what each stands in for, as `xxmi-texture` reads them, and what a draw's ways
//! bind of them.

pub use xxmi_texture::*;

use super::walked::{self, Walked};

pub(super) fn applied(walked: &[Walked], role: Role, resource: &str, components: &[u32]) -> bool {
    let ways = walked::calls(walked).filter(|c| components.contains(&c.component)).flat_map(|c| c.bound.iter().flatten());
    ways.flat_map(|way| &way.roles).any(|(at, held)| *at == role && held.as_deref() == Some(resource))
}

mod bound;
mod stated;
pub(super) use stated::Stating;
pub(super) use bound::held;
pub use bound::{bind, At};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod binds_tests;

#[cfg(test)]
mod named_tests;
