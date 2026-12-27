// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A program beside what the game binds in its parts: what its tests of the game read there.

use std::sync::Arc;

use xxmi_facts::atoms::{qualified, unqualified, unranged, Held, Measured};
use xxmi_facts::{resolved, Facts, Range, Texture};
use xxmi_logic::expr::Value;

use xxmi_answer::texture::Unmatched;
use xxmi_tags::{Filters, Reading};
use super::Program;

impl Program {
    /// Whether `other` is this ini read beside the same names, whatever the game binds in its parts.
    pub fn says_as(&self, other: &Program) -> bool {
        Arc::ptr_eq(&self.lowered, &other.lowered) || self.lowered == other.lowered
    }

    /// What the game binds in the parts it is read in ([`Program::seeing`]).
    pub fn seen(&self) -> &Facts {
        &self.seen
    }

    /// This ini read against what the game binds, so a `ps-tN` test in a section that matches one of its parts reads the
    /// tag of the texture bound there.
    pub fn seeing(mut self, seen: impl Into<Facts>) -> Self {
        self.seen = seen.into();
        self
    }

    /// The variable its tests of what a look binds read the look by, and the looks' values: none where no condition of it
    /// tests a picture's distance or a texture's format or size, or no look is told.
    pub fn looks_tested(&self) -> Option<(&str, &[f64])> {
        self.index.atoms.iter().any(|name| xxmi_facts::atoms::tests_look(name)).then(|| self.seen.looks()).flatten()
    }

    pub(crate) fn measured(&self, range: Range, register: u32, measured: Measured) -> Option<Vec<Option<u32>>> {
        if self.seen.texture(range, register).shifted {
            return None;
        }
        let bound = self.seen.look_binds(range, register)?;
        let drawn = (measured == Measured::Format).then(|| self.seen.texture(range, register).format).flatten().filter(|format| *format != Texture::NONE);
        let usual = drawn.or_else(|| bound.first().copied().flatten().and_then(|look| look.read(measured)));
        Some(bound.iter().enumerate().map(|(k, look)| if k == 0 || Some(look) == bound.first() { usual } else { look.and_then(|look| look.read(measured)) }).collect())
    }

    /// Whether the game binds a texture at `register` in the parts `range` draws, every part where it names none.
    pub fn game_binds(&self, range: Range, register: u32) -> bool {
        self.seen.binds(range, register)
    }

    /// What a register test or `ps` named `name` reads under its own tags and `under`'s, where they settle it.
    pub fn read_atom(&self, under: &Filters, name: &str) -> Option<Value> {
        self.tags.read(under.tags(), &self.seen, name)
    }

    /// The format a render target test named `name` reads at its part's colour pass, where every colour pipeline the
    /// facts record of the part draws into one there; it stays a sighting all the same.
    pub fn colour_target(&self, name: &str) -> Option<f64> {
        self.target(Some(name).filter(|name| name.contains("->format"))).map(f64::from)
    }

    /// What a test of whether a render target named `name` is bound reads there: 0 where no colour pipeline the facts
    /// record of the part draws into it, else [`Self::BOUND_TARGET`].
    pub fn target_atom(&self, name: &str) -> Option<f64> {
        self.target(Some(name).filter(|name| !name.contains("->format"))).map(|format| if format == 0 { 0.0 } else { Self::BOUND_TARGET })
    }

    /// A target of the game's: none of the mod's resources, and not null.
    pub const BOUND_TARGET: f64 = 2.0;

    fn target(&self, named: Option<&str>) -> Option<u32> {
        let (at, part) = xxmi_facts::atoms::target_read(named?)?;
        self.seen.target(part, at)
    }

    /// Each register test in the part `range` names whose tags leave it one of several values, with those it may read.
    pub fn open_atoms(&self, under: &Filters, (first, count): Range) -> Vec<(String, Vec<f64>)> {
        let open = |name: &String| {
            let read = resolved(name, Some((first, count)));
            let (held, ..) = unqualified(&read).filter(|(_, _, f, c, _)| (*f, *c) == (first, count))?;
            let Reading::Among(values) = self.tags.reading(under.tags(), &self.seen, &read)? else { return None };
            let tested = |value: &f64| self.tags.tested().of(held).contains(value);
            let mut kept: Vec<f64> = values.iter().copied().filter(tested).collect();
            kept.extend(values.iter().copied().find(|value| !tested(value)));
            Some((read, kept))
        };
        let read: std::collections::BTreeMap<String, Vec<f64>> = self.index.atoms.iter().filter_map(open).collect();
        read.into_iter().collect()
    }

    /// Every atom's value in the draw of the part matched by `entry`: a register test in a section that names no range
    /// of its own, a command list a part's section runs, reads that part's registers; any other atom reads `elsewhere`.
    pub fn atoms_in(&self, under: &Filters, entry: Option<Range>, elsewhere: &dyn Fn(&str) -> Value) -> Vec<Value> {
        let read = |name: &String| match (entry, unranged(name)) {
            (Some((first, count)), Some(register)) => self.read_atom(under, &qualified(&register, first, count)).unwrap_or(Value::Unknown),
            _ => elsewhere(name),
        };
        self.index.atoms.iter().map(read).collect()
    }

    /// Each test of [`Lowered::buffers_read`](crate::Lowered::buffers_read) in a part its sections match that reads 0, the size the part is bound there
    /// matching none a tag of its own or `under`'s asks there.
    pub fn unmatched(&self, under: &Filters) -> Vec<Unmatched> {
        let read = self.buffers_read();
        if read.is_empty() {
            return Vec::new();
        }
        let under = under.tags();
        let mut out = Vec::new();
        for (first, count) in self.ranges() {
            for &register in &read {
                let Some(bytes) = self.seen.measure(Held::Buffer, (first, count), register) else { continue };
                if self.tags.reading(under, &self.seen, &qualified(&format!("ps-cb{register}"), first, count)) != Some(Reading::Is(0.0)) {
                    continue;
                }
                let mut asked: Vec<u32> = self.tags.buffers.iter().chain(&under.buffers).filter(|tag| tag.reaches(first, count)).filter_map(|tag| tag.key).collect();
                asked.sort_unstable();
                asked.dedup();
                if !asked.is_empty() {
                    out.push(Unmatched { first, count, register, bytes, asked });
                }
            }
        }
        out
    }
}
