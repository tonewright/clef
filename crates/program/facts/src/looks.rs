// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A host input whose values each bind other pictures, and the pictures each binds, so a `->HammingDistance` test reads
//! each look's distance.

use serde::{Deserialize, Serialize};

use super::atoms::Measured;

type Pictures = Vec<((u32, u32), u32, Vec<Vec<u64>>)>;

type Bounds = Vec<((u32, u32), u32, Vec<Option<Bound>>)>;

/// A texture a look binds at a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bound {
    /// One nothing is known of, in a look that may bind another than the usual one's.
    Any,
    /// Its view's DXGI format, sRGB or not, where its files name one, else the usual look's; and its largest level's
    /// size.
    Is { format: Option<u32>, width: u32, height: u32 },
}

/// A variable the game decides, each of its values a look, and the dHashes of the pictures each look binds at a
/// register of a part, one a tier the game draws it at, and what texture each binds there.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Looks {
    variable: String,
    values: Vec<f64>,
    pictures: Pictures,
    bounds: Bounds,
}

impl Looks {
    pub(crate) fn of(variable: &str, values: impl IntoIterator<Item = f64>) -> Self {
        Looks { variable: variable.to_string(), values: values.into_iter().collect(), pictures: Vec::new(), bounds: Vec::new() }
    }

    pub(crate) fn bind(&mut self, part: (u32, u32), register: u32, by_look: Vec<Option<Bound>>) {
        self.bounds.push((part, register, by_look));
    }

    pub(crate) fn picture(&mut self, part: (u32, u32), register: u32, by_look: Vec<Vec<u64>>) {
        self.pictures.push((part, register, by_look));
    }

    /// The variable the looks are its values of, and those values; none where no look is told.
    pub fn told(&self) -> Option<(&str, &[f64])> {
        (!(self.values.is_empty() || self.pictures.is_empty() && self.bounds.is_empty())).then_some((self.variable.as_str(), &self.values[..]))
    }

    /// How many bits each look's picture at `register` of the parts `range` draws lies from `dhash`, its nearest tier's;
    /// `None` for a look with no picture there, and none at all where no look pictures that register or the parts
    /// picture it apart.
    pub fn distances(&self, range: (Option<u32>, Option<u32>), register: u32, dhash: u64) -> Option<Vec<Option<u32>>> {
        let by_look = agreed(&self.pictures, range, register)?;
        Some(by_look.iter().map(|tiers| xxmi_picture_match::nearest(dhash, tiers.iter().copied())).collect())
    }

    /// What each look binds at `register` of the parts `range` draws; none where no look's texture there is known, or
    /// the parts bind it apart.
    pub fn bound(&self, range: (Option<u32>, Option<u32>), register: u32) -> Option<&[Option<Bound>]> {
        agreed(&self.bounds, range, register).map(Vec::as_slice)
    }
}

fn agreed<T: PartialEq>(rows: &[((u32, u32), u32, T)], (first, count): (Option<u32>, Option<u32>), register: u32) -> Option<&T> {
    let reached = |(at, of): (u32, u32)| first.is_none_or(|first| first == at) && count.is_none_or(|count| count == of);
    let parts: Vec<(u32, u32)> = rows.iter().map(|(part, ..)| *part).filter(|part| reached(*part)).collect();
    let mut held = rows.iter().filter(|(part, at, _)| *at == register && reached(*part));
    let (.., by_look) = held.next()?;
    let bound = |part: &(u32, u32)| rows.iter().any(|(at, held, _)| at == part && *held == register);
    (!held.any(|(.., other)| other != by_look) && parts.iter().all(bound)).then_some(by_look)
}

impl Bound {
    /// Its view's format, where known.
    pub fn format(self) -> Option<u32> {
        self.read(Measured::Format)
    }

    /// Whether a test of its format may read otherwise than `format`.
    pub fn reads_apart(self, format: u32) -> bool {
        self == Bound::Any || self.format().is_some_and(|own| own != format)
    }

    /// What `measured` reads of it, where known.
    pub fn read(self, measured: Measured) -> Option<u32> {
        match (self, measured) {
            (Bound::Any, _) => None,
            (Bound::Is { format, .. }, Measured::Format) => format,
            (Bound::Is { width, .. }, Measured::Width) => Some(width),
            (Bound::Is { height, .. }, Measured::Height) => Some(height),
        }
    }
}

#[cfg(test)]
#[path = "looks_tests.rs"]
mod tests;
