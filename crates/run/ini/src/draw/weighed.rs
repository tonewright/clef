// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The passes whose lanes weigh the mod's own keys, as the world says each shader does, for the clicks its variables read.

use std::collections::BTreeMap;

use xxmi_program::Program;
use xxmi_host::Weighs;

use super::loaded::Loaded;

pub(super) fn clicked(Loaded { framework, documents, paths, asking, theirs, .. }: Loaded, programs: &[&Program], assignments: &mut [xxmi_answer::stated::Assignments]) -> (Vec<xxmi_kinds::Variable>, Vec<xxmi_menu::Clicks>) {
    let mut lanes: Vec<(String, Weighs)> = Vec::new();
    let mut stated: BTreeMap<u32, (usize, &str)> = BTreeMap::new();
    let mut apart = true;
    for (k, (document, path)) in documents.iter().zip(paths).enumerate() {
        for at in 0..document.sections().len() as u32 {
            let Some(found) = document.value(at, "cs").and_then(|shader| asking.weighs(path, shader.trim())) else { continue };
            let section = String::from_utf8_lossy(document.text(document.sections()[at as usize].name)).to_ascii_lowercase();
            let params = document.entries().filter(|(section, ..)| found.within && *section == at).filter_map(|(_, param, value)| Some((found.key(xxmi_syntax::ini_param_lane(param.trim().as_bytes())?)?, value.trim())));
            for (key, value) in params {
                let &mut (had, said) = stated.entry(key).or_insert((k, value));
                // A variable named without its namespace is its own ini's.
                apart &= said.eq_ignore_ascii_case(value) && (had == k || !value.contains('$') || value.contains("$\\"));
            }
            lanes.push((section, found));
        }
    }
    // Keys are told apart by number alone, so passes giving one number two weights leave each unread.
    if !apart || lanes.iter().any(|(_, weighs)| !weighs.within) {
        lanes.retain(|(_, weighs)| !weighs.within);
    }
    xxmi_kinds::clicked_laned(framework, programs, &lanes, theirs, assignments)
}
