// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What each of a mod's variables is.

use serde::{Deserialize, Serialize};

/// How the lines of a load set read a variable.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Read {
    /// No line reads it.
    #[default]
    Never,
    /// Every line that reads it comes after one that writes it, on every way there: a scratch variable.
    AfterWrite,
    /// A line may read it before every way through writes it, from a section the loader enters on its own (one no
    /// `run` reaches, or one that draws or binds a texture), a key, or a draw's range.
    First,
}

/// Who moves a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    /// A `[Key*]` list moves it.
    Key,
    /// A key or a menu moves it by arithmetic, in steps no integer takes.
    Slider,
    /// The mod's own menu moves it: a write under a cursor test, or one a click makes.
    Menu,
    /// What the game draws decides it: a write in an override that draws
    /// nothing, or under a variable decided that way.
    Detected,
    /// `[Constants]` alone writes it.
    Constant,
    /// The program computes it from other variables.
    Derived,
    /// Its own whole steps move it, a frame at a time and at nobody's press: an animation's clock. At rest no step has
    /// run, so it holds what `[Constants]` or a number written to it says. So is the frame `[Present]` works out from
    /// `time` and constants alone, under no test (`time * $fps % 30 // 1`), which rests where `time` is 0.
    Counter,
    /// Nothing in the mod writes it; the loader does.
    Host,
}

/// One variable of a mod.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Variable {
    /// Lowercased, in its namespace.
    pub name: String,
    pub kind: Kind,
    /// The values it is known to hold where that is a finite list, ascending: every one only where [`Self::closed`].
    pub values: Vec<f64>,
    /// Whether [`Self::values`] is all it ever holds: a key's, given numbers by keys and `[Constants]` alone, at once.
    pub closed: bool,
    /// A slider's clamps, where it has them.
    pub range: Option<(f64, f64)>,
    /// What `[Constants]` declares it at, or what it holds at rest once `xxmi_settle::at_rest` has run.
    pub default: f64,
    pub persist: bool,
    /// Whether it decides anything drawn or bound, however indirectly.
    pub visible: bool,
    /// Where its value is written, itself or through what is computed from it, ascending.
    pub drives: Vec<Drive>,
    /// The drives a guard on it picks a value spelled out for (`if $pose == 1` over `shapekey_value = 1`), itself or
    /// through what is computed from it, ascending.
    pub chooses: Vec<Drive>,
    /// For a computed variable that sends a shape key, the mesh scale or a key of the mod's own pass, the keys and menu
    /// choices it follows through what it is computed from or written under, by name.
    pub follows: Vec<String>,
    /// The variables a step adds to it, `$strengthS` in `$BbS = $BbS + $strengthS`, by name.
    pub stepped_by: Vec<String>,
    /// Detected through what an override that draws sets, as an ult ring's ini sets its flag: at rest it holds what
    /// it does with nothing drawn.
    pub through_drawing: bool,
    /// What a detected variable holds while the mod that sets it is drawn, where that is not its `default` (what it holds
    /// with nothing detected): filled by `xxmi_settle::at_rest`.
    pub drawn: Option<f64>,
    /// For a detected variable that depends on which meshes the game draws, what it settles to for each set of them:
    /// filled by `xxmi_settle::at_rest`.
    pub sighted: Option<Sighted>,
    /// For a key whose values pick a shape key weight or the mesh scale through what is computed from it, the weight
    /// each value sends. See `xxmi_settle::weights`.
    pub weights: Vec<Weight>,
    /// Set only by a `[ShaderRegex*]`, which the loader runs as the game draws with a shader it patched: the host
    /// patches none, so it holds what it does at rest.
    pub patched: bool,
    /// The variable its one write from outside its namespace copies, whose kind and values it took: it is read as
    /// that variable.
    pub copy: Option<String>,
    /// How the mod's lines read it: [`Read::AfterWrite`], and what it holds between the lists that write it is never
    /// seen.
    pub reading: Read,
    /// Set by the frame to two numbers or more, under something computed and by no switch, or computed from one that
    /// is: the loader reads what it holds in play, not at rest.
    pub framed: bool,
}

/// What a detected variable settles to for each set of the meshes it watches for on screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sighted {
    /// The hashes of the overrides its value depends on, lowercased, in order.
    pub hashes: Vec<String>,
    /// Its value at rest with the hashes whose bit is set in the index drawn and no other: `None` where it never comes to
    /// rest, differs by order or is no number.
    pub values: Vec<Option<f64>>,
}

impl Sighted {
    /// Its value with `drawn[i]` saying whether the mesh of `hashes[i]` is on screen.
    pub fn at(&self, drawn: &[bool]) -> Option<f64> {
        let mask: usize = drawn.iter().enumerate().filter(|(_, d)| **d).map(|(bit, _)| 1usize << bit).sum();
        self.values.get(mask).copied().flatten()
    }

    /// Whether drawing only hashes `seen` accepts can change its value from that with none drawn.
    pub fn moved_by(&self, seen: impl Fn(&String) -> bool) -> bool {
        let unseen: usize = self.hashes.iter().enumerate().filter(|(_, hash)| !seen(hash)).map(|(bit, _)| 1usize << bit).sum();
        (1..self.values.len()).filter(|set| set & unseen == 0).any(|set| self.values[set] != self.values[0])
    }
}

/// What one of a switch's drives is sent at each of its values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weight {
    pub drive: Drive,
    /// `(value, weight)`, in the order of the variable's `values`.
    pub at: Vec<(f64, f64)>,
}

/// Where a variable's value is written, rather than tested.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Drive {
    /// A framework's shape-key value, for the key id set before it.
    ShapeKey(u32),
    /// A framework's mesh scale.
    MeshScale,
    /// A shader parameter, `x87`.
    Shader,
    /// Key `n` of a pass of the mod's own whose keys a proven kind reads, placed once its mesh's batches are.
    OwnKey(u32),
}
