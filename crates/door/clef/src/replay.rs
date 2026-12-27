// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Controls of separately opened folders replayed in one loader order.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use key_chord::named;
use serde::{Deserialize, Serialize};
use xxmi_host::{Host, Scene};
use xxmi_logic::expr::Value;
use xxmi_program::Program;
use xxmi_settle::{Fired, Pressing, Stood};

use crate::{Asked, Click, Framework, Key, KeySection, Named};

/// What a mod's keys left.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// What each variable the keys move holds, but those of [`Self::unsaid`].
    pub values: BTreeMap<String, f64>,
    /// The variables the keys move whose value cannot be worked out, as one a clock or a count of frames gives.
    pub unsaid: BTreeSet<String>,
    /// How many key sections of the last press wrote each variable it wrote.
    pub stepped: BTreeMap<String, usize>,
}

/// What clicks and presses are asked of, kept from a [`Whole`](crate::Whole) with the questions it rests on.
#[derive(Debug)]
pub(crate) struct Kept {
    pub(crate) framework: &'static Framework,
    pub(crate) loaded: Vec<String>,
    pub(crate) programs: Vec<Program>,
    /// The inis these are read beside, by path, once an interaction is asked for.
    pub(crate) others: OnceLock<Vec<(String, Program)>>,
    pub(crate) asked: Asked,
}

/// A handle to one ini's interactions. It remains valid after its session is forgotten.
#[derive(Clone, Debug)]
pub struct Control {
    pub(crate) set: Arc<Kept>,
    pub(crate) at: usize,
}

impl Control {
    fn ini(&self) -> (&str, &Program) {
        (&self.set.loaded[self.at], &self.set.programs[self.at])
    }

    /// Key declarations from one text without executing its commands. None if over budget.
    pub fn declarations(text: &str) -> Option<Vec<KeySection>> {
        xxmi_gathered::bounded(|| {
            let program = Program::read(text);
            program.keys().iter().map(|k| xxmi_stated::key_section(&program, k)).collect()
        })
    }
}

/// The inis of some controls and those they are read beside, each once, in the loader's order whatever order the
/// controls were given in.
struct Joined<'a> {
    inis: Vec<(&'a str, &'a Program)>,
    asked: Vec<usize>,
}

impl<'a> Joined<'a> {
    fn of(asked: &[&'a Control]) -> Self {
        let mut inis: Vec<(&'a str, &'a Program)> = asked.iter().map(|control| control.ini()).collect();
        inis.extend(asked.iter().filter_map(|control| control.set.others.get()).flatten().map(|(loaded, program)| (loaded.as_str(), program)));
        inis.sort_by_cached_key(|(loaded, _)| xxmi_syntax::link::walked(loaded));
        inis.dedup_by(|a, b| a.0.eq_ignore_ascii_case(b.0));
        let place = |of: &&Control| inis.iter().position(|(loaded, _)| loaded.eq_ignore_ascii_case(of.ini().0)).expect("each is one of them");
        Self { asked: asked.iter().map(place).collect(), inis }
    }

    fn programs(&self) -> Vec<&'a Program> {
        self.inis.iter().map(|(_, program)| *program).collect()
    }

    fn fired(&self, chord: Key) -> Vec<Fired> {
        let inis: Vec<_> = self.inis.iter().map(|(loaded, program)| xxmi_press::Ini { loaded, path: loaded, program }).collect();
        let fired = xxmi_press::pressed(&inis, chord).into_iter().filter(|(ini, _, _)| self.asked.contains(ini));
        fired.map(|(ini, key, back)| Fired { ini, key, back }).collect()
    }
}

/// A run of key presses, shared across every selected ini.
#[derive(Clone)]
pub struct Sequence<'a> {
    of: Arc<Pressed<'a>>,
    now: Stood,
    state: State,
}

struct Pressed<'a> {
    joined: Joined<'a>,
    pressing: Pressing<'a>,
    moved: BTreeMap<String, (usize, String)>,
}

impl<'a> Sequence<'a> {
    /// Start with the inis of `controls` at rest. None if over the work limit.
    pub fn start(controls: &[&'a Control]) -> Option<Self> {
        let framework = controls.first()?.set.framework;
        let joined = Joined::of(controls);
        let (pressing, now) = xxmi_gathered::bounded(|| Pressing::start(framework, joined.programs()))?;
        let of = Pressed { moved: moved(&joined, &pressing), joined, pressing };
        Some(Self { state: of.state(&now), of: Arc::new(of), now })
    }

    /// What the inis hold at the current step.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// Press `chord` once, holding a key's `condition` to the variables `guarding` alone. None if over the work limit,
    /// the sequence left where it stood.
    pub fn press(&mut self, chord: Key, guarding: &BTreeSet<String>) -> Option<&State> {
        let fired = self.of.joined.fired(chord);
        let mut next = self.now.clone();
        self.now = xxmi_gathered::bounded(|| {
            self.of.pressing.press(&mut next, &fired, guarding);
            next
        })?;
        self.state = self.of.state(&self.now);
        Some(&self.state)
    }
}

impl Pressed<'_> {
    fn state(&self, now: &Stood) -> State {
        let mut state = State::default();
        for (name, (ini, own)) in &self.moved {
            match self.pressing.value(now, *ini, own) {
                Some(Value::Num(value)) => _ = state.values.insert(name.clone(), value),
                Some(_) => _ = state.unsaid.insert(name.clone()),
                None => {}
            }
            let stepped = self.pressing.wrote(now, *ini, own);
            if stepped > 0 {
                state.stepped.insert(name.clone(), stepped);
            }
        }
        state
    }
}

// Each variable the keys write or read to write, by its lowercased name, as the first ini asked whose keys do holds it.
fn moved(joined: &Joined, pressing: &Pressing) -> BTreeMap<String, (usize, String)> {
    let mut out = BTreeMap::new();
    for writes in [true, false] {
        for &at in &joined.asked {
            let moves = pressing.moves(at).into_iter().filter(|(_, _, wrote)| *wrote == writes);
            moves.for_each(|(ini, name, _)| _ = out.entry(name.to_ascii_lowercase()).or_insert((ini, name.to_string())));
        }
    }
    out
}

/// Run each path of clicks from rest. An outer none indicates that the work limit was reached.
pub fn clicks(controls: &[&Control], paths: &[Click<'_>]) -> Option<Vec<Option<[Named; 2]>>> {
    let Some(framework) = controls.first().map(|control| control.set.framework) else { return Some(vec![None; paths.len()]) };
    let joined = Joined::of(controls);
    let programs = joined.programs();
    let click = Key::bare(named("LBUTTON").expect("the loader names the left mouse button"));
    let left = xxmi_gathered::bounded(|| {
        let scenes: Vec<_> = programs.iter().map(|program| Scene::drawing(framework, program)).collect();
        let hosts: Vec<&dyn Host> = scenes.iter().map(|scene| scene as &dyn Host).collect();
        xxmi_settle::clicked(&programs, &hosts, &joined.fired(click), paths)
    })?;
    let asked = |side: Named| joined.asked.iter().map(|&at| side[at].clone()).collect();
    Some(left.into_iter().map(|sides| sides.map(|sides| sides.map(asked))).collect())
}
