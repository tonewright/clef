// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini states that no run of it says.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::key::KeySection;
use crate::layout::LayoutOverride;
use crate::menu::Icon;
use crate::texture::Unmatched;

/// Assignments in a single program, with names and constants resolved across the load set.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignments {
    /// One positive scale across unconditional writes to the framework's mesh scale, if known.
    pub mesh_scale: Option<f32>,
    /// Upper bounds suggested by resets and flips, by resolved name. These do not prove reachability.
    pub menu_limits: BTreeMap<String, i32>,
}

/// What one ini states, its variables named as the mod reads them.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stated {
    pub assignments: Assignments,
    /// The namespace it declares, as the loader keys it.
    pub namespace: Option<String>,
    /// Each variable `[Constants]` starts at a number, once, in file order.
    pub starts: Vec<(String, f64)>,
    /// Every `[Key*]` section, in file order.
    pub keys: Vec<KeySection>,
    /// The pixel-stage texture registers its conditions read, by tag or by format.
    pub textures_read: Vec<u32>,
    /// The pixel-stage constant buffer registers its conditions read.
    pub buffers_read: Vec<u32>,
    /// Resource expressions whose result needs a sampled texture fingerprint.
    pub fingerprint_queries: Vec<String>,
    /// Each test of a constant buffer's size, in a part it matches, that no tag asks the size bound there.
    pub unmatched: Vec<Unmatched>,
    /// The hashes, lowercased, of the game textures it swaps only while one of its own draws is on screen.
    pub shown_only: BTreeSet<String>,
    /// Every input-layout override it makes for something the game draws.
    pub layouts: Vec<LayoutOverride>,
    /// Every slot, resource and target its lines bind to or from, lowercased.
    pub bindings: BTreeSet<String>,
    /// Whether it runs a compute pass, or hands a list of another ini's something to write.
    pub computes: bool,
    /// The icons its menu draws.
    pub icons: Vec<Icon>,
}

impl Stated {
    /// The number `[Constants]` starts a variable at, by its name in any namespace.
    pub fn declared(&self, name: &str) -> Option<f64> {
        declared_among(self.starts.iter().map(|(declared, number)| (declared.as_str(), *number)), name)
    }
}

/// The number of the first of `starts` called `name`, in any namespace.
pub fn declared_among<'a>(mut starts: impl Iterator<Item = (&'a str, f64)>, name: &str) -> Option<f64> {
    starts.find(|(declared, _)| *declared == name || bare(declared) == name).map(|(_, number)| number)
}

/// A name without the namespace it is spelled in, its part after the last `\`: `x` of `\ns\x`, `$\ns\x`, a class one
/// ini writes apart (`<ini path>\x`) and a section's `Resource\ns\x`; a bare name as it is.
pub fn bare(name: &str) -> &str {
    name.rsplit_once('\\').map_or(name, |(_, bare)| bare)
}
