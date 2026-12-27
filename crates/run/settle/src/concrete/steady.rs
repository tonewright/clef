// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_program::{CYCLE, FRAMES};
use xxmi_logic::expr::Value;

use super::{join, meet, taken, Machine, Rests, Values};

impl Machine<'_> {
    pub(super) fn rest(&mut self, sections: &[(usize, usize, bool)], present: usize) -> Result<(), Vec<(Values, Values)>> {
        let mut history = vec![(self.values.clone(), self.bound.clone())];
        for _ in 0..FRAMES {
            self.frame(sections, present);
            let Some(back) = history.iter().rev().position(|(values, bound)| *values == self.values && *bound == self.bound) else {
                history.push((self.values.clone(), self.bound.clone()));
                if history.len() > CYCLE {
                    history.remove(0);
                }
                continue;
            };
            let (mut sure, mut seen, mut values, mut felt) = (self.sure.clone(), self.seen.clone(), self.values.clone(), self.felt.clone());
            let (mut drawn, mut crossed) = (taken(&mut self.drawn), taken(&mut self.crossed));
            for _ in 0..back {
                self.frame(sections, present);
                sure.iter_mut().zip(&self.sure).for_each(|(s, m)| *s &= m);
                seen.iter_mut().zip(&self.seen).for_each(|(s, m)| *s |= m);
                join(&mut values, &self.values);
                join(&mut felt, &self.felt);
                for (had, ways) in drawn.iter_mut().zip(taken(&mut self.drawn)) {
                    for (at, ways) in ways {
                        let had = had.entry(at).or_default();
                        had.extend(ways.into_iter().filter(|way| !had.contains(way)).collect::<Vec<_>>());
                    }
                }
                for (had, more) in crossed.iter_mut().zip(taken(&mut self.crossed)) {
                    meet(had, more);
                }
            }
            (self.sure, self.seen, self.values, self.felt, self.drawn, self.crossed) = (sure, seen, values, felt, drawn, crossed);
            return Ok(());
        }
        Err(history)
    }

    // Unknown covers every value a count comes to, and an unknown condition takes both ways, so a frame that then changes
    // nothing holds for every later one: a number left is at rest however long the count runs.
    pub(super) fn resting(mut self, last: &[(Values, Values)], (sections, present): (&[(usize, usize, bool)], usize)) -> Option<Rests> {
        self.blur(last);
        self.rest(sections, present).ok().map(|()| Rests { values: self.values, felt: self.felt })
    }

    pub(super) fn blur(&mut self, last: &[(Values, Values)]) {
        for (_, value) in self.values.iter_mut().enumerate().filter(|(cell, value)| last.iter().any(|(had, _)| had[*cell] != **value)) {
            *value = Some(Value::Unknown);
        }
        for (_, value) in self.bound.iter_mut().enumerate().filter(|(cell, value)| last.iter().any(|(_, had)| had[*cell] != **value)) {
            *value = Some(Value::Unknown);
        }
    }
}
