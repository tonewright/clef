// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to a draw told apart by what one reading of them takes, so ways that hold it alike are read once.

use std::hash::BuildHasher;

use fx_hash::{FxBuild, FxMap};
use xxmi_eval::{Binding, Param, Run, Shader};
use xxmi_logic::Rows;

type Bound<'c> = Vec<(u32, Option<Binding<'c>>)>;

pub(super) struct Held<'r, 'c> {
    bound: Bound<'c>,
    wrote: &'r [(u32, usize)],
    swaps: &'r [(u32, u32)],
    shaders: &'r [&'c Shader],
    params: &'r [(&'c str, Rows<Param<'c>>)],
    own: bool,
}

impl<'r, 'c> Held<'r, 'c> {
    pub(super) fn whole(run: &'r Run<'c>, sheet: &mut dyn FnMut(u32, &Binding<'c>) -> bool) -> Self {
        let bound = run.bound.iter().map(|(slot, held)| (*slot, (!sheet(*slot, held)).then_some(*held))).collect();
        Held { bound, wrote: &run.wrote, swaps: &[], shaders: &run.shaders, params: &run.params, own: false }
    }

    pub(super) fn streams(run: &'r Run<'c>, stream: &dyn Fn(u32) -> bool) -> Self {
        Held { bound: bound(run, stream), wrote: &[], swaps: &[], shaders: &[], params: &[], own: false }
    }

    pub(super) fn shaded(run: &'r Run<'c>, stream: &dyn Fn(u32) -> bool, sheet: &mut dyn FnMut(u32, &Binding<'c>) -> bool) -> Self {
        let whole = Self::whole(run, sheet);
        Held { bound: whole.bound.into_iter().filter(|(slot, _)| !stream(*slot)).collect(), wrote: &[], ..whole }
    }

    pub(super) fn worn(run: &'r Run<'c>, follows: &dyn Fn(u32) -> bool, own: bool) -> Self {
        let wrote = |slot: u32| run.wrote.iter().any(|(had, _)| *had == slot);
        Held { bound: bound(run, &|slot| follows(slot) || wrote(slot)), wrote: &run.wrote, swaps: &run.swaps, shaders: &[], params: &[], own }
    }

    fn key(&self) -> u64 {
        let shaders: Vec<*const Shader> = self.shaders.iter().map(|shader| std::ptr::from_ref(*shader)).collect();
        FxBuild::default().hash_one((&self.bound, self.wrote, self.swaps, shaders, self.own))
    }

    fn alike(&self, other: &Self) -> bool {
        let shaders = self.shaders.len() == other.shaders.len() && self.shaders.iter().zip(other.shaders).all(|(a, b)| std::ptr::eq(*a, *b));
        shaders && self.bound == other.bound && (self.wrote, self.swaps, self.own) == (other.wrote, other.swaps, other.own) && self.params == other.params && signs(self.params).eq(signs(other.params))
    }
}

fn bound<'c>(run: &Run<'c>, read: &dyn Fn(u32) -> bool) -> Bound<'c> {
    run.bound.iter().filter(|(slot, _)| read(*slot)).map(|(slot, held)| (*slot, Some(*held))).collect()
}

// A parameter is told as it was worked out, and `-0` equals `0`.
fn signs<'p>(params: &'p [(&str, Rows<Param>)]) -> impl Iterator<Item = bool> + 'p {
    params.iter().flat_map(|(_, rows)| rows.rows()).map(|(_, param)| match param {
        Param::Number(n) | Param::Time(n) => n.is_sign_negative(),
        _ => false,
    })
}

pub(super) struct Alike<'r, 'c, T> {
    seen: FxMap<u64, Vec<(Held<'r, 'c>, usize)>>,
    read: Vec<T>,
}

impl<'r, 'c, T> Alike<'r, 'c, T> {
    pub(super) fn new() -> Self {
        Alike { seen: FxMap::default(), read: Vec::new() }
    }

    pub(super) fn once(&mut self, held: Held<'r, 'c>, read: impl FnOnce() -> T) -> usize {
        let alike = self.seen.entry(held.key()).or_default();
        alike.iter().find(|(had, _)| had.alike(&held)).map(|&(_, at)| at).unwrap_or_else(|| {
            alike.push((held, self.read.len()));
            self.read.push(read());
            self.read.len() - 1
        })
    }
}

impl<T> std::ops::Index<usize> for Alike<'_, '_, T> {
    type Output = T;

    fn index(&self, at: usize) -> &T {
        &self.read[at]
    }
}

#[cfg(test)]
mod tests;
