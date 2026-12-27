// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What kind each variable of a mod is, decided by what writes it and never by
//! its name, and which of them are the [`Inputs`]
//! `xxmi-eval` runs a mod's inis over.
//!
//! Static: a walk of every section in the context of what calls it, and no run of the program. A mod's inis are read
//! together, so a menu in one file and the model it switches in another meet under one name.

use serde::{Deserialize, Serialize};

use std::collections::BTreeSet;

use fx_hash::FxMap;
use xxmi_fate::Read;
use xxmi_program::{is_local, is_parameter, Program};
use xxmi_menu::Clicks;
use xxmi_framework_table::Framework;
use xxmi_host::{Host, Scene, Weighs};
use xxmi_given::Inputs;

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
    kinds_beside(programs, &Scene::at_rest(framework), &BTreeSet::new())
}

/// [`clicked`] with each ini param of a lane of `lanes` a write of a key of the mod's own pass ([`Drive::OwnKey`]), and
/// each variable of a namespace of `theirs`, lowercased, another mod's: the host's, whatever a program declaring it does.
pub fn clicked_laned(framework: &Framework, programs: &[&Program], lanes: &[(String, Weighs)], theirs: &BTreeSet<String>) -> (Vec<Variable>, Vec<Clicks>) {
    kinds_beside(programs, &Scene::laned(framework, lanes), theirs)
}

fn kinds_beside(programs: &[&Program], host: &dyn Host, theirs: &BTreeSet<String>) -> (Vec<Variable>, Vec<Clicks>) {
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
    let read = xxmi_fate::read_first(&LoadSet { programs, maps: &maps, reach: &reach }, programs.len(), names.len());
    facts.iter_mut().zip(read).for_each(|(facts, read)| facts.reading = read);
    let held = walk::held::held(programs, &maps, names.len());
    let (cursor_locals, clicks) = walk::clicks::mark(programs, &reach, &maps, &mut facts);
    for (at, (((program, pressed), map), locals)) in programs.iter().zip(&pressed).zip(&maps).zip(cursor_locals).enumerate() {
        epochs = walk::Walk::new((at, program), (map, pressed, &held), locals, &mut facts, epochs, host).run();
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

    fn away(&self, q: usize, id: usize) -> Option<(usize, usize)> {
        self.reach[q].runs.get(&id).copied()
    }
}

impl xxmi_fate::Keyed for LoadSet<'_> {
    fn keyed(&self, q: usize, key: usize, at: usize) -> Option<(usize, usize)> {
        self.reach[q].keys.get(&(key, at)).copied()
    }
}

/// The variables a symbolic run is over: every one a press reaches, every `persist` one `[Constants]` alone writes,
/// with the detected, the loader's registry ([`Host::registry`]) and the counters marked.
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
