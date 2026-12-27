// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What kind each variable of a mod is, decided by what writes it and never by
//! its name, and which of them are the [`Inputs`]
//! `xxmi-eval` runs a mod's inis over.
//!
//! Static: a walk of every section in the context of what calls it, and no run of the program. A mod's inis are read
//! together, so a menu in one file and the model it switches in another meet under one name.

use std::collections::BTreeSet;

use fx_hash::FxMap;
use xxmi_answer::stated::Assignments;
use xxmi_fate::Read;
use xxmi_program::{is_local, is_parameter, Program};
use xxmi_menu::Clicks;
use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene, Weighs};
use xxmi_given::Inputs;
pub use xxmi_answer::variable::{Kind, Variable, Sighted, Weight, Drive};

const OVERRIDE: u8 = Class::Geometry as u8 | Class::Texture as u8 | Class::Watcher as u8 | Class::Unshaped as u8;

/// Where a write happens.
#[derive(Clone, Copy)]
enum Class {
    Constants = 1,
    Key = 2,
    Geometry = 4,
    Texture = 8,
    Watcher = 16,
    Present = 32,
    /// A `[ShaderOverride*]`, or a `[TextureOverride*]` that draws with no component or range to match by.
    Unshaped = 64,
}

/// Values past which a counter's domain is left open.
const DOMAIN: usize = 64;

#[derive(Default)]
struct Facts {
    classes: u8,
    assigned: bool,
    read: bool,
    /// Whether a write works out the frame of an animation from `time`, and whether another past `[Constants]` does not.
    clocked: bool,
    unclocked: bool,
    under_cursor: bool,
    clicked: bool,
    /// Whether some write computes it from something, rather than setting a number.
    computed: bool,
    /// Whether something the walk does not follow moves it: a key's value that is not a number, a key's `transition`, a
    /// write in a section no ini here runs.
    open: bool,
    /// The last block whose guards were taken.
    epoch: u32,
    key_values: Vec<f64>,
    constants: Vec<f64>,
    played: Vec<f64>,
    clamps: Vec<f64>,
    compared: Vec<f64>,
    flips: bool,
    counts: bool,
    derived: bool,
    fractional_step: bool,
    step_operands: Vec<u32>,
    guards: Vec<u32>,
    /// Computed from the cursor, anywhere in the file.
    from_cursor: bool,
    reads: Vec<u32>,
    shows_under: bool,
    default: Option<f64>,
    persist: bool,
    reading: Read,
    drives: Vec<Drive>,
    chooses: Vec<Drive>,
    copies: Vec<u32>,
    takes: Vec<walk::within::Take>,
    written: bool,
    cleared: bool,
    unlooked: bool,
    checked: bool,
    unchecked: bool,
}

#[derive(Default, Clone)]
struct Context {
    classes: u8,
    guards: Vec<u32>,
    cursor: bool,
    /// The guards on every path that runs the section; `None` before one does.
    every: Option<Vec<u32>>,
    unlooked: bool,
}

/// Every variable of a mod whose inis are `programs`, sorted by name, loaded by the framework.
pub fn kinds(framework: &Framework, programs: &[&Program]) -> Vec<Variable> {
    clicked(framework, programs).0
}

/// [`kinds`], and beside it what of each program is a click's: the hit tests of the mod's own menu, a click's writes
/// and the keys a click presses. The cursor is read here and nowhere else.
pub fn clicked(framework: &Framework, programs: &[&Program]) -> (Vec<Variable>, Vec<Clicks>) {
    kinds_beside(programs, &Scene::at_rest(framework), &BTreeSet::new(), &mut [])
}

/// [`clicked`] with each ini param of a lane of `lanes` a write of a key of the mod's own pass ([`Drive::OwnKey`]), and
/// each variable of a namespace of `theirs`, lowercased, another mod's: the host's, whatever a program declaring it does.
/// Fill `assignments` for the requested prefix of programs. Pass an empty slice for draws alone.
pub fn clicked_laned(framework: &Framework, programs: &[&Program], lanes: &[(String, Weighs)], theirs: &BTreeSet<String>, assignments: &mut [Assignments]) -> (Vec<Variable>, Vec<Clicks>) {
    kinds_beside(programs, &Scene::laned(framework, lanes), theirs, assignments)
}

fn kinds_beside(programs: &[&Program], host: &dyn Host, theirs: &BTreeSet<String>, assignments: &mut [Assignments]) -> (Vec<Variable>, Vec<Clicks>) {
    let mut epochs = 0;
    let mut ids: FxMap<String, u32> = FxMap::default();
    let mut facts: Vec<Facts> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let mut pressed = vec![Vec::new(); programs.len()];
    let reach = xxmi_program::reaching(programs);
    for &(q, at) in reach.iter().flat_map(|reach| reach.keys.values()) {
        pressed[q].push(at);
    }
    let mut maps: Vec<Vec<u32>> = Vec::with_capacity(programs.len());
    for program in programs {
        let map: Vec<u32> = program
            .index
            .names
            .iter()
            .map(|name| {
                if is_local(name) || is_parameter(name) {
                    return u32::MAX;
                }
                if let Some(&id) = ids.get(name) {
                    return id;
                }
                names.push(name.clone());
                facts.push(Facts::default());
                ids.insert(name.clone(), names.len() as u32 - 1);
                names.len() as u32 - 1
            })
            .collect();
        for (&id, _) in map.iter().zip(&program.persist).filter(|(&id, &persist)| persist && id != u32::MAX) {
            facts[id as usize].persist = true;
        }
        maps.push(map);
    }
    for (name, number) in xxmi_program::declared(programs) {
        if let Some(&id) = ids.get(name) {
            facts[id as usize].default = Some(number);
        }
    }
    let read = xxmi_fate::read_first(&LoadSet { programs, maps: &maps, reach: &reach }, programs.len(), names.len());
    facts.iter_mut().zip(read).for_each(|(facts, read)| facts.reading = read);
    let held = walk::held::held(programs, &maps, &names, theirs);
    let (cursor_locals, clicks) = walk::clicks::mark(programs, &reach, &maps, &mut facts);
    for (at, (((program, pressed), map), locals)) in programs.iter().zip(&pressed).zip(&maps).zip(cursor_locals).enumerate() {
        let walk = walk::Walk::new((at, program), (map, pressed, &held), locals, &mut facts, epochs, host);
        if let Some(out) = assignments.get_mut(at) {
            *out = walk.assignments();
        }
        epochs = walk.run();
    }
    let namespaces: Vec<String> = programs.iter().filter_map(|p| p.namespace()).filter(|ns| !theirs.contains(*ns)).map(str::to_string).collect();
    let mut variables = decide::decide(names, facts, (&namespaces, programs), &|name| host.framework().owns(name));
    patched::mark(programs, &mut variables);
    (variables, clicks)
}

struct LoadSet<'a> {
    programs: &'a [&'a Program],
    maps: &'a [Vec<u32>],
    reach: &'a [xxmi_program::Reach],
}

impl xxmi_fate::Linked for LoadSet<'_> {
    fn program(&self, q: usize) -> &Program {
        self.programs[q]
    }

    fn id(&self, q: usize, slot: usize) -> Option<usize> {
        Some(self.maps[q][slot]).filter(|&id| id != u32::MAX).map(|id| id as usize)
    }

    fn run(&self, q: usize, to: Option<usize>, id: usize) -> Option<(usize, usize)> {
        self.reach[q].run(q, to, id)
    }
}

impl xxmi_fate::Keyed for LoadSet<'_> {
    fn key(&self, q: usize, key: (usize, &xxmi_program::Key), at: usize) -> Option<(usize, usize)> {
        self.reach[q].key(q, key, at)
    }
}

/// The variables a symbolic run is over: every one a press reaches, every `persist` one `[Constants]` alone writes,
/// with the detected, the loader's own and the counters marked.
pub fn inputs(variables: &[Variable], host: &dyn Host) -> Inputs {
    let moved = |v: &&Variable| {
        matches!(v.kind, Kind::Key | Kind::Detected)
            || (v.persist && matches!(v.kind, Kind::Menu | Kind::Slider | Kind::Constant))
    };
    let values = variables
        .iter()
        .filter(moved)
        .map(|v| {
            let mut values = v.values.clone();
            if !values.contains(&v.default) {
                values.push(v.default);
            }
            (v.name.clone(), values)
        })
        .collect();
    let watching = variables.iter().filter(|v| v.kind == Kind::Detected && !v.persist).map(|v| v.name.clone()).collect();
    let hosted = variables
        .iter()
        .filter(|v| host.framework().owns(&v.name))
        .map(|v| v.name.clone())
        .collect();
    let resting = variables.iter().filter(|v| v.kind == Kind::Counter).map(|v| v.name.clone()).collect();
    let framed = variables.iter().filter(|v| v.framed).map(|v| v.name.clone()).collect();
    let copies = variables.iter().filter_map(|v| Some((v.name.clone(), v.copy.clone()?))).collect();
    let scratch = variables
        .iter()
        .filter(|v| v.reading == Read::AfterWrite && !v.persist && !moved(v) && !matches!(v.kind, Kind::Detected | Kind::Host) && !host.framework().owns(&v.name))
        .map(|v| v.name.clone())
        .collect();
    let unread = variables.iter().filter(|v| v.reading == Read::Never && v.kind != Kind::Host && !host.framework().owns(&v.name)).map(|v| v.name.clone()).collect();
    let closed = variables.iter().filter(moved).filter(|v| v.closed && !host.framework().owns(&v.name)).map(|v| v.name.clone()).collect();
    Inputs { values, closed, watching, hosted, resting, framed, copies, scratch, unread, theirs: Default::default(), takes_written: false }
}

mod decide;
mod patched;
mod walk;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod steps_tests;

#[cfg(test)]
mod clicks_tests;

#[cfg(test)]
mod table_tests;

#[cfg(test)]
mod drives_tests;

#[cfg(test)]
mod detected_tests;

#[cfg(test)]
mod scratch_tests;
