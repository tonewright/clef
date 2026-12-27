// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a way to a draw binds through each picture filter: the latest bind of each since the snapshot, `null` where it
//! unbinds.

use xxmi_eval::{Binding, Run};
use xxmi_program::PictureFilter;

pub(super) type Pictures = Vec<(PictureFilter, Option<String>)>;

pub(super) fn worn(run: &Run, pictures: &[Option<&PictureFilter>]) -> Pictures {
    let mut out: Pictures = run
        .bound
        .iter()
        .filter_map(|(slot, held)| {
            let filter = pictures.get(*slot as usize).copied().flatten()?;
            match held {
                Binding::Resource(name) => Some((filter.clone(), Some(name.to_string()))),
                Binding::Null => Some((filter.clone(), Some(String::from(super::super::texture::NULL)))),
                Binding::Unknown => Some((filter.clone(), None)),
                Binding::Game | Binding::Saved(..) | Binding::Kept(..) | Binding::Merged { .. } => None,
            }
        })
        .collect();
    out.sort_by(|a, b| a.0.section.cmp(&b.0.section));
    out
}

#[cfg(test)]
mod tests;
