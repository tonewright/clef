// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The ways to one call, gathered run by run: where the runs of each way, of what it wears and of what it draws beside
//! hold, joined once every run is in.

use xxmi_logic::Unions;

use super::{DrawSource, Palettes, Shaded, Skeleton, Slots, Ways, Worn};

#[derive(Default)]
pub(super) struct Gathered {
    ways: Vec<Gathering>,
    shades: Vec<Option<Shaded>>,
    shaded_as: Vec<usize>,
    read: Vec<(Skeleton, Palettes)>,
    worn: Vec<Worn>,
    sources: Vec<DrawSource>,
}

#[derive(Default)]
pub(super) struct Gathering {
    way: (usize, usize, usize),
    shade: usize,
    pub(super) only: bool,
    pub(super) slots: Vec<Slots>,
    pub(super) worn: Unions<usize>,
    pub(super) besides: Unions<usize>,
    pub(super) lent: Unions<usize>,
}

fn placed<T: PartialEq>(had: &mut Vec<T>, one: T) -> usize {
    had.iter().position(|had| *had == one).unwrap_or_else(|| {
        had.push(one);
        had.len() - 1
    })
}

impl Gathered {
    pub(super) fn way(&mut self, source: usize, read: (Skeleton, Palettes), shade: usize) -> usize {
        let way = (source, placed(&mut self.read, read), self.shaded_as[shade]);
        self.ways.iter().position(|had| had.way == way).unwrap_or_else(|| {
            self.ways.push(Gathering { way, shade, only: true, ..Gathering::default() });
            self.ways.len() - 1
        })
    }

    pub(super) fn shade(&mut self, shaded: Option<Shaded>) -> usize {
        let at = self.shades.len();
        self.shaded_as.push(self.shades.iter().position(|had| *had == shaded).unwrap_or(at));
        self.shades.push(shaded);
        at
    }

    pub(super) fn worn(&mut self, worn: Worn) -> usize {
        placed(&mut self.worn, worn)
    }

    pub(super) fn placed(&mut self, source: DrawSource) -> usize {
        placed(&mut self.sources, source)
    }

    pub(super) fn source(&self, at: usize) -> &DrawSource {
        &self.sources[at]
    }

    pub(super) fn at(&mut self, way: usize) -> &mut Gathering {
        &mut self.ways[way]
    }

    pub(super) fn ways(self) -> Ways {
        let Gathered { ways, shades, read, worn, sources, .. } = self;
        let named = |besides: Unions<usize>| besides.whole().into_iter().map(|(at, when)| (sources[at].clone(), when)).collect();
        let way = |one: Gathering| {
            let (source, read_as, _) = one.way;
            let shaded = shades[one.shade].clone().map(|shaded| Shaded { only: shaded.ships() && one.only, ..shaded });
            let by = one.worn.whole().into_iter().map(|(at, when)| (worn[at].clone(), when)).collect();
            ((sources[source].clone(), read[read_as].clone(), shaded), by, one.slots, (named(one.besides), named(one.lent)))
        };
        ways.into_iter().map(way).collect()
    }
}
