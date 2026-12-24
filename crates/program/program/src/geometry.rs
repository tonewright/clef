// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The hashes the mod's own geometry matches: an override that draws, or binds `ib` or a `vb`, in it or in what it
//! runs, names an object's buffer, never a texture, whichever other section states the same hash.

use fx_hash::FxSet;
use xxmi_syntax::{Register, SectionKind};

use crate::{Program, Stmt, DEPTH};

impl Program {
    /// Each hash an override of the mod's own geometry matches, lowercased as the ini states it.
    pub fn geometry_hashes(&self) -> FxSet<&str> {
        let overrides = self.sections.iter().filter(|section| section.kind == SectionKind::TextureOverride);
        overrides.filter(|section| component(&section.name) || draws(&section.body, self, 0)).filter_map(|section| section.hash()).collect()
    }
}

pub(crate) fn component(name: &str) -> bool {
    name.strip_prefix("textureoverridecomponent").is_some_and(|n| n.parse::<u32>().is_ok())
}

// `match_first_index` lowers to a ranged line, which `Section::geometry` counts: a texture's hash section scoped to a
// part draws nothing, and its hash is still a texture's.
fn draws(body: &[Stmt], program: &Program, depth: usize) -> bool {
    body.iter().any(|stmt| match stmt {
        Stmt::If(arms) => arms.iter().any(|(_, inner)| draws(inner, program, depth)),
        Stmt::Line { draws: true, ranged: false, .. } => true,
        Stmt::Bind { to, .. } => program.index.bindings.get(*to as usize).and_then(|name| xxmi_syntax::slot(name)).is_some_and(|(register, _)| matches!(register, Register::Index | Register::Vertex)),
        Stmt::Run { to: Some(at), .. } => depth < DEPTH && draws(&program.sections[*at].body, program, depth + 1),
        _ => false,
    })
}
