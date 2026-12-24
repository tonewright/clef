// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which variables only a `[ShaderRegex*]` sets: the loader runs a regex's lines as the game draws with a shader that
//! regex patched, so such a variable says the patch is drawing.

use fx_hash::FxSet;
use xxmi_eval::{Program, Stmt};
use xxmi_syntax::SectionKind;

use super::Variable;

fn sets<'p>(program: &'p Program, body: &[Stmt], out: &mut FxSet<&'p str>) {
    for stmt in body {
        match stmt {
            Stmt::Set { slot, .. } => {
                out.insert(&program.index.names[*slot]);
            }
            Stmt::If(arms) => arms.iter().for_each(|(_, body)| sets(program, body, out)),
            _ => {}
        }
    }
}

pub(super) fn mark(programs: &[&Program], variables: &mut [Variable]) {
    let (mut regex, mut other) = (FxSet::default(), FxSet::default());
    for program in programs {
        other.extend(program.keys().iter().flat_map(|key| &key.lists).map(|(slot, _)| program.index.names[*slot].as_str()));
        for section in &program.sections {
            match section.kind {
                SectionKind::Constants => {}
                SectionKind::ShaderRegex => sets(program, &section.body, &mut regex),
                _ => sets(program, &section.body, &mut other),
            }
        }
    }
    for v in variables.iter_mut() {
        v.patched = regex.contains(v.name.as_str()) && !other.contains(v.name.as_str());
    }
}
