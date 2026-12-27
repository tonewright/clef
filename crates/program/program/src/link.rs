// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis as one load set: the section another of them holds that a `run` reaches, and the name each variable
//! and binding goes by across them, as the loader registers them.

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::link::registered_name;

use crate::{across, Key, Lowered, Program, Stmt};

/// What each `run` of a program reaches in another program of its load set: by statement, and by a key's position.
#[derive(Clone, Default, PartialEq)]
pub struct Reach {
    /// By statement, the program and its section.
    pub runs: FxMap<usize, (usize, usize)>,
    /// By a key and one of its positions, the program and section its `run` reaches.
    pub keys: FxMap<(usize, usize), (usize, usize)>,
}

impl Reach {
    /// The program and section the statement `id` of the program `home` runs, `to` where that is its own.
    pub fn run(&self, home: usize, to: Option<usize>, id: usize) -> Option<(usize, usize)> {
        to.map(|to| (home, to)).or_else(|| self.runs.get(&id).copied())
    }

    /// The program and section `key`, the `k`th of the program `home`, runs at position `at`.
    pub fn key(&self, home: usize, (k, key): (usize, &Key), at: usize) -> Option<(usize, usize)> {
        xxmi_cycle::entry_at(&key.runs, at).flatten().map(|to| (home, to)).or_else(|| self.keys.get(&(k, at)).copied())
    }

    /// Whether no `run` reaches another program.
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty() && self.keys.is_empty()
    }

    /// The program each `run` and each key position reaches.
    pub fn reached(&self) -> impl Iterator<Item = usize> + '_ {
        self.runs.values().chain(self.keys.values()).map(|&(q, _)| q)
    }

    /// The same reach, each program renumbered by `at`.
    pub fn within(&self, at: impl Fn(usize) -> usize) -> Self {
        let runs = self.runs.iter().map(|(&id, &(q, section))| (id, (at(q), section))).collect();
        let keys = self.keys.iter().map(|(&position, &(q, section))| (position, (at(q), section))).collect();
        Self { runs, keys }
    }
}

/// The draws of the program `home` a `[CustomShader*]` of any of `programs` that sets a shader or a state reaches: one
/// line drawn both in that shader and out of it is two draws.
pub fn shaded(programs: &[&Program], reach: impl Fn(usize, Option<usize>, usize) -> Option<(usize, usize)>, home: usize) -> FxSet<usize> {
    let sections = programs.iter().enumerate().flat_map(|(q, program)| program.sections.iter().enumerate().map(move |(at, section)| (q, at, section)));
    let mut ways: Vec<(usize, usize)> = sections.filter(|(.., section)| !section.shading.is_empty()).map(|(q, at, _)| (q, at)).collect();
    let mut seen: FxSet<(usize, usize)> = ways.iter().copied().collect();
    let mut draws = FxSet::default();
    while let Some((q, at)) = ways.pop() {
        Stmt::each(&programs[q].sections[at].body, &mut |stmt| match stmt {
            Stmt::Run { to, id, .. } => ways.extend(reach(q, *to, *id).filter(|to| seen.insert(*to))),
            Stmt::Line { id, draws: true, .. } if q == home => _ = draws.insert(*id),
            _ => {}
        });
    }
    draws
}

/// For each program, what its `run`s of sections it does not hold reach in another program.
pub fn reaching(programs: &[&Program]) -> Vec<Reach> {
    if programs.len() < 2 {
        return programs.iter().map(|_| Reach::default()).collect();
    }
    let mut registered: FxMap<Vec<u8>, (usize, usize)> = FxMap::default();
    for (q, program) in programs.iter().enumerate() {
        let space = program.namespace().unwrap_or("").as_bytes();
        for (name, &at) in &program.index.sections {
            registered.entry(registered_name(name.as_bytes(), space)).or_insert((q, at));
        }
    }
    let reach = |p: usize, program: &Program| -> Reach {
        let space = program.namespace().unwrap_or("").as_bytes();
        let held = |target: &String| {
            let found = [registered_name(target.as_bytes(), space), target.as_bytes().to_vec()].into_iter().find_map(|key| registered.get(&key).copied());
            found.filter(|&(q, _)| q != p)
        };
        let runs = program.elsewhere.iter().filter_map(|(&id, target)| Some((id, held(target)?))).collect();
        let positions = program.keys().iter().enumerate().flat_map(|(k, key)| (0..key.positions()).map(move |at| ((k, at), xxmi_cycle::entry_at(&key.away, at).flatten())));
        let keys = positions.filter_map(|(at, target)| Some((at, held(&target?)?))).collect();
        Reach { runs, keys }
    };
    programs.iter().enumerate().map(|(p, program)| reach(p, program)).collect()
}

/// The name a variable goes by across the load set, where it is one across the inis: a namespaced one, or an ini
/// parameter, which the loader holds once.
pub fn shared_variable(program: &Lowered, slot: usize) -> Option<&str> {
    Some(program.index.names[slot].as_str()).filter(|name| name.starts_with('\\') || crate::is_parameter(name))
}

/// The name a binding goes by across the load set, by [`across`].
pub fn shared_binding(program: &Lowered, at: usize) -> String {
    across(program.namespace(), &program.index.bindings[at])
}

/// Each statement's line in its ini, `usize::MAX` for none.
pub fn lines_of(program: &Lowered) -> Vec<usize> {
    let mut out = vec![usize::MAX; program.index.statements];
    for (line, &id) in program.index.lines.iter().enumerate().rev() {
        if id != u32::MAX {
            out[id as usize] = line;
        }
    }
    out
}
