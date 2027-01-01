// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The inis of a mod one question is about, loaded together, and what is worked out of them all: their draws, keys,
//! variables and menus. Each list holds an ini's own at the ini's place: the first `own` inis are drawn, the rest read
//! beside them.

use std::collections::{BTreeMap, BTreeSet};

use xxmi_eval::load_set::Worked;
use xxmi_framework_table::Framework;
use xxmi_host::Scene;
use xxmi_kinds::Variable;
use xxmi_menu::Menu;
use xxmi_program::Program;
use xxmi_syntax::{kept::Registered, Document};
use xxmi_world::Asking;

use super::{rested, weighed, Draws, Together};

#[derive(Clone, Copy)]
pub(super) struct Loaded<'a> {
    pub(super) framework: &'a Framework,
    pub(super) sources: &'a [&'a str],
    pub(super) documents: &'a [&'a Document<'a>],
    pub(super) registered: &'a [Registered],
    pub(super) paths: &'a [&'a str],
    pub(super) own: usize,
    pub(super) drawn: &'a BTreeSet<String>,
    pub(super) worked: &'a Worked,
    pub(super) asking: &'a Asking<'a>,
    pub(super) theirs: &'a BTreeSet<String>,
}

type Keyed = (Program, BTreeMap<String, Vec<xxmi_eval::Taken>>);

impl Loaded<'_> {
    pub(super) fn draws(self, programs: Vec<Program>) -> Vec<Draws> {
        self.read(programs, false, &mut []).0
    }

    pub(super) fn together(self, programs: Vec<Program>) -> Together {
        let mut assignments = vec![Default::default(); self.own];
        let (mut draws, programs, mut variables, mut menus) = self.read(programs, true, &mut assignments);
        menus.truncate(self.own);
        for (read, menu) in draws.iter_mut().zip(&menus) {
            read.given_up.extend(menu.given_up.iter().cloned());
            read.given_up.sort_unstable();
            read.given_up.dedup();
        }
        let every: Vec<&Program> = programs.iter().map(|(p, _)| p).collect();
        xxmi_settle::at_rest(self.framework, &every, &mut variables);
        xxmi_settle::weights(self.framework, &every, &mut variables);
        let tagged = every.iter().flat_map(|program| program.tags_tested()).collect();
        let (programs, keys) = programs.into_iter().take(self.own).unzip();
        Together { assignments, draws, keys, programs, variables, menus, tagged }
    }

    fn read(self, programs: Vec<Program>, keyed: bool, assignments: &mut [xxmi_answer::stated::Assignments]) -> (Vec<Draws>, Vec<Keyed>, Vec<Variable>, Vec<Menu>) {
        let (variables, clicks) = weighed::clicked(self, &programs.iter().collect::<Vec<_>>(), assignments);
        let another = |name: &&String| xxmi_syntax::namespace::of_variable(name).is_some_and(|(ns, _)| self.theirs.contains(ns));
        let inputs = xxmi_given::Inputs { theirs: variables.iter().map(|v| &v.name).filter(another).cloned().collect(), ..xxmi_kinds::inputs(&variables, &Scene::at_rest(self.framework)) };
        let ((found, draws), menus) = rested::chosen(self, &programs, keyed, (&variables, &clicks), inputs);
        let mut read = Vec::with_capacity(self.sources.len());
        for (at, (program, conditions)) in programs.into_iter().zip(found).enumerate() {
            let keys = if keyed && at < self.own {
                program.keys().iter().map(|k| (k.section.clone(), conditions.taken(&k.section))).filter(|(_, c)| c.iter().any(|t| !t.guard.is_always() || !t.groups.is_empty() || !t.unsaid.is_empty() || t.on_screen || t.runs)).collect()
            } else {
                BTreeMap::new()
            };
            read.push((program, keys));
        }
        (draws, read, variables, menus)
    }
}
