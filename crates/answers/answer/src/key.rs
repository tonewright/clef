// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a mod's keys do.

use serde::{Deserialize, Serialize};
use xxmi_logic::Condition;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToggleKind {
    /// Writes its values on a press: the loader's default.
    #[default]
    Activate,
    /// Advances one position a press.
    Cycle,
    /// Active only while the key is held.
    Hold,
    /// Writes its values on one press and puts back what they were on the next.
    Toggle,
}

impl ToggleKind {
    /// From a `[Key*]` section's `type =`; a word the loader does not know is its default.
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cycle" => Self::Cycle,
            "hold" => Self::Hold,
            "toggle" => Self::Toggle,
            _ => Self::Activate,
        }
    }
}

/// One `[Key*]` section as it is written: when a press of it is taken and what that writes, the answer's keys say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeySection {
    /// Lowercased.
    pub section: String,
    /// As the ini spells it.
    pub name: String,
    /// The word it goes by.
    pub word: String,
    /// Every `key =`, as written.
    pub keys: Vec<String>,
    /// Every `back =`, as written.
    pub back: Vec<String>,
    /// What a press does.
    pub kind: ToggleKind,
    /// Whether a cycle goes from its last position to its first.
    pub wrap: bool,
    /// Whether a cycle finds its position from the values before it steps.
    pub smart: bool,
    /// Every variable and ini param it moves, with the values it steps through.
    pub lists: Vec<(String, Vec<f64>)>,
    /// How many positions a press steps through.
    pub positions: usize,
    /// The section each position's `run` names, as the ini that holds it spells it.
    pub runs: Vec<Option<String>>,
    /// Whether a position of it runs a list its own ini holds.
    pub runs_a_list: bool,
}

/// A [`Piece`](crate::menu::Piece) spelled: where it holds as a condition, and the values it sets.
pub type Spelled = (Condition, Vec<(String, f64)>);

/// One position of a `[Key*]` with its guard and its pieces spelled as conditions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Taken {
    pub guard: Condition,
    /// Where a press there writes what.
    pub groups: Vec<Vec<Spelled>>,
    pub unsaid: Vec<String>,
    /// Whether its condition reads whether one of the ini's meshes is on screen.
    pub on_screen: bool,
    /// Whether it runs a list the load set holds, or the frame after it writes a preset.
    pub runs: bool,
}
