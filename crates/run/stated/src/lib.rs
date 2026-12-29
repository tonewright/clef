// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What an ini states that no run of it says, read off its program as plain data: its keys, its namespace, what it
//! declares, and what of the game it tests.

use xxmi_framework_table::Framework;
use xxmi_menu::Menu;
use xxmi_program::Program;
use xxmi_syntax::Work;
pub use xxmi_answer::key::KeySection;
pub use xxmi_answer::stated::{Assignments, Stated};

/// What `program`, whose menu is `menu`, states, of a mod made for `framework`.
pub fn stated(framework: &Framework, program: &Program, menu: &Menu, assignments: Assignments) -> Stated {
    let named = |slot: usize| program.index.names[slot].clone();
    Stated {
        assignments,
        namespace: program.namespace().map(str::to_string),
        starts: program.starts().iter().map(|&(slot, number)| (named(slot), number)).collect(),
        keys: program.keys().iter().map(|key| key_section(program, key)).collect(),
        textures_read: program.textures_read(),
        buffers_read: program.buffers_read(),
        fingerprint_queries: program.index.atoms.iter().filter(|atom| atom.contains("->fingerprintdistance(")).cloned().collect(),
        unmatched: program.unmatched(framework.tags()),
        shown_only: program.shown_only(),
        layouts: program.layouts().into_iter().cloned().collect(),
        bindings: program.index.bindings.iter().cloned().collect(),
        computes: !program.index.handed.is_empty() || program.index.passes.iter().any(|pass| pass.work == Work::Dispatch),
        icons: xxmi_menu::icons(menu, program),
    }
}

/// What a single key section declares, with names resolved in its program.
pub fn key_section(program: &Program, key: &xxmi_program::Key) -> KeySection {
    KeySection {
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
