// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the programs of a load set ask of what the game binds in their parts, before any of them runs.

use std::collections::BTreeSet;

use xxmi_facts::atoms::{self, Held, LookTest};
use xxmi_facts::{Foreseen, Range};

use xxmi_tags::{Filters, Tag};
use super::{Lowered, Program};

impl Lowered {
    /// Each texture its sections tag by hash with a value a condition compares a pixel-stage texture register with, at
    /// each such register its conditions read a tag of.
    pub fn tags_tested(&self) -> BTreeSet<(u32, u32)> {
        let read = self.tags.textures.iter().filter(|tag| tag.read_by(&self.tags.tested().textures));
        let hashes: Vec<u32> = read.filter_map(|tag| u32::try_from(tag.hash?).ok()).collect();
        let registers = self.registers().filter(|(held, _, format)| *held == Held::Texture && !format);
        registers.flat_map(|(_, at, _)| hashes.iter().map(move |hash| (*hash, at))).collect()
    }
}

// Each part asks of every hash at every register, so a few thousand lines could ask for billions. Past this the mod is
// given up: real mods come to hundreds.
const QUESTIONS: usize = 1 << 20;

/// The questions `programs`, read together under the framework's tags `under`, ask of what the game binds.
pub fn foreseen(programs: &[Program], under: &Filters) -> Foreseen {
    let mut out = Foreseen::default();
    let (mut textures, mut buffers, mut looked, mut pictures) = <(BTreeSet<u32>, BTreeSet<u32>, BTreeSet<u32>, BTreeSet<(u32, u64)>)>::default();
    let mut parts: BTreeSet<Range> = programs.iter().flat_map(|program| program.ranges()).collect();
    for name in programs.iter().flat_map(|program| &program.index.atoms) {
        if let Some((at, part)) = atoms::target_read(name) {
            out.targets.insert((part, at));
        }
        if let Some((held, at, first, count, _)) = atoms::unqualified(name) {
            parts.insert((first, count));
            match held {
                Held::Texture => textures.insert(at),
                Held::Buffer => buffers.insert(at),
            };
        }
        match atoms::register_of(name) {
            Some((Held::Texture, at, _)) => _ = textures.insert(at),
            Some((Held::Buffer, at, _)) => _ = buffers.insert(at),
            None => {}
        }
        let Some((at, test, part)) = atoms::look_test(name) else { continue };
        parts.extend(part);
        looked.insert(at);
        textures.insert(at);
        if let LookTest::Distance(filter) = test {
            let named = programs.iter().flat_map(|program| program.picture_filters()).filter(|one| one.section == filter);
            pictures.extend(named.filter_map(|one| Some((at, one.dhash?))));
        }
    }
    let read_by = |program: &'_ Program| program.tags.textures.iter().chain(&under.tags().textures).filter(|tag| tag.hash.is_some() && tag.read_by(&program.tags.tested().textures)).cloned().collect::<Vec<_>>();
    let tagged: Vec<Tag> = programs.iter().flat_map(read_by).collect();
    let bound: BTreeSet<u32> = match programs.iter().any(|program| program.reads_registers() || !program.shader_filters().is_empty() || !program.vertex_filters().is_empty()) {
        true => programs.iter().flat_map(|program| &program.index.bindings).filter_map(|name| xxmi_syntax::pixel_texture(name)).filter(|at| !textures.contains(at)).collect(),
        false => BTreeSet::new(),
    };
    parts.insert((None, None));
    let mut asked = 0;
    for &part in &parts {
        out.textures.extend(textures.iter().map(|&at| (part, at)));
        out.buffers.extend(buffers.iter().map(|&at| (part, at)));
        out.binds.extend(bound.iter().map(|&at| (part, at)));
        out.looks.extend(looked.iter().map(|&at| (part, at)));
        let hashes: BTreeSet<u64> = tagged.iter().filter(|tag| tag.reaches(part.0, part.1)).filter_map(|tag| tag.hash).collect();
        asked += textures.len() * hashes.len();
        if asked > QUESTIONS {
            xxmi_logic::give_up();
        }
        out.tagged.extend(textures.iter().flat_map(|&at| hashes.iter().map(move |&hash| (part, at, hash))));
        out.pictures.extend(pictures.iter().map(|&(at, dhash)| (part, at, dhash)));
    }
    out.parts = parts;
    out
}
