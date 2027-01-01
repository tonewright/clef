// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A draw of the mod's own with no buffer, drawing into what the game bound, read as a placed layer beside each part
//! reaching it.

use std::collections::BTreeSet;

use xxmi_eval::{Conditions, Run};
use xxmi_host::Host;
use xxmi_logic::{Condition, Diagram};
use xxmi_syntax::{Document, Kind, Register, SectionKind};

use super::{Beside, Drawn, Shaded};

/// A draw of the mod's own with no buffer, read as a placed layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    pub drawn: Drawn,
    /// What it draws with, and where: a way binding other inputs draws in another material.
    pub ways: Vec<(Condition, Shaded)>,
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
    let drawn = super::render::drawn(&lines, &conditions.drawn_beside(&section.to_ascii_lowercase())).ok()?;
    let mut ways: Vec<(Diagram<bool>, Shaded)> = Vec::new();
    for run in runs {
        if super::whole::other_stage(run).is_some() {
            return None;
        }
        let shaded = super::shaded(run, conditions, host, beside, (skins, &[]), (&[], &[], &[])).filter(|shaded| shaded.vertex.is_some())?;
        let when = conditions.condition(&run.when);
        match ways.iter_mut().find(|(_, had)| *had == shaded) {
            Some((held, _)) => *held = held.or(when.meaning()),
            None => ways.push((when.meaning().clone(), shaded)),
        }
    }
    (!ways.is_empty()).then(|| Placed { drawn, ways: ways.into_iter().map(|(when, shaded)| (Condition::of(&when), shaded)).collect() })
}
