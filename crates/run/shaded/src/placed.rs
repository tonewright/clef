// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draw of the mod's own with no buffer, drawing into what the game bound, read as a placed layer beside each part
//! reaching it.

use std::collections::BTreeSet;

use xxmi_eval::{Binding, Conditions, Run};
use xxmi_framework_table::AfterScene;
use xxmi_host::Host;
use xxmi_logic::{Condition, Diagram};
use xxmi_syntax::{Document, Kind, Register, SectionKind};

use super::{Beside, Drawn, Input, Scene, Shaded};

/// A draw of the mod's own with no buffer, read as a placed layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// What it draws, with what, and where: a way binding other inputs draws in another material, and one drawing by a
    /// count of 0 is none.
    pub ways: Vec<(Condition, Drawn, Shaded)>,
    /// Whether it draws in some state by a count no one can tell, which none of `ways` holds.
    pub uncounted: bool,
}

/// The draw on `line` in the section `section` of the ini `source`, parsed as `document`, read as a placed layer over
/// `runs`, the ways to it from one part, `skins` the resources a skin of the mod binds; `None` where it is none. The
/// section's other draws are layers of their own.
pub fn placed((section, line): (&str, usize), runs: &[Run], (conditions, host): (&Conditions, &dyn Host), (beside, skins): (&Beside, &BTreeSet<String>), (source, document): (&str, &Document)) -> Option<Placed> {
    if SectionKind::of(section.as_bytes()) != SectionKind::CustomShader {
        return None;
    }
    let at = document.section_named(section.as_bytes())?;
    let draws = |key: &str| xxmi_syntax::statement::unphased(&key.to_ascii_lowercase()).trim().starts_with("draw");
    let text = |span: xxmi_syntax::Span| source[span.from as usize..span.to as usize].trim();
    let lines: Vec<(&str, &str)> = document.body(at).filter_map(|(at, one)| if let Kind::Entry { key, value } = one.kind { Some((at, text(key), text(value))) } else { None }).filter(|&(at, key, _)| at as usize == line || !draws(key)).map(|(_, key, value)| (key, value)).collect();
    let output = |key: &str| matches!(xxmi_syntax::slot(xxmi_syntax::statement::unphased(&key.to_ascii_lowercase()).trim()), Some((Register::Output, _)));
    if lines.iter().any(|(key, _)| output(key)) {
        return None;
    }
    let beside_it = conditions.drawn_beside(&section.to_ascii_lowercase());
    let counted = |run: &Run| {
        let vertices = run.drew_vertices().map(|vertices| vertices.to_string());
        let counted = |(key, value)| (key, vertices.as_deref().filter(|_| draws(key)).unwrap_or(value));
        super::render::drawn(&lines.iter().copied().map(counted).collect::<Vec<_>>(), &beside_it).ok()
    };
    let mut ways: Vec<(Diagram<bool>, Drawn, Shaded)> = Vec::new();
    let (mut uncounted, mut idle) = (false, false);
    for run in runs {
        if run.drew_vertices() == Some(0) {
            idle = true;
            continue;
        }
        if super::whole::other_stage(run).is_some() {
            return None;
        }
        let shaded = super::shaded(run, conditions, host, beside, (skins, &[]), (&[], &[], &[])).filter(|shaded| shaded.vertex.is_some())?;
        let when = conditions.condition(&run.when);
        let drawn = match counted(run) {
            Some(drawn) => drawn,
            None if conditions.counts(line) => { uncounted = true; continue }
            None => return None,
        };
        match ways.iter_mut().find(|(_, had, with)| (had, with) == (&drawn, &shaded)) {
            Some((held, ..)) => *held = held.or(when.meaning()),
            None => ways.push((when.meaning().clone(), drawn, shaded)),
        }
    }
    (idle || !ways.is_empty()).then(|| Placed { ways: ways.into_iter().map(|(when, drawn, shaded)| (Condition::of(&when), drawn, shaded)).collect(), uncounted })
}

/// [`placed`] at a draw after the scene is lit, in the section entered at `entry`: a register holding a copy made
/// there of the target `scene` names holds the scene's colour, and its depth register, where no line binds it, the
/// camera's depth.
pub fn after_scene(at: (&str, usize), (entry, runs): (Option<usize>, &[Run]), (conditions, host): (&Conditions, &dyn Host), (beside, skins): (&Beside, &BTreeSet<String>), (source, document): (&str, &Document), scene: &AfterScene) -> Option<Placed> {
    let held = |register: &str| { let slot = conditions.slot(register); runs.iter().flat_map(|run| &run.bound).filter(move |(at, _)| Some(*at) == slot).map(|(_, held)| held) };
    let elsewhere = |held: &Binding| matches!(held, Binding::Kept(from, _) if *from == scene.colour) || matches!(held, Binding::Saved(from, row) if *from == scene.colour && (entry.is_none() || *row != entry));
    let mut read = placed(at, runs, (conditions, host), (beside, skins), (source, document))?;
    for (.., shaded) in &mut read.ways {
        let coloured = |(register, input): &&mut (String, Input)| matches!(input, Input::Game(from, _) if from == scene.colour) && !held(register).any(elsewhere);
        shaded.inputs.iter_mut().filter(coloured).for_each(|(_, input)| *input = Input::Scene(Scene::Colour));
        if let Some(depth) = scene.depth.filter(|depth| shaded.pixel.is_some() && !shaded.inputs.iter().any(|(register, _)| register == depth)) {
            shaded.inputs.push((depth.to_string(), Input::Scene(Scene::Depth)));
        }
    }
    Some(read)
}
