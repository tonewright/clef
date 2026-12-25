// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a `[Resource*]` section declares, each key read as the loader reads a setting.

use serde::{Deserialize, Serialize};

use crate::Document;

/// A `[Resource*]` section's declaration, each key as written and trimmed; `None` where it states none or an empty
/// value.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resource {
    /// Its `type`.
    pub kind: Option<String>,
    /// Its `format`, a DXGI name as written.
    pub format: Option<String>,
    /// Its `filename`, relative to the ini's folder.
    pub file: Option<String>,
    /// Its `stride`.
    pub stride: Option<String>,
    /// Its `array`.
    pub array: Option<String>,
    /// Its `width`.
    pub width: Option<String>,
    /// Its `height`.
    pub height: Option<String>,
    /// Its `data`.
    pub data: Option<String>,
    /// Its `bind_flags`.
    pub bind_flags: Option<String>,
    /// Its `color_space`.
    pub color_space: Option<String>,
}

impl Resource {
    /// The declaration of the kept section `section` of `document`.
    pub fn declared(document: &Document, section: u32) -> Self {
        let said = |key: &str| document.value(section, key).map(str::trim).filter(|value| !value.is_empty()).map(str::to_string);
        Resource {
            kind: said("type"),
            format: said("format"),
            file: said("filename"),
            stride: said("stride"),
            array: said("array"),
            width: said("width"),
            height: said("height"),
            data: said("data"),
            bind_flags: said("bind_flags"),
            color_space: said("color_space"),
        }
    }

    /// The declaration of the kept section headed `name`, any case.
    pub fn named(document: &Document, name: &str) -> Option<Self> {
        document.section_named(name.as_bytes()).map(|at| Self::declared(document, at))
    }

    /// Its `stride` as a number; zero where it states none or one that is not a number.
    pub fn stride(&self) -> u32 {
        self.stride.as_deref().and_then(|stride| stride.parse().ok()).unwrap_or(0)
    }

    /// Its `array` as a count, where it states one.
    pub fn array(&self) -> Option<u32> {
        self.array.as_deref()?.parse().ok()
    }

    /// The picture a pass writes unordered it declares: a `Texture2D` of no file and one element, a stated size and a
    /// format, its bind flags unordered access or unstated; `None` for any other.
    pub fn texture(&self) -> Option<Texture> {
        let number = |said: &Option<String>| said.as_deref()?.parse::<u32>().ok().filter(|n| *n != 0);
        let texture = self.kind.as_deref().is_some_and(|kind| kind.eq_ignore_ascii_case("texture2d") || kind.eq_ignore_ascii_case("rwtexture2d"));
        (texture && self.unordered() && self.file.is_none() && self.array().is_none_or(|n| n == 1)).then_some(())?;
        Some(Texture { width: number(&self.width)?, height: number(&self.height)?, format: self.format.clone()? })
    }

    /// The rows a pass writes unordered it declares: an `RWBuffer`, or a `Buffer` its bind flags unordered access or
    /// unstated, of no file, with an `array` of rows and their format; `None` for any other.
    pub fn rows(&self) -> Option<Rows> {
        let kind = |want: &str| self.kind.as_deref().is_some_and(|kind| kind.eq_ignore_ascii_case(want));
        ((kind("rwbuffer") || kind("buffer") && self.unordered()) && self.file.is_none()).then_some(())?;
        Some(Rows { rows: self.array().filter(|n| *n != 0)?, format: self.format.clone()? })
    }

    // A resource stating no `bind_flags` takes them from the registers it is bound at, as a `ref` joins them:
    // a blend buffer declared with none is written at `cs-u0` in game.
    fn unordered(&self) -> bool {
        self.bind_flags.as_deref().is_none_or(|flags| flags.split_whitespace().any(|flag| flag.eq_ignore_ascii_case("unordered_access")))
    }
}

/// Rows a pass writes unordered, as its `[Resource]` declares them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rows {
    pub rows: u32,
    /// Its `format`, a DXGI name as written.
    pub format: String,
}

/// A texture a pass writes unordered, as its `[Resource]` declares it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    /// Its `format`, a DXGI name as written.
    pub format: String,
}
