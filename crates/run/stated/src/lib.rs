// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini states that no run of it says, read off its program as plain data: its keys, its namespace, what it
//! declares, and what of the game it tests.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use xxmi_framework_table::Framework;
use xxmi_menu::{Icon, Menu};
use xxmi_program::{LayoutOverride, Program, ToggleKind, Unmatched};
use xxmi_syntax::Work;

/// What one ini states, its variables named as the mod reads them.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stated {
    /// The namespace it declares, as the loader keys it.
    pub namespace: Option<String>,
    /// Each variable `[Constants]` declares at a number, in file order.
    pub starts: Vec<(String, f64)>,
    /// Every `[Key*]` section, in file order.
    pub keys: Vec<KeySection>,
    /// The pixel-stage texture registers its conditions read, by tag or by format.
    pub textures_read: Vec<u32>,
    /// The pixel-stage constant buffer registers its conditions read.
    pub buffers_read: Vec<u32>,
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

/// One `[Key*]` section as it is written: when a press of it is taken and what that writes, the answer's keys say.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeySection {
    /// Lowercased.
    pub section: String,
    /// As the ini spells it.
    pub name: String,
    /// The word it goes by ([`xxmi_program::Key::word`]).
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

impl Stated {
    /// What `program`, whose menu is `menu`, states, of a mod made for `framework`.
    pub fn of(framework: &Framework, program: &Program, menu: &Menu) -> Self {
        let named = |slot: usize| program.index.names[slot].clone();
        Self {
            namespace: program.namespace().map(str::to_string),
            starts: program.constants().map(|(slot, number)| (named(slot), number)).collect(),
            keys: program.keys().iter().map(|key| KeySection::of(program, key)).collect(),
            textures_read: program.textures_read(),
            buffers_read: program.buffers_read(),
            unmatched: program.unmatched(xxmi_host::filters::filters(Some(framework))),
            shown_only: program.shown_only(),
            layouts: program.layouts().into_iter().cloned().collect(),
            bindings: program.index.bindings.iter().cloned().collect(),
            computes: !program.index.handed.is_empty() || program.index.passes.iter().any(|pass| pass.work == Work::Dispatch),
            icons: menu.icons(program),
        }
    }

    /// The number `[Constants]` declares a variable at, by its name in any namespace.
    pub fn declared(&self, name: &str) -> Option<f64> {
        xxmi_program::declared_among(self.starts.iter().map(|(declared, number)| (declared.as_str(), *number)), name)
    }
}

impl KeySection {
    /// What a single key section declares, with names resolved in its program.
    pub fn of(program: &Program, key: &xxmi_program::Key) -> Self {
        Self {
            section: key.section.clone(),
            name: key.name.clone(),
            word: key.word(program),
            keys: key.keys.clone(),
            back: key.back.clone(),
            kind: key.kind,
            wrap: key.wrap,
            smart: key.smart,
            lists: program.key_lists(key).into_iter().map(|(name, values)| (name.to_string(), values.to_vec())).collect(),
            positions: key.positions(),
            runs: (0..key.runs.len()).map(|at| key.run(at).map(|section| program.index.spelled(section).to_string())).collect(),
            runs_a_list: key.runs_a_list(),
        }
    }
}
