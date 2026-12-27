// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The runs of an ini, one for each shader it tells apart, side by side: a section is run once for all that enter it
//! alike, in that frame or one after ([`Lanes`]). Each part of a mesh is tried so under each shader its conditions tell
//! from the rest, and drawn by the one that wears most of its sheets ([`chosen`]).

use std::collections::BTreeMap;

use fx_hash::FxMap;
use xxmi_bound::{Shot, When};
use xxmi_host::filters::Pinned;
use xxmi_logic::expr::Value;
use xxmi_program::{Filters, Program};

mod cells;
mod lanes;
mod met;
mod pick;

pub use cells::Cells;
pub use lanes::{Done, Held, Lane, Lanes, Runs, Section};
pub use met::{Asked, Met};
pub use pick::{chosen, At, Read};

/// A draw: the entry and the statement, and those of another ini that made it.
pub type Key = (usize, u32, u32);

/// What one section did, tried under one shader.
#[derive(Default)]
pub struct Trial {
    /// Its draws.
    pub shots: FxMap<Key, Vec<Shot>>,
    /// When each of its statements ran.
    pub ran: FxMap<usize, When>,
}

/// What every section did under each shader its part may be drawn by.
#[derive(Default)]
pub struct Tried {
    /// Each trial made.
    pub trials: Vec<Trial>,
    /// By the part, then by its choice of [`choices`], the trials that make up what the part does.
    pub of: Vec<Vec<Vec<usize>>>,
}

/// What a part does under one shader.
#[derive(Default, PartialEq)]
pub struct Part<'a> {
    shots: BTreeMap<Key, Vec<&'a Shot>>,
    ran: BTreeMap<usize, When>,
}

impl Tried {
    /// What `part` does, once for the choices that do the same, and which of those each choice does; none where every
    /// choice does the same.
    pub fn parts(&self, part: usize) -> Option<(Vec<Part<'_>>, Vec<usize>)> {
        let mut apart: Vec<&[usize]> = Vec::new();
        let mut of = Vec::with_capacity(self.of[part].len());
        for trials in &self.of[part] {
            of.push(apart.iter().position(|had| had == trials).unwrap_or(apart.len()));
            if of.last() == Some(&apart.len()) {
                apart.push(trials);
            }
        }
        (apart.len() > 1).then(|| (apart.iter().map(|trials| Part::of(trials.iter().map(|&at| &self.trials[at]))).collect(), of))
    }
}

impl<'a> Part<'a> {
    fn of(trials: impl Iterator<Item = &'a Trial>) -> Self {
        let mut out = Self::default();
        for trial in trials {
            for (key, shots) in &trial.shots {
                let had = out.shots.entry(*key).or_default();
                had.retain(|had| !shots.contains(had));
                had.extend(shots);
            }
            for (&at, when) in &trial.ran {
                out.ran.entry(at).and_modify(|had| *had = had.or(when)).or_insert_with(|| when.clone());
            }
        }
        out
    }
}

// Past these, each register more leaves its tag as unknown as one the game alone tells, so what it decides may happen.
const WAYS: usize = 1 << 10;

/// What each part of `home` may be drawn under, by the order of its [`entry_sets`](xxmi_host::filters::entry_sets), the
/// shader no tag names first: each shader that `near`, it and those it runs, tag and test, and each tag of a register the
/// facts leave open.
pub fn choices(home: &Program, near: &[&Program], under: &Filters) -> Vec<Vec<Pinned>> {
    let tagged = |tags: &dyn Fn(&Program) -> Vec<f64>| near.iter().flat_map(|program| tags(program)).fold(under.shader_base().to_vec(), |mut all, value| {
        if !all.contains(&value) {
            all.push(value);
        }
        all
    });
    let (shader, vertex) = (tagged(&|program| program.shader_filters().to_vec()), tagged(&|program| program.vertex_filters()));
    std::iter::once(None)
        .chain(home.ranges().into_iter().map(Some))
        .map(|entry| {
            let mut open: Vec<(String, Vec<f64>)> = vec![(String::from("ps"), shader.clone())];
            if vertex.len() > under.shader_base().len() {
                open.push((String::from("vs"), vertex.clone()));
            }
            open.extend(entry.map(|range| home.open_atoms(under, range)).unwrap_or_default());
            open.iter().fold(vec![Vec::new()], |sets: Vec<Pinned>, (name, values)| {
                if sets.len() * values.len() > WAYS {
                    return sets;
                }
                sets.iter().flat_map(|set| values.iter().map(move |&value| [set.clone(), vec![(name.clone(), Value::Num(value))]].concat())).collect()
            })
        })
        .collect()
}
