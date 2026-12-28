// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sections a `checktextureoverride` runs in the draw that checks, in the loader's order, and the identity a check gives the game's texture at a slot.

use xxmi_syntax::SectionKind;

use crate::decided::{decided, swaps_under, Decided};
use fx_hash::FxSet;

use crate::{Lowered, Section, Source, Stmt};
use xxmi_facts::Range;

// A texture's 32-bit hash written whole: one written shorter or longer names no texture a check is of.
const HASH_DIGITS: usize = 8;

/// The texture-hash sections a check runs, and the hashes they name.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Checks {
    named: Vec<u32>,
    groups: Vec<(u32, Vec<usize>)>,
    own: Vec<bool>,
    elsewhere: Vec<bool>,
    drawn: Vec<usize>,
    swapped: Vec<(u32, u32)>,
    checked: Vec<u32>,
    rebound: Vec<u32>,
    held: Vec<u32>,
    runnable: Vec<usize>,
}

impl Checks {
    /// The sections a check runs where the draw being entered is `entry`'s, by identity, each identity once in the order
    /// its first section runs.
    pub fn admitted(&self, program: &Lowered, entry: Option<Range>) -> Vec<(u32, Vec<usize>)> {
        let admitted = |sections: &Vec<usize>| -> Vec<usize> { sections.iter().copied().filter(|&at| xxmi_facts::admits(program.sections[at].range, entry)).collect() };
        self.groups.iter().map(|(identity, sections)| (*identity, admitted(sections))).filter(|(_, sections)| !sections.is_empty()).collect()
    }

    /// Every hash a section names, ascending: an identity is its place here plus one, and 0 is a texture none names.
    pub fn named(&self) -> &[u32] {
        &self.named
    }

    /// Whether no section is run by a check: the ini checks nothing, or no hash section writes what enters a draw.
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// Where a texture-hash section's `this` swaps the resource `binding` in for the game's texture at the slot
    /// `checked`, which a check names: pairs of `binding` and the identity of each hash that does, where the ini tests
    /// an identity; empty where none does. None where no check of this ini names the slot, as one of another may.
    pub fn swapping(&self, binding: usize, checked: usize) -> Option<&[(u32, u32)]> {
        self.checked.binary_search(&(checked as u32)).ok()?;
        let from = self.swapped.partition_point(|&(had, _)| had < binding as u32);
        let to = from + self.swapped[from..].partition_point(|&(had, _)| had == binding as u32);
        Some(&self.swapped[from..to])
    }

    /// Whether the `this` of the section `at` a check runs is the draw's: it is bound under a test of a variable the
    /// ini's draws alone set, at more than one number.
    pub fn draws_this(&self, at: usize) -> bool {
        self.drawn.binary_search(&at).is_ok()
    }

    /// Whether the variable in `slot` holds a binding's identity as it was when written.
    pub fn held(&self, slot: usize) -> bool {
        self.held.binary_search(&(slot as u32)).is_ok()
    }

    /// Whether a hash section's `this` swaps a resource in where the ini tests an identity.
    pub fn swaps(&self) -> bool {
        !self.swapped.is_empty()
    }

    /// Whether a line binds something into the resource `binding` (`ResourceX = ref ps-t0`), so it may hold a texture
    /// the game bound rather than only itself.
    pub fn rebound(&self, binding: usize) -> bool {
        self.rebound.binary_search(&(binding as u32)).is_ok()
    }

    /// Every section a check of another ini may run, whatever that one tests.
    pub fn runnable(&self) -> &[usize] {
        &self.runnable
    }

    /// Whether what the sections a check runs write to the variable in `slot` is the draw's, as this ini alone says.
    pub fn decides(&self, slot: usize) -> bool {
        self.own.get(slot).copied().unwrap_or(false) && !self.elsewhere(slot)
    }

    /// Whether anything outside a draw that checks reads or writes the variable in `slot`, or an override that is no
    /// checked section detects it: what a check writes to it is then detection's.
    pub fn elsewhere(&self, slot: usize) -> bool {
        self.elsewhere.get(slot).copied().unwrap_or(false)
    }
}

fn textures<'p>(program: &'p Lowered, objects: &'p FxSet<&str>) -> impl Iterator<Item = (usize, u32, &'p Section)> {
    let sections = program.sections.iter().enumerate().filter(|(_, section)| section.kind == SectionKind::TextureOverride);
    sections.filter_map(|(at, section)| {
        let hash = section.hash().filter(|hash| hash.len() == HASH_DIGITS && !objects.contains(hash))?;
        Some((at, u32::from_str_radix(hash, 16).ok()?, section))
    })
}

pub(crate) fn checks(program: &Lowered) -> Checks {
    let objects = program.geometry_hashes();
    let runnable = textures(program, &objects).filter(|(.., section)| !section.geometry).map(|(at, ..)| at).collect();
    if !program.sections.iter().any(|section| checks_here(&section.body)) {
        return Checks { elsewhere: crate::decided::decided(program, &[]).elsewhere, rebound: rebound(program), runnable, ..Checks::default() };
    }
    let (swaps, checked) = swapped(program);
    let mut found: Vec<((i32, &str), u32, usize)> = Vec::new();
    let mut gated: Vec<((i32, &str), u32, usize)> = Vec::new();
    for (at, hash, section) in textures(program, &objects) {
        let one = (section.order(), hash, at);
        if swaps_under(program, &section.body, &|_| true, (false, 0)) {
            gated.push(one);
        }
        if enters(&section.body, program, &|_| true, 0) {
            found.push(one);
        }
    }
    let told = drawn(program, &found, &gated);
    found.extend(gated.into_iter().filter(|&(.., at)| told.binary_search(&at).is_ok()));
    found.sort();
    found.dedup();
    let tested = !swaps.is_empty() && program.index.atoms.iter().any(|atom| crate::same::same_of(atom).is_some());
    let mut drawn: Vec<u32> = objects.iter().filter_map(|object| u32::from_str_radix(object, 16).ok()).collect();
    drawn.sort_unstable();
    let mut named: Vec<u32> = found.iter().map(|&(_, hash, _)| hash).chain(swaps.iter().map(|&(_, hash)| hash).filter(|hash| tested && drawn.binary_search(hash).is_err())).collect();
    named.sort_unstable();
    named.dedup();
    let identity = |hash: u32| named.binary_search(&hash).map_or(0, |at| at as u32 + 1);
    let mut swapped: Vec<(u32, u32)> = swaps.iter().map(|&(binding, hash)| (binding, identity(hash))).filter(|&(_, identity)| identity != 0).collect();
    swapped.sort_unstable();
    swapped.dedup();
    let sections: Vec<(u32, usize)> = found.iter().map(|&(_, hash, at)| (identity(hash), at)).collect();
    let Decided { own, elsewhere, .. } = decided(program, &sections.iter().map(|&(_, at)| at).collect::<Vec<_>>());
    let decides = |slot: usize| own[slot] && !elsewhere[slot];
    let sections = sections.into_iter().filter(|&(_, at)| told.binary_search(&at).is_ok() || enters(&program.sections[at].body, program, &decides, 0));
    let mut groups: Vec<(u32, Vec<usize>)> = Vec::new();
    let mut place: fx_hash::FxMap<u32, usize> = fx_hash::FxMap::default();
    for (identity, at) in sections {
        let next = groups.len();
        match *place.entry(identity).or_insert(next) {
            had if had < next => groups[had].1.push(at),
            _ => groups.push((identity, vec![at])),
        }
    }
    Checks { named, groups, own, elsewhere, drawn: told, swapped, checked, rebound: rebound(program), held: held(program), runnable }
}

fn drawn(program: &Lowered, found: &[((i32, &str), u32, usize)], gated: &[((i32, &str), u32, usize)]) -> Vec<usize> {
    if gated.is_empty() {
        return Vec::new();
    }
    let told = decided(program, &found.iter().chain(gated).map(|&(.., at)| at).collect::<Vec<_>>()).drawn;
    let mut out: Vec<usize> = gated.iter().map(|&(.., at)| at).filter(|&at| swaps_under(program, &program.sections[at].body, &|slot| told.get(slot).copied().unwrap_or(false), (false, 0))).collect();
    out.sort_unstable();
    out
}

fn held(program: &Lowered) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for section in &program.sections {
        Stmt::each(&section.body, &mut |stmt| {
            if let Stmt::Set { slot, value: Some(value), .. } = stmt {
                if matches!(program.nodes[value.0 as usize], xxmi_logic::expr::Node::Atom(atom) if crate::held_of(&program.index.atoms[atom as usize]).is_some()) {
                    out.push(*slot as u32);
                }
            }
        });
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn rebound(program: &Lowered) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::new();
    for section in &program.sections {
        Stmt::each(&section.body, &mut |stmt| {
            if let Stmt::Bind { to, .. } = stmt {
                out.push(*to);
            }
        });
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn swapped(program: &Lowered) -> (Vec<(u32, u32)>, Vec<u32>) {
    let (mut swapped, mut checked): (Vec<(u32, u32)>, Vec<u32>) = (Vec::new(), Vec::new());
    if let Some(this) = program.index.this {
        for section in program.sections.iter().filter(|s| s.kind == SectionKind::TextureOverride) {
            let Some(hash) = section.hash().filter(|h| h.len() == HASH_DIGITS).and_then(|h| u32::from_str_radix(h, 16).ok()) else { continue };
            handed(program, &section.body, this, 0, &mut |resource| swapped.push((resource, hash)));
        }
    }
    program.sections.iter().for_each(|s| targets(&s.body, &mut checked));
    swapped.sort_unstable();
    swapped.dedup();
    checked.sort_unstable();
    checked.dedup();
    (swapped, checked)
}

fn handed(program: &Lowered, body: &[Stmt], this: u32, depth: usize, out: &mut dyn FnMut(u32)) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, inner)| handed(program, inner, this, depth, out)),
            Stmt::Bind { to, from: Source::Binding(from), .. } if *to == this => out(*from),
            Stmt::Run { to: Some(at), .. } if depth < crate::DEPTH => handed(program, &program.sections[*at].body, this, depth + 1, out),
            _ => {}
        }
    }
}

fn targets(body: &[Stmt], out: &mut Vec<u32>) {
    Stmt::each(body, &mut |stmt| if let Stmt::Check { target, .. } = stmt { out.push(*target) });
}

fn checks_here(body: &[Stmt]) -> bool {
    Stmt::any(body, &|stmt| matches!(stmt, Stmt::Check { .. }))
}

fn enters(body: &[Stmt], program: &Lowered, set: &dyn Fn(usize) -> bool, depth: usize) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => arms.iter().any(|(_, inner)| enters(inner, program, set, depth)),
        Stmt::Set { slot, .. } => set(*slot),
        Stmt::Bind { to, .. } => program.index.bindings.get(*to as usize).is_some_and(|name| program.own_resource(name)),
        Stmt::Run { to: Some(at), .. } => depth < crate::DEPTH && enters(&program.sections[*at].body, program, set, depth + 1),
        _ => false,
    })
}

impl Lowered {
    /// Whether a binding is a resource of the mod's own, which a checked section's write to enters the draw: a library's
    /// role resource lies in its namespace (`resource\rabbitfx\diffuse`) and is a statement about the texture instead.
    pub fn own_resource(&self, binding: &str) -> bool {
        xxmi_syntax::is_resource(binding) && (!binding.contains('\\') || xxmi_syntax::namespace::own_resource(self.namespace(), binding).is_some())
    }
}
