// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to a draw as far as a caller reads them, and the custom shaders it is drawn under.

use super::{number, Binding, Conditions, Run, Shader, Shot, HOME, PARAMS, SHADED, WATCHED};
use xxmi_syntax::Register;

impl Conditions {
    /// [`Self::runs_beside`] with every slot `kept` refuses left unread, so a way differs only by what the caller reads.
    pub fn runs_beside_reading(&self, entry: Option<usize>, line: usize, beside: Option<(usize, usize)>, kept: &dyn Fn(u32) -> bool) -> Vec<Run<'_>> {
        let (Some(row), Some(id)) = (entry, self.id(line)) else { return Vec::new() };
        let (program, theirs) = beside.map_or((HOME, HOME), |(program, theirs)| (program as u32, theirs as u32));
        let Some(shots) = self.shots.get(&(row * self.index.statements + id, program, theirs)) else { return Vec::new() };
        let read: Vec<Shot> = shots.iter().map(|(path, bound)| (path.clone(), bound.iter().filter(|(slot, _)| *slot >= PARAMS || kept(*slot)).cloned().collect())).collect();
        let mut out: Vec<Run<'_>> = Vec::new();
        let mut distinct = super::ways::Distinct::of(&out);
        self.read_ways(read).into_iter().for_each(|run| distinct.push(&mut out, run));
        out
    }

    /// The custom shaders any way to the draw at `line` is drawn under, without telling its ways apart.
    pub fn shaders_at(&self, entry: Option<usize>, line: usize, beside: Option<(usize, usize)>) -> Vec<&Shader> {
        let (Some(row), Some(id)) = (entry, self.id(line)) else { return Vec::new() };
        let (program, theirs) = beside.map_or((HOME, HOME), |(program, theirs)| (program as u32, theirs as u32));
        let shots = self.shots.get(&(row * self.index.statements + id, program, theirs)).map(Vec::as_slice).unwrap_or_default();
        let ids = shots.iter().flat_map(|(_, bound)| bound.iter().filter(|(slot, _)| (SHADED..WATCHED).contains(slot)).filter_map(|(_, value)| number(*value.constant()?)));
        let mut out: Vec<&Shader> = Vec::new();
        for shader in ids.filter_map(|id| self.shaders.get(id as usize)) {
            if !out.contains(&shader) {
                out.push(shader);
            }
        }
        out
    }

    /// The `[Resource*]` a way to a draw binds as its colour target, `o0`: it draws into a texture of the mod's own
    /// and lands in none of the game's.
    pub fn drawn_into<'r>(&self, run: &Run<'r>) -> Option<&'r str> {
        let at = self.slot(&Register::Output.name(0))?;
        run.bound.iter().find(|(slot, _)| *slot == at).and_then(|(_, held)| if let Binding::Resource(name) = held { Some(*name) } else { None })
    }

    /// What a way to a draw binds at the `n`th slot of `register`, `None` where no line of its ini binds it.
    pub fn held<'r, 'a>(&self, run: &'r Run<'a>, register: Register, n: u32) -> Option<&'r Binding<'a>> {
        let at = self.slot(&register.name(n))?;
        run.bound.iter().find(|(slot, _)| *slot == at).map(|(_, held)| held)
    }

    /// The target of the mod's own every one of `runs` draws into, where a draw pass clears it at each use
    /// (`xxmi_program::Index::target`); `None` where any draws into the game's or they draw into two.
    pub fn target_of(&self, runs: &[Run<'_>]) -> Option<xxmi_program::Target> {
        let mut named = runs.iter().map(|run| self.drawn_into(run).map(str::to_ascii_lowercase));
        let first = named.next()??;
        named.all(|name| name.as_deref() == Some(first.as_str())).then(|| self.index.target(&first))?
    }

    /// Every target of the mod's own a draw pass clears at each use, by its section's name lowercased, with the name a
    /// description reads it by.
    pub fn drawn_targets(&self) -> std::collections::BTreeMap<String, String> {
        let named = self.index.bindings.iter().filter(|name| xxmi_syntax::is_resource(name));
        named.filter_map(|name| Some((name.clone(), self.index.target(name)?.name))).collect()
    }

    fn read_ways(&self, shots: Vec<Shot>) -> Vec<Run<'_>> {
        let mut out = Vec::new();
        for (path, bound) in shots {
            out.extend(self.expand(&path, &bound));
        }
        out
    }
}
