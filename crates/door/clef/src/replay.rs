// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Controls of separately opened folders replayed in one loader order.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use xxmi_eval::{Host, Program, Scene, Taken};
use xxmi_press::{Ini, Loaded};
use crate::{Click, Framework, Key, KeySection, Named, State};

/// A handle to one ini's interactions. It remains valid after its session is forgotten.
#[derive(Clone, Debug)]
pub struct Control {
    pub(crate) set: Arc<crate::asks::Kept>,
    pub(crate) at: usize,
}

impl Control {
    fn program(&self) -> &Program { &self.set.programs[self.at] }

    /// The controls of an isolated text. Returns none when the reading exceeds Clef's work limit.
    pub fn isolated(text: &str) -> Option<Self> {
        xxmi_gathered::bounded(|| {
            let set = crate::asks::Kept { programs: vec![Program::read(text)], keys: vec![BTreeMap::new()], asked: Default::default() };
            Self { set: Arc::new(set), at: 0 }
        })
    }

    /// The key sections in declaration order, including quiet keys.
    pub fn keys(&self) -> Vec<KeySection> {
        self.program().keys().iter().map(|key| KeySection::of(self.program(), key)).collect()
    }
}

/// One participating ini, with its load name and the spelling of its variables in the joint selection.
pub struct Participant<'a> {
    pub loaded: &'a str,
    pub path: &'a str,
    pub control: &'a Control,
}

/// A run of key presses, shared across every selected ini.
#[derive(Clone)]
pub struct Sequence<'a> {
    inis: Vec<Ini<'a>>,
    taken: Vec<&'a BTreeMap<String, Vec<Taken>>>,
    now: Loaded,
}

impl<'a> Sequence<'a> {
    /// Start with the participating inis as declared.
    pub fn start(parts: &[Participant<'a>]) -> Self {
        let inis: Vec<_> = parts.iter().map(|p| Ini { loaded: p.loaded, path: p.path, program: p.control.program() }).collect();
        let taken: Vec<_> = parts.iter().map(|p| &p.control.set.keys[p.control.at]).collect();
        let now = Loaded::declared(&inis, &taken);
        Self { inis, taken, now }
    }

    /// Values and counts of writes at the current step.
    pub fn state(&self) -> State { State::of(&self.now) }

    /// Advance the sequence once, respecting the guards on the named variables.
    pub fn press(&mut self, chord: Key, guarding: &BTreeSet<String>) -> State {
        xxmi_press::pressed(&self.inis, &self.taken, chord, &mut self.now, &|v| !guarding.contains(v));
        self.state()
    }
}

/// Run each path of clicks from rest. An outer none indicates that the work limit was reached.
pub fn clicks(framework: &Framework, controls: &[&Control], paths: &[Click<'_>]) -> Option<Vec<Option<[Named; 2]>>> {
    xxmi_gathered::bounded(|| {
        let programs: Vec<_> = controls.iter().map(|c| c.program()).collect();
        clicked(framework, &programs, paths)
    })
}

pub(crate) fn clicked(framework: &Framework, programs: &[&Program], paths: &[Click<'_>]) -> Vec<Option<[Named; 2]>> {
    let scenes: Vec<_> = programs.iter().map(|p| Scene::drawing(framework, p)).collect();
    let hosts: Vec<&dyn Host> = scenes.iter().map(|s| s as &dyn Host).collect();
    let pressed: Vec<_> = programs.iter().map(|p| xxmi_press::clicked(p)).collect();
    xxmi_settle::clicked(programs, &hosts, &pressed, paths)
}
