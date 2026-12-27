// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `run` in a part's section, which draws for the part what the lists it reaches draw: the community's tooling moves a
//! part's draws into the shader's section that blends them.

use super::super::blending;
use super::super::walked::Walked;
use super::super::{DrawCall, Fade};
use super::{Ini, Walk};

impl Walk<'_> {
    pub(super) fn run(&mut self, no: usize, component: u32, value: &str) {
        let (Ini { conditions, host, elsewhere, .. }, entry) = (self.ini, self.at.entry);
        let within = |line: usize| conditions.within(entry, line);
        let target = self.target(value);
        self.lists.run(&target, no, Some((component, entry)), || within(no));
        self.part_runs.entry(component).or_default().push(target.clone());
        let composited = host.framework().opacity_of(&target).map(|opacity| self.at.handed.opacities(opacity, &within(no), within));
        let (mut told, mut drew): (Option<(u32, u32, Option<String>)>, bool) = (None, false);
        let reached = elsewhere.reached(self.sections.blending, &target, within(no), self.ini.hop(entry));
        for (found, fade, here) in &reached {
            let shared = reached.iter().filter(|(list, ..)| std::ptr::eq(*list, *found)).count() > 1;
            if fade.is_some() || composited.iter().flatten().any(|(fade, _)| fade.is_some()) {
                if let Some(info) = self.components.get_mut(&component) {
                    info.translucent = true;
                }
            }
            drew |= !found.draws.is_empty();
            for moved in &found.draws {
                let own = composited.is_none().then(|| moved.under(conditions, (entry, no), here)).flatten().map(|when| [(*fade, if shared { moved.blended(conditions, (entry, no), *fade).unwrap_or_else(|| when.and(here)) } else { when })]).filter(|[(_, when)]| !shared || !when.is_never());
                let ways = composited.as_deref().or(own.as_ref().map(|one| &one[..])).unwrap_or_default();
                for blending::Range { count, first, filed, when: ranged } in moved.ranges(conditions, entry, no) {
                    let mut named = None;
                    for (fade, when) in ways {
                        let told = told.get_or_insert_with(|| (first, count, self.at.label.take()));
                        let label = named.get_or_insert_with(|| moved.label.clone().or_else(|| told.2.clone().filter(|_| (told.0, told.1) == (first, count)))).clone();
                        // A range the part hands the shader is drawn under the `run` that hands it: every caller shares the
                        // shader's line, each with a range of its own.
                        let handed = (moved.handed() && !filed).then_some(self.walked.len());
                        let call = DrawCall { condition: when.and(&ranged), opacity: fade.and_then(Fade::opacity), fade: *fade, base_vertex: moved.base, whole: moved.whole, ..DrawCall::drawn(component, first, count, label) };
                        // The shader's own line, which is where the draw is changed, and not the `run` that reached it.
                        let line = if moved.there.is_some() { no } else { moved.at };
                        self.sighted += 1;
                        let one = Walked { composited: composited.is_some(), handed, ..Walked::new(call, (line, self.sighted), moved.entered(conditions, entry, no, filed), self.lists.here.clone()) };
                        match self.walked.iter_mut().find(|had| had.draws_again(&one)) {
                            Some(had) => had.also(one),
                            None => self.walked.push(one),
                        }
                    }
                }
            }
        }
        if drew {
            self.at.label = None;
        }
    }
}
