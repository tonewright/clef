// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The elements of a vertex an ini has read otherwise.

use serde::{Deserialize, Serialize};

/// An input-layout override a list makes: the element `semantic` `index` of vertex buffer `slot`, read at another
/// format or offset for the draws after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LayoutOverride {
    pub slot: u32,
    /// Lowercase, as the loader matches it.
    pub semantic: String,
    /// `None` where the ini gives it as an expression.
    pub index: Option<u32>,
    pub change: LayoutChange,
    /// The line, as written.
    pub line: String,
}

/// What a [`LayoutOverride`] changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LayoutChange {
    /// The `DXGI_FORMAT` the element is read at.
    Format(u32),
    /// The byte the element starts at in its record; `None` where it is not a whole number.
    Offset(Option<u32>),
}
