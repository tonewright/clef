// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `drawindexed` in a component's section read as the draws it makes: its numbers as written, or, where its count or
//! first index is a variable, each range the loader draws at the values the variables hold where the line runs; `auto`
//! as the whole index buffer bound where it runs, its count left to a reader of the buffer.

use xxmi_eval::Conditions;

use super::ini::Ini;
use super::{Condition, DrawCall, Section};

pub(super) fn drawing(section: Section, (entry, name): (Option<usize>, &str), followed: &[(&str, &str)], ini: Ini) -> Vec<(Option<usize>, u32)> {
    match section {
        Section::Component(component) => vec![(entry, component)],
        Section::TextureOverride => followed.iter().filter(|&&(_, after)| after == name).filter_map(|&(part, _)| Some((ini.conditions.entry(part), *ini.parts.get(part)?))).collect(),
        _ => Vec::new(),
    }
}

pub(super) fn drawn(line: &str, component: u32, label: &mut Option<String>, (conditions, entry, at): (&Conditions, Option<usize>, usize)) -> Vec<DrawCall> {
    let (head, rest) = line.split_once(char::is_whitespace).map_or((line, ""), |(head, rest)| (head, rest.trim()));
    if !head.eq_ignore_ascii_case("drawindexed") {
        return Vec::new();
    }
    let value = rest.trim_start_matches('=').trim();
    if value.eq_ignore_ascii_case("auto") {
        return vec![DrawCall { condition: conditions.within(entry, at), whole: true, ..DrawCall::drawn(component, 0, 0, label.take()) }];
    }
    let Some([count, first, base]) = xxmi_syntax::value::draw_indexed(value) else { return Vec::new() };
    let (within, base_vertex, taken) = (conditions.within(entry, at), base.trim().parse().ok(), label.take());
    if let (Ok(count), Ok(first)) = (count.parse(), first.parse()) {
        return vec![DrawCall { condition: within, base_vertex, ..DrawCall::drawn(component, first, count, taken) }];
    }
    let mut ranges: Vec<(u32, u32, Condition)> = Vec::new();
    for way in conditions.runs(entry, at) {
        let Some((count, first)) = way.drew() else { continue };
        let when = Condition::of(&way.when);
        match ranges.iter_mut().find(|had| (had.0, had.1) == (count, first)) {
            Some(had) => had.2 = had.2.or(&when),
            None => ranges.push((count, first, when)),
        }
    }
    ranges.into_iter().map(|(count, first, when)| DrawCall { condition: within.and(&when), base_vertex, ..DrawCall::drawn(component, first, count, taken.clone()) }).collect()
}

#[cfg(test)]
mod tests;
