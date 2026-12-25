// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

/// A DXGI format a typed buffer's elements may take: a named colour format whose every channel is whole bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Element(u32);

impl Element {
    /// The format an ini's word names, its `DXGI_FORMAT_` prefix optional and in any case; `None` where a typed
    /// buffer's elements cannot take it.
    pub fn parse(word: &str) -> Option<Element> {
        let word = word.trim();
        let prefixed = word.get(..12).is_some_and(|head| head.eq_ignore_ascii_case("DXGI_FORMAT_"));
        let dxgi = super::format_number(&if prefixed { word.to_string() } else { format!("DXGI_FORMAT_{word}") })?;
        let named = super::names::named(dxgi)?;
        (!packed(dxgi) && !named.starts_with('D')).then_some(Element(dxgi))
    }

    /// Its DXGI number.
    pub fn dxgi(self) -> u32 {
        self.0
    }

    /// Bytes one element takes.
    pub fn bytes(self) -> u32 {
        super::element_bytes(self.0)
    }

    /// Whether a pass may draw a sheet in it: its channels unsigned normalized whole bytes, or half floats.
    pub fn drawn_in(self) -> bool {
        matches!(self.0, 10 | 11 | 28 | 29 | 35 | 49 | 61 | 87 | 91)
    }

    /// Its name without `DXGI_FORMAT_`, as an ini writes it.
    pub fn word(self) -> &'static str {
        super::names::named(self.0).unwrap_or_default()
    }
}

fn packed(dxgi: u32) -> bool {
    matches!(super::typeless(dxgi), 23 | 26 | 85 | 86 | 115)
}
