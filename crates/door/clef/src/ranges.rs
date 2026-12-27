// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The calls an ini declares, told apart by which of them a run of it reaches.

use xxmi_framework_table::Framework;
use xxmi_settle::Settled;

pub(crate) struct Ranges(Vec<Range>);

struct Range {
    empty: bool,
    at: Vec<(String, usize)>,
}

impl Ranges {
    pub(crate) fn of(framework: &Framework, text: &str) -> Self {
        let (lines, shape) = (xxmi_syntax::draw_line_numbers(text), xxmi_ini::shape(framework, text));
        let range = |call: &crate::answer::call::DrawCall| {
            let sections = shape.parts.iter().filter(|(_, part)| **part == call.component).map(|(section, _)| section);
            let at: Vec<usize> = call.ordinal.iter().chain(&call.ordinals).filter_map(|o| lines.get(*o).copied()).collect();
            Range { empty: call.count == 0 && !call.whole, at: sections.flat_map(|section| at.iter().map(move |line| (section.clone(), *line))).collect() }
        };
        Self(shape.calls.iter().map(range).collect())
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn drawn<'a>(&'a self, settled: &'a Settled) -> impl Iterator<Item = usize> + 'a {
        self.0.iter().enumerate().filter(|(_, range)| range.at.iter().any(|(section, line)| settled.ran(section, *line))).map(|(at, _)| at)
    }

    pub(crate) fn draws_any(&self, settled: &Settled) -> bool {
        self.drawn(settled).any(|at| !self.0[at].empty)
    }
}
