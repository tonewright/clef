// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_logic::symbolic::Sym;
use xxmi_program::CYCLE;
use xxmi_program::DEPTH;
use super::{live, Machine, Path, Phase};

impl Machine<'_> {
    pub(super) fn call(&mut self, at: usize, path: &Path, depth: usize) {
        self.call_part(at, path, depth, None);
    }

    pub(super) fn call_part(&mut self, at: usize, path: &Path, depth: usize, part: Option<Phase>) {
        if self.home() {
            self.took.reached.insert(at);
        }
        // A list of another ini is told of by the section here that runs it.
        let from = self.home().then(|| self.stands_in(Some(at)));
        let section = &self.here().sections[at];
        let shades = self.shade(at);
        let targets = self.targets_held(at);
        if part != Some(Phase::Post) {
            for &slot in &section.locals {
                self.assign(self.cell(slot), None);
            }
            let ahead = self.ahead.len();
            self.ahead.extend(part.is_none().then(|| live::Ahead::Post { q: self.at, body: &section.body }));
            self.exec(&section.body, Phase::Pre, path, depth);
            self.ahead.truncate(ahead);
        }
        if self.home() && depth == 0 && self.click.is_none() && section.name == "present" {
            self.took.present = Some(self.values.so_far());
            self.presented(self.values.clone());
        }
        if part != Some(Phase::Pre) {
            self.exec(&section.body, Phase::Post, path, depth);
        }
        if let Some(from) = from {
            self.stands_in(from);
        }
        self.targets_back(targets);
        self.unshade(shades);
    }

    pub(super) fn presented(&mut self, values: Vec<Option<Sym>>) {
        self.rested.push(values);
        if self.rested.len() > CYCLE {
            self.rested.remove(0);
        }
    }

    pub(super) fn run_list(&mut self, to: Option<usize>, id: usize, (path, depth): (&Path, usize), part: Option<Phase>) {
        let again = part == Some(Phase::Post);
        self.mark(id, path);
        if depth == 0 && self.home() {
            self.top = id;
        }
        let setting = self.sets_here().contains_key(&id);
        if to.is_none() && depth < DEPTH && !setting && self.leave(id, (path, depth), part) {
            return;
        }
        self.copy_sets(id);
        if !self.home() {
            if to.is_none() {
                self.take_away(id, path, super::shots::Taken::Run);
            }
            self.run_away((to.filter(|_| depth < DEPTH), id), path, depth, part);
            return;
        }
        match to {
            Some(at) if depth < DEPTH => self.run_pass(id, at, path, depth, part),
            None if !setting && !again => self.shoot(id, path),
            _ => {}
        }
        self.after_run(to.filter(|_| depth < DEPTH), id);
    }

    pub(super) fn after_run(&mut self, to: Option<usize>, id: usize) {
        let here = self.here();
        if xxmi_program::dispatches(to.map(|at| here.sections[at].computes), here.elsewhere.get(&id).map(String::as_str)) != Some(false) {
            self.watching.window.end();
        }
    }
}
