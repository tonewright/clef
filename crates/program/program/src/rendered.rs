// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A texture a custom shader of the mod's own draws into, which the host does not run: a register a draw reads it at
//! keeps what it held, the file the texture would be drawn over, a binding of its own says where the texture is worn,
//! and the index names the shader.

use std::sync::Arc;

use fx_hash::{FxMap, FxSet};
use xxmi_syntax::{Register, SectionKind, Stage, Work};

use super::program::{Program, Section, Source, Stmt};

/// A custom shader of the mod's own drawing into a texture a register is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    /// The shader's section, lowercased.
    pub shader: String,
    /// The texture it draws into, a resource lowercased, through the ini's namespace.
    pub target: String,
    /// Each register a bind of the texture was left out at, as a binding names it, sorted.
    pub at: Vec<String>,
    /// Whether no other section of the mod writes the texture.
    pub alone: bool,
    /// Each of its draws, by statement.
    pub draws: Vec<usize>,
}

/// The binding a draw holds a pass's texture at where it binds it at `register`: what the program binds there in place of
/// the bind it leaves out, so each way to a draw says where it wears the texture.
pub fn wearing(register: &str) -> String {
    format!("rendered {register}")
}

pub(crate) fn unbound(program: &mut Program) {
    let Program { sections, index, .. } = program;
    let named = |at: u32| index.bindings.get(at as usize).map_or("", String::as_str);
    let mut targets: FxMap<u32, Vec<String>> = FxMap::default();
    let at = |pass: &crate::Pass, kind: Register| -> Vec<u32> { pass.writes.iter().filter(|(slot, _)| matches!(xxmi_syntax::slot(named(*slot)), Some((held, _)) if held == kind)).map(|&(_, target)| target).collect() };
    for pass in index.passes.iter().filter(|pass| pass.work == Work::Draw) {
        if let [target] = at(pass, Register::Output).as_slice() {
            if xxmi_syntax::is_resource(named(*target)) {
                targets.entry(*target).or_default().push(sections[pass.section].name.clone());
            }
        }
    }
    if targets.is_empty() {
        return;
    }
    let writers = writers(sections, &named, &targets.keys().copied().collect());
    let read = |at: u32| matches!(xxmi_syntax::slot(named(at)), Some((Register::Texture(Stage::Pixel | Stage::Vertex), _)));
    let mut binds: FxSet<(u32, u32)> = FxSet::default();
    for section in sections.iter().filter(|s| s.kind != SectionKind::CustomShader) {
        found(&section.body, &mut |stmt| match stmt {
            Stmt::Bind { to, from: Source::Binding(at), .. } if read(*to) && targets.contains_key(at) => {
                binds.insert((*at, *to));
            }
            _ => {}
        });
    }
    let mut binds_named: Vec<(u32, u32, String)> = binds.iter().map(|&(target, at)| (at, target, named(at).to_string())).collect();
    binds_named.sort_by(|a, b| (a.0, named(a.1), &a.2).cmp(&(b.0, named(b.1), &b.2)));
    let index = Arc::make_mut(index);
    let mut worn: FxMap<u32, u32> = FxMap::default();
    for (at, target, at_name) in binds_named {
        let alone = writers.get(&target).is_none_or(|w| w.len() <= 1);
        for shader in &targets[&target] {
            match index.rendered.iter_mut().find(|r| r.shader == *shader) {
                Some(rendered) => rendered.at.push(at_name.clone()),
                None => index.rendered.push(Rendered { shader: shader.clone(), target: index.bindings[target as usize].clone(), at: vec![at_name.clone()], alone, draws: drawing(sections, shader) }),
            }
        }
        worn.entry(at).or_insert_with(|| {
            index.bindings.push(wearing(&at_name));
            index.bindings.len() as u32 - 1
        });
    }
    for section in sections.iter_mut().filter(|s| s.kind != SectionKind::CustomShader) {
        marked(&mut section.body, &binds, &worn);
    }
    index.rendered.iter_mut().for_each(|r| r.at.sort());
    index.rendered.sort_by(|a, b| a.shader.cmp(&b.shader));
}

fn drawing(sections: &[Section], shader: &str) -> Vec<usize> {
    let mut draws = Vec::new();
    for section in sections.iter().filter(|section| section.name == shader) {
        found(&section.body, &mut |stmt| draws.extend(if let Stmt::Line { id, draws: true, ranged: false, .. } = stmt { Some(*id) } else { None }));
    }
    draws
}

pub(crate) fn writers<'n>(sections: &[Section], named: &dyn Fn(u32) -> &'n str, targets: &FxSet<u32>) -> FxMap<u32, FxSet<usize>> {
    let writes = |at: u32| xxmi_syntax::slot(named(at)).is_some_and(|(register, _)| register.writes());
    let mut writers: FxMap<u32, FxSet<usize>> = FxMap::default();
    for (at, section) in sections.iter().enumerate() {
        found(&section.body, &mut |stmt| match stmt {
            Stmt::Bind { to, .. } if targets.contains(to) => {
                writers.entry(*to).or_default().insert(at);
            }
            Stmt::Bind { to, from: Source::Binding(from), .. } if writes(*to) && targets.contains(from) => {
                writers.entry(*from).or_default().insert(at);
            }
            _ => {}
        });
    }
    writers
}

pub(crate) fn found(body: &[Stmt], visit: &mut dyn FnMut(&Stmt)) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter().for_each(|(_, arm)| found(arm, visit)),
            other => visit(other),
        }
    }
}

fn marked(body: &mut [Stmt], binds: &FxSet<(u32, u32)>, worn: &FxMap<u32, u32>) {
    for stmt in body {
        match stmt {
            Stmt::If(arms) => arms.iter_mut().for_each(|(_, arm)| marked(arm, binds, worn)),
            Stmt::Bind { to, from: Source::Binding(at), .. } if binds.contains(&(*at, *to)) => *to = worn[to],
            _ => {}
        }
    }
}
