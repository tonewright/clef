// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_eval::load_set::Worked;
use xxmi_program::Program;
use xxmi_ini::Together;
use xxmi_answer::draws::Draws;
use xxmi_world::Asking;

use crate::Gathered;

struct Reading<'g> {
    at: Vec<usize>,
    own: Vec<(&'g str, &'g str)>,
    order: Vec<usize>,
}

/// Inis of the mod's own, by their places among [`Self::inis`], read together beside the mod's others as the loader
/// loads them, and answered in the order they are named.
impl Gathered {
    /// Everything they do.
    pub fn together(&self, places: &[usize], asking: &Asking<'_>, worked: &Worked) -> Together {
        let of = self.reading(places);
        let named = |path: &str, variable: &str| self.named(path, variable);
        let read = xxmi_ini::read_together_named(self.framework(), &self.beside(), (&of.own, &self.texts(&self.around(&of.at))), (asking, self.drawn()), &named, worked, &self.theirs());
        Together { draws: of.as_asked(read.draws), keys: of.as_asked(read.keys), programs: of.as_asked(read.programs), menus: of.as_asked(read.menus), ..read }
    }

    /// What they draw alone, without the work the keys and menus take.
    pub fn draws(&self, places: &[usize], asking: &Asking<'_>, worked: &Worked) -> Vec<Draws> {
        let of = self.reading(places);
        let named = |path: &str, variable: &str| self.named(path, variable);
        of.as_asked(xxmi_ini::draws_together_named(self.framework(), &self.beside(), (&of.own, &self.texts(&self.around(&of.at))), (asking, self.drawn()), &named, worked, &self.theirs()))
    }

    /// The effective programs for a stored whole answer, without repeating evaluation.
    pub fn linked(&self, places: &[usize], asking: &Asking<'_>) -> Vec<Program> {
        let of = self.reading(places);
        let named = |path: &str, variable: &str| self.named(path, variable);
        let read = xxmi_ini::programs_named(self.framework(), &self.beside(), (&of.own, &self.texts(&self.around(&of.at))), asking, &named);
        of.as_asked(read)
    }

    /// The inis these are read beside, by their paths, as the programs the loader runs with nothing known of the game.
    pub fn others(&self, places: &[usize]) -> Vec<(String, Program)> {
        let around = self.around(places);
        let programs = self.linked(&around, &Asking::new(&xxmi_world::Silent));
        around.iter().map(|&at| self.inis[at].path.clone()).zip(programs).collect()
    }

    /// The programs the loader runs, each variable called what the mod calls it.
    pub fn programs(&self, places: &[usize]) -> Vec<Program> {
        let of = self.reading(places);
        let read = Program::read_beside(&self.beside(), &of.own).into_iter().zip(&of.own);
        of.as_asked(read.map(|(program, (path, _))| program.renamed(&|variable| self.named(path, variable))).collect())
    }

    // The loader's order, which the places are in, decides which of two inis' names wins.
    fn reading(&self, places: &[usize]) -> Reading<'_> {
        let mut at = places.to_vec();
        at.sort_unstable();
        at.dedup();
        let order = places.iter().filter_map(|one| at.binary_search(one).ok()).collect();
        Reading { own: self.texts(&at), at, order }
    }

    fn texts(&self, places: &[usize]) -> Vec<(&str, &str)> {
        places.iter().map(|&at| &self.inis[at]).map(|ini| (ini.path.as_str(), ini.text.as_str())).collect()
    }
}

impl Reading<'_> {
    fn as_asked<T: Clone>(&self, read: Vec<T>) -> Vec<T> {
        let mut read: Vec<Option<T>> = read.into_iter().map(Some).collect();
        let mut out: Vec<T> = Vec::with_capacity(self.order.len());
        for at in &self.order {
            let one = read[*at].take().or_else(|| Some(out[self.order.iter().position(|earlier| earlier == at)?].clone()));
            out.extend(one);
        }
        out
    }
}
