// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The draws a mod makes over the frame's scene once it is lit: those its `[ShaderOverride*]` of a shader the framework
//! names reach, each of no buffer, read as layers of the first part the ini draws.

use std::collections::BTreeSet;

use xxmi_answer::component::RunBy;
use xxmi_framework_table::AfterScene;
use xxmi_syntax::{repeats::original, Document, Fate, Kind, SectionKind, Span};

use super::ini::Ini;
use super::walked::{self, Walked};
use super::{unread, DrawCall, Draws, Over};

// Each layer over the scene, of the first part `walked` draws that `out` reads whole, which also takes the passes its
// section runs; a draw that is none is named in `out`.
pub(super) fn read(out: &mut Draws, ini: Ini, walked: &[Walked], shading: &xxmi_shaded::Beside, passes: &[super::Pass]) -> Vec<DrawCall> {
    let Ini { conditions, .. } = ini;
    let whole = |call: &&DrawCall| out.components.iter().any(|component| component.id == call.component && component.lost.is_none());
    let Some(part) = walked::calls(walked).filter(whole).min_by_key(|call| call.component) else { return Vec::new() };
    let skins = ini.skins();
    let mut layers = Vec::new();
    for (section, scene) in sections(ini) {
        let (drawn, lost) = over((&section, scene), ini, (shading, &skins), part);
        if let Some(component) = out.components.iter_mut().find(|component| component.id == part.component && !drawn.is_empty()) {
            let run = conditions.computes(conditions.entry(&section.to_ascii_lowercase()));
            component.computes.extend(run.iter().map(|pass| unread::computes_of(pass, ini, passes, (part.component, RunBy::Scene))));
        }
        layers.extend(drawn);
        out.unplaced.extend(lost);
    }
    layers
}

// Each section of `ini` the loader enters at a draw after the scene is lit, as its ini spells it, and what the
// framework says of that draw.
fn sections(ini: Ini<'_>) -> Vec<(String, &AfterScene)> {
    let Ini { source, document, host, .. } = ini;
    let text = |span: Span| source[span.from as usize..span.to as usize].trim();
    let entered = document.sections().iter().enumerate().filter(|(_, section)| section.kind == SectionKind::ShaderOverride && section.fate == Fate::Kept);
    entered.filter_map(|(at, section)| Some((text(section.name).to_string(), host.framework().scene_at(text(document.setting(at as u32, "hash")?))?))).collect()
}

// Every draw the section `name` reaches, by its line, in the order the loader comes to each first.
fn in_turn(document: &Document, name: &str) -> Vec<usize> {
    fn walk(document: &Document, section: u32, met: &mut BTreeSet<u32>, out: &mut Vec<usize>) {
        if !met.insert(section) {
            return;
        }
        for (at, line) in document.body(section) {
            let Kind::Entry { key, value } = line.kind else { continue };
            let key = document.text(key);
            match xxmi_syntax::statement::run_phase(key).and_then(|_| document.section_named(document.text(value).trim_ascii())) {
                Some(to) => walk(document, to, met, out),
                None => out.push(at as usize),
            }
        }
    }
    let mut out = Vec::new();
    document.section_named(name.as_bytes()).into_iter().for_each(|at| walk(document, at, &mut BTreeSet::new(), &mut out));
    out
}

// The layers the section `name` draws in some state, each of the part `part` is a draw of; and each draw it reaches
// that is none, as [`Draws::unplaced`] names it.
fn over((name, scene): (&str, &AfterScene), ini: Ini, (shading, skins): (&xxmi_shaded::Beside, &BTreeSet<String>), part: &DrawCall) -> (Vec<DrawCall>, Vec<(String, String)>) {
    let Ini { source, document, conditions, host, .. } = ini;
    let entry = conditions.entry(&name.to_ascii_lowercase());
    let (mut layers, mut lost) = (Vec::new(), Vec::new());
    let drawn = conditions.drawn_from(entry);
    for line in in_turn(document, name).into_iter().filter(|line| drawn.contains(line)) {
        let section = document.section_holding(line as u32).map_or("", |at| { let name = document.sections()[at as usize].name; &source[name.from as usize..name.to as usize] });
        let read = xxmi_shaded::after_scene((section, line), (entry, &conditions.runs(entry, line)), (conditions, host), (shading, skins), (source, document), scene);
        if read.as_ref().is_none_or(|read| read.uncounted) {
            let one = (original(document, section).to_string(), name.to_string());
            if !lost.contains(&one) {
                lost.push(one);
            }
        }
        let ways = read.into_iter().flat_map(|read| read.ways);
        layers.extend(ways.map(|(condition, drawn, shaded)| part.beside(condition, shaded, Over::AfterScene(drawn))));
    }
    (layers, lost)
}

#[cfg(test)]
mod tests;
