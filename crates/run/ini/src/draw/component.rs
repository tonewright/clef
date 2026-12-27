// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a `[TextureOverrideComponentN]` claims about its component.
//!
//! Its own file because it is a different question from the rest of [`super`].
//! That one answers what to *draw* and out of which buffers; none of this is
//! about drawing at all. It is what the **game** matches on — a hash, a range,
//! and the block of the merged skeleton the component occupies — and it is read
//! by nothing in the preview and by everything about building the mod again.

use xxmi_framework_table::Merger;
use xxmi_syntax::namespace::bare;

use super::ini::Ini;
pub(super) use xxmi_answer::component::{ComponentInfo, Held, Merge, Params};

/// One line of a component section, as a claim about the component.
pub(super) fn claim((key, value): (&str, &str), merger: Option<&Merger>, info: &mut ComponentInfo, unconditioned: impl FnOnce() -> bool) {
    let assigns = |to: fn(&Merger) -> &'static str| merger.is_some_and(|merger| bare(key).trim_start_matches('$').eq_ignore_ascii_case(bare(to(merger))));
    if assigns(|merger| merger.offset) {
        info.vg_offset = value.parse().ok();
    } else if assigns(|merger| merger.count) {
        info.vg_count = value.parse().ok();
    } else if let (Some(name), Ok(n)) = (key.trim().strip_prefix('$'), value.trim().parse::<f64>()) {
        if unconditioned() {
            info.sets.push((name.to_ascii_lowercase(), n));
        }
    }
}

pub(super) fn mapped(Ini { source, document, parts, .. }: Ini, mut components: Vec<ComponentInfo>) -> Vec<ComponentInfo> {
    if components.iter().any(|c| c.vg_offset.is_some() || c.vg_count.is_some()) {
        return components;
    }
    match xxmi_remaps::tabled(source, document, parts) {
        None => {}
        Some(Ok(ranges)) => {
            for c in &mut components {
                (c.vg_offset, c.vg_count) = ranges.get(&c.id).map_or((None, None), |&(offset, count)| (Some(offset), Some(count)));
            }
        }
        Some(Err(why)) => components.iter_mut().for_each(|c| c.unread_bones = Some(why.clone())),
    }
    components
}

pub(super) fn held_of(others: &[(&str, xxmi_eval::Binding<'_>)], part: u32, ini: Ini) -> Vec<(String, Held)> {
    let game = |register: &str, row: Option<usize>, before: bool| match row {
        Some(row) => ini.part_at(row).map_or(Held::Unknown, |part| Held::Game { register: register.to_string(), part, before }),
        None => Held::Game { register: register.to_string(), part, before },
    };
    let held = |at: &str, binding: &xxmi_eval::Binding<'_>| match *binding {
        xxmi_eval::Binding::Saved(register, row) => game(register, row, false),
        xxmi_eval::Binding::Kept(register, row) => game(register, row, true),
        xxmi_eval::Binding::Game => Held::Game { register: at.to_string(), part, before: false },
        xxmi_eval::Binding::Merged { before } => Held::Merged { before },
        xxmi_eval::Binding::Null => Held::Nothing,
        xxmi_eval::Binding::Resource(_) | xxmi_eval::Binding::Unknown => Held::Unknown,
    };
    others.iter().map(|(at, binding)| (at.to_string(), held(at, binding))).collect()
}

pub(super) fn params_of(params: &[(&str, xxmi_logic::Rows<xxmi_eval::Param<'_>>)]) -> Params {
    params.iter().map(|(name, held)| (name.to_string(), held.map(xxmi_shaded::param))).collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Passed {
    pub(super) pass: String,
    pub(super) shader: Option<String>,
    pub(super) dispatch: Option<[u32; 3]>,
}

impl Passed {
    pub(super) fn of(document: &xxmi_syntax::Document, pass: &str) -> Self {
        let at = document.section_named(pass.as_bytes());
        let value = |key: &str| at.and_then(|at| document.value(at, key));
        let spelled = at.map_or_else(|| pass.to_string(), |at| String::from_utf8_lossy(document.text(document.sections()[at as usize].name)).into_owned());
        Passed { pass: spelled, shader: value("cs").map(|cs| cs.trim().to_string()), dispatch: ["dispatch", "pre dispatch", "post dispatch"].into_iter().find_map(value).and_then(xxmi_syntax::value::dispatch) }
    }
}

#[cfg(test)]
mod tests;
