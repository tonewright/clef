// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The globals an ini declares in `[Constants]`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// One `[Constants]` global.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Constant {
    /// Without the `$`.
    pub name: String,
    pub value: i32,
    /// `global persist` rather than plain `global`.
    ///
    /// The distinction is the whole filter: only persistent variables survive a
    /// game restart, which is what makes them user-facing. Every draw in a real
    /// library also references non-persistent bookkeeping — `merge_status_id_0`
    /// appears in 205 inis — and offering those as variants would invent
    /// toggles nobody can press.
    pub persistent: bool,
}

pub(super) fn read(source: &str, document: &xxmi_syntax::Document) -> Vec<Constant> {
    xxmi_syntax::statement::declarations(document)
        .into_iter()
        .filter_map(|(name, value, persistent)| {
            Some(Constant {
                name: source[name.from as usize + 1..name.to as usize].to_ascii_lowercase(),
                value: match value {
                    Some(value) => source[value.from as usize..value.to as usize].trim().parse().ok()?,
                    None => 0,
                },
                persistent,
            })
        })
        .collect()
}
