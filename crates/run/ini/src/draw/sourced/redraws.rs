// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draw of the game's own part again, read from what it binds: over the game's
//! streams and state on an index buffer a pass of the mod's own wrote, drawn whole from its first index, that pass's
//! trim of the part; drawn any other way from a copy of the game's index buffer, left out, said.

use std::collections::BTreeMap;

use xxmi_eval::{Binding, Run};

use super::super::{filling, ComponentInfo, DrawCall, GameRange, Redrawn, Slot, Trim, STREAMS};
use super::slots::Known;

type Read<'a> = (Option<usize>, Option<u32>, &'a [Option<u32>; STREAMS]);

const COPIED: &str = "from a copy of its index buffer, through a pass Overtone does not run";

enum Pending {
    Trim(String, u32, u32, bool),
    Left(String),
}

struct Tentative {
    range: GameRange,
    base: Option<i32>,
    always: bool,
    at: std::ops::Range<usize>,
}

#[derive(Default)]
pub(super) struct Redraws {
    out: Redrawn,
    pending: Vec<Pending>,
    tentative: Vec<Tentative>,
}

impl Redraws {
    pub(super) fn read(&mut self, known: &Known<'_>, run: &Run<'_>, call: &DrawCall, (entry, index, vertex): Read<'_>) -> bool {
        let written = match known.held(run, index) {
            Slot::Computed(link) => known.writer_of(entry, &link),
            _ => None,
        };
        let game = || vertex.iter().all(|&at| matches!(known.held(run, at), Slot::Game));
        let pending = match written {
            Some((pass, register)) if game() => match apart(run, call, index) {
                Some(how) => Pending::Left(how),
                None => Pending::Trim(pass, register, call.count, known.conditions.condition(&run.when).is_always()),
            },
            _ if copied_from_game(run, index, known.filled) => Pending::Left(String::from(COPIED)),
            _ => return false,
        };
        self.pending.push(pending);
        true
    }

    pub(super) fn settle(&mut self, component: u32, alone: bool) -> bool {
        let pending = std::mem::take(&mut self.pending);
        if pending.is_empty() {
            return false;
        }
        for read in pending {
            match read {
                Pending::Trim(pass, register, count, always) if always && alone => {
                    let trim = Trim { component, pass, register, count };
                    if !self.out.trims.contains(&trim) {
                        self.out.trims.push(trim);
                    }
                }
                Pending::Trim(pass, ..) => self.left(component, format!("on [{pass}]'s indices only under a condition, which a trim does not follow")),
                Pending::Left(how) => self.left(component, how),
            }
        }
        alone
    }

    fn left(&mut self, component: u32, how: String) {
        if !self.out.left.iter().any(|(had, said)| *had == component && *said == how) {
            self.out.left.push((component, how));
        }
    }

    pub(super) fn game_drawn(known: &Known<'_>, run: &Run<'_>, call: &DrawCall, (index, vertex): (Option<u32>, &[Option<u32>; STREAMS])) -> Option<bool> {
        let game = !call.whole && call.count != 0 && matches!(known.held(run, index), Slot::Game) && vertex.iter().all(|&at| matches!(known.held(run, at), Slot::Game));
        (game && !dressed(run, index)).then(|| known.conditions.condition(&run.when).is_always())
    }

    pub(super) fn tentative(&mut self, call: &DrawCall, always: bool, at: std::ops::Range<usize>) {
        let range = GameRange { component: call.component, first: call.first_index, count: call.count };
        self.tentative.push(Tentative { range, base: call.base_vertex, always, at });
    }

    pub(super) fn game_ranges<T>(&mut self, out: &mut Vec<DrawCall>, at: &mut Vec<T>) {
        let tentative = std::mem::take(&mut self.tentative);
        let theirs = |i: usize| tentative.iter().any(|t| t.at.contains(&i));
        let own: Vec<u32> = out.iter().enumerate().filter(|&(i, c)| !theirs(i) && c.source.index.is_some() && c.shaded.is_none()).map(|(_, c)| c.component).collect();
        let mut gone: Vec<usize> = Vec::new();
        for t in tentative.into_iter().filter(|t| own.contains(&t.range.component)) {
            gone.extend(t.at);
            match (t.base, t.always) {
                (Some(0), true) if !self.out.game_ranges.contains(&t.range) => self.out.game_ranges.push(t.range),
                (Some(0), true) => {}
                (Some(0), false) => self.left(t.range.component, String::from("on its own indices only under a condition, which the game's draw does not follow")),
                (base, _) => self.left(t.range.component, format!("on its own indices at {}, where the game's draw is at its own", base.map_or_else(|| String::from("a base vertex it computes"), |base| format!("base vertex {base}")))),
            }
        }
        gone.sort_unstable();
        gone.dedup();
        for i in gone.into_iter().rev() {
            out.remove(i);
            at.remove(i);
        }
    }

    pub(super) fn done(self) -> Redrawn {
        self.out
    }
}

pub(in super::super) fn claimed(redrawn: &mut Redrawn, components: &[ComponentInfo]) {
    let ranges = std::mem::take(&mut redrawn.game_ranges);
    for one in ranges {
        let claim = components.iter().find(|c| c.id == one.component).map(|c| (c.match_first_index, c.match_index_count));
        match claim {
            Some((first, count)) if count != 0 && one.first >= first && u64::from(one.first) + u64::from(one.count) <= u64::from(first) + u64::from(count) => redrawn.game_ranges.push(one),
            _ => redrawn.left.push((one.component, format!("on its own indices {} to {}, outside the range its override claims", one.first, u64::from(one.first) + u64::from(one.count)))),
        }
    }
    let trims = std::mem::take(&mut redrawn.trims);
    for trim in &trims {
        let others: Vec<String> = trims.iter().filter(|other| other.component == trim.component && other.pass != trim.pass).map(|other| format!("[{}]", other.pass)).collect();
        let claim = components.iter().find(|c| c.id == trim.component).map_or(0, |c| c.match_index_count);
        let how = match () {
            _ if !others.is_empty() => format!("on [{}]'s indices and on those of {}, where one trim is drawn", trim.pass, others.join(", ")),
            _ if claim == 0 => format!("on [{}]'s indices, where its override states no `match_index_count` for the kept draw", trim.pass),
            _ if claim != trim.count => format!("on {} of [{}]'s indices, where its override claims {claim}", trim.count, trim.pass),
            _ => {
                redrawn.trims.push(trim.clone());
                continue;
            }
        };
        redrawn.left.push((trim.component, how));
    }
}

fn apart(run: &Run<'_>, call: &DrawCall, index: Option<u32>) -> Option<String> {
    if (call.first_index, call.base_vertex) != (0, Some(0)) {
        let base = call.base_vertex.map_or_else(|| String::from("a base vertex it computes"), |base| format!("base vertex {base}"));
        return Some(format!("on a pass's indices from index {} at {base}, where a trim is drawn whole at the game's", call.first_index));
    }
    let own = |&(slot, ref held): &(u32, Binding<'_>)| Some(slot) != index && !matches!(held, Binding::Game | Binding::Saved(..) | Binding::Merged { .. });
    (!run.shaders.is_empty() || run.bound.iter().any(own)).then(|| String::from("on a pass's indices with shaders, textures or constants of the mod's bound"))
}

impl Known<'_> {
    fn writer_of(&self, entry: Option<usize>, link: &str) -> Option<(String, u32)> {
        let wanted = xxmi_program::across(self.namespace, link);
        self.conditions.written_by(entry).find_map(|(pass, bound)| {
            let number = |register| xxmi_syntax::slot(register).and_then(|(_, number)| number);
            let register = bound.into_iter().filter(|(_, resource)| xxmi_program::across(self.namespace, resource) == wanted).find_map(|(register, _)| number(register))?;
            Some((pass.to_string(), register))
        })
    }
}

fn dressed(run: &Run<'_>, index: Option<u32>) -> bool {
    !run.shaders.is_empty() || run.bound.iter().any(|(slot, held)| Some(*slot) != index && !matches!(held, Binding::Game | Binding::Saved(..) | Binding::Merged { .. } | Binding::Kept(..)))
}

fn copied_from_game(run: &Run<'_>, slot: Option<u32>, filled: &BTreeMap<String, String>) -> bool {
    let Some((_, Binding::Resource(name))) = slot.and_then(|slot| run.bound.iter().find(|(had, _)| *had == slot)) else { return false };
    filling(name, filled).any(|at| at == "ib")
}

#[cfg(test)]
#[path = "redraws_tests.rs"]
mod tests;
