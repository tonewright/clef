// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn no_two_visible_draws_in_a_real_library_overlap() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };

    let (mut inis, mut declared_overlap, mut visible_overlap) = (0usize, 0usize, 0usize);
    let (mut calls, mut widest, mut labelled) = (0usize, 0usize, 0usize);
    let mut offenders: Vec<String> = Vec::new();

    xxmi_syntax::link::fixture::inis_under(std::path::Path::new(&root)).iter().for_each(|path| {
        let Ok(bytes) = std::fs::read(path) else {
            return;
        };
        let parsed = draws(&String::from_utf8_lossy(&bytes));
        if parsed.calls.is_empty() {
            return;
        }
        inis += 1;
        calls += parsed.calls.len();
        labelled += parsed.calls.iter().filter(|c| c.label.is_some()).count();
        widest = widest.max(
            parsed
                .calls
                .iter()
                .map(|c| c.condition.clauses().len())
                .max()
                .unwrap_or(0),
        );

        let state: BTreeMap<String, i32> = parsed
            .constants
            .iter()
            .map(|c| (c.name.clone(), c.value))
            .collect();

        let overlapping = |a: &DrawCall, b: &DrawCall| {
            a.first_index < b.first_index + b.count && b.first_index < a.first_index + a.count
        };

        if parsed
            .calls
            .iter()
            .enumerate()
            .any(|(i, a)| parsed.calls[..i].iter().any(|b| overlapping(a, b)))
        {
            declared_overlap += 1;
        }

        let shown: Vec<&DrawCall> = parsed
            .calls
            .iter()
            .filter(|c| c.condition.holds(&state))
            .collect();

        let mut clashed = false;
        for (i, a) in shown.iter().enumerate() {
            for b in &shown[..i] {
                if !overlapping(a, b) {
                    continue;
                }
                clashed = true;
                assert!(
                    !a.condition.and(&b.condition).is_never(),
                    "{}: two mutually exclusive draws are both visible\n  {:?}\n  {:?}",
                    path.display(),
                    a.condition,
                    b.condition
                );
            }
        }
        if clashed {
            visible_overlap += 1;
            if offenders.len() < 8 {
                let conditional = shown.iter().filter(|c| !c.condition.is_always()).count();
                offenders.push(format!(
                    "{} — {} of {} draws visible, {conditional} of them conditional",
                    path.display(),
                    shown.len(),
                    parsed.calls.len()
                ));
            }
        }
    });

    println!("{inis} inis, {calls} draws, {labelled} of them labelled");
    println!("{declared_overlap} declare overlapping ranges");
    println!("{visible_overlap} still overlap once the conditions are evaluated");
    println!("widest condition: {widest} clauses");
    for o in &offenders {
        println!("  {o}");
    }

    assert!(inis > 0, "found no draws under {root}");
    assert!(widest < 64, "a condition reached {widest} clauses");
    assert!(
        visible_overlap * 10 < declared_overlap,
        "evaluating the conditions removed only {} of {declared_overlap} overlaps",
        declared_overlap - visible_overlap
    );
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn renaming_every_section_a_library_declares_reads_the_same_mods() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };
    let (mut files, mut renamed, mut apart) = (0usize, 0usize, Vec::new());
    for path in xxmi_syntax::link::fixture::inis_under(std::path::Path::new(&root)) {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let Some(other) = under_another_name(&text) else { continue };
        files += 1;
        renamed += 1;
        let (here, there) = (draws(&text), draws(&other));
        if said(&here) != said(&there) {
            apart.push(path.display().to_string());
        }
    }
    println!("  {renamed} of {files} inis renamed");
    assert!(apart.is_empty(), "{} read differently renamed: {:#?}", apart.len(), &apart[..apart.len().min(20)]);
}

fn said(found: &Draws) -> String {
    let calls: Vec<String> = found
        .calls
        .iter()
        .map(|c| {
            format!(
                "{} {} {} {:?} {:?} {:?} {:?}",
                c.component, c.first_index, c.count, c.condition, c.fade, c.label, c.source
            )
        })
        .collect();
    let parts: Vec<String> = found
        .components
        .iter()
        .map(|c| format!("{} {} {} {:?} {:?} {}", c.id, c.match_first_index, c.match_index_count, c.vg_offset, c.vg_count, c.translucent))
        .collect();
    let sheets: Vec<String> = found
        .textures
        .iter()
        .map(|t| format!("{} {:?} {:?} {:?} {:?} {:?}", t.file, t.hash, t.role, t.slot, t.components, t.condition))
        .collect();
    format!("{calls:#?}\n{parts:#?}\n{sheets:#?}\n{:?}\n{:?}", found.buffers, found.constants)
}

fn under_another_name(text: &str) -> Option<String> {
    const KINDS: [&str; 6] =
        ["TextureOverride", "ShaderOverride", "ShaderRegex", "CustomShader", "CommandList", "Resource"];
    let document = xxmi_syntax::Document::parse(text.as_bytes(), xxmi_syntax::Origin::Included);
    let mut names: Vec<&str> = document
        .sections()
        .iter()
        .map(|section| &text[section.name.from as usize..section.name.to as usize])
        .filter(|name| !name.contains('\\'))
        .filter(|name| KINDS.iter().any(|kind| xxmi_syntax::ascii::strip_prefix_ci(name, kind).is_some_and(|rest| !rest.is_empty())))
        .filter(|name| xxmi_syntax::ascii::strip_prefix_ci(name, "textureoverridecomponent").is_none_or(|rest| rest.parse::<u32>().is_err()))
        .collect();
    names.sort_unstable_by_key(|name| std::cmp::Reverse(name.len()));
    names.dedup();
    let files: Vec<String> = text
        .lines()
        .filter_map(|line| line.split_once('='))
        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("filename"))
        .map(|(_, value)| value.trim().to_ascii_lowercase())
        .collect();
    names.retain(|name| {
        let low = name.to_ascii_lowercase();
        !files.iter().any(|file| file.contains(&low))
    });
    if names.is_empty() {
        return None;
    }
    let mut out = text.to_string();
    for name in names {
        let kind = KINDS.iter().find(|kind| xxmi_syntax::ascii::starts_with_ci(name, kind))?;
        out = replaced_ci(&out, name, &format!("{}q7{}", &name[..kind.len()], &name[kind.len()..]));
    }
    Some(out)
}

fn replaced_ci(text: &str, from: &str, to: &str) -> String {
    let (lower, want) = (text.to_ascii_lowercase(), from.to_ascii_lowercase());
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&want) {
        let start = at + found;
        out.push_str(&text[at..start]);
        out.push_str(to);
        at = start + from.len();
    }
    out.push_str(&text[at..]);
    out
}
