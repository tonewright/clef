// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis, gathered: which of them are read beside which, and what the mod calls each variable.
//!
//! The loader loads every ini of a mod at once, and one folder of it is read at a time. What another folder's inis write,
//! compute, declare or dress decides what this one's draw, so those are read beside it, and the rest are not.

mod told;

use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::Framework;
use xxmi_syntax::link::{walked, Beside, File, LoadSet, Registry};
use xxmi_syntax::{Document, Origin};

use told::Told;

/// An ini, as the loader names and reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ini {
    /// Its path relative to the loader's folder, `Mods\<folder>\<file>.ini`: its namespace where it declares none.
    pub path: String,
    /// Its text, without a byte-order mark.
    pub text: String,
    /// Whose it is.
    pub whose: Whose,
}

/// Whose an ini a mod is read from is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// The mod's own.
    Own,
    /// Nobody's: variables the host states the mod reads from a mod it is not given ([`Ini::stating`]).
    Stated,
    /// Another mod's, read only where the mod uses a namespace it declares.
    Lent,
}

impl Ini {
    /// An ini of the mod's own.
    pub fn own(path: impl Into<String>, text: &str) -> Ini {
        Ini { path: path.into(), text: text.strip_prefix('\u{feff}').unwrap_or(text).to_string(), whose: Whose::Own }
    }

    /// An ini of another mod's.
    pub fn lent(path: impl Into<String>, text: &str) -> Ini {
        Ini { whose: Whose::Lent, ..Ini::own(path, text) }
    }

    /// What stands for a mod that is not here: `variables`, declared in `namespace` at 0.
    pub fn stating<'a>(namespace: &str, variables: impl IntoIterator<Item = &'a str>) -> Ini {
        let declared: String = variables.into_iter().map(|variable| format!("global ${variable} = 0\n")).collect();
        Ini { whose: Whose::Stated, ..Ini::own(format!("Declared\\{namespace}.ini"), &format!("namespace = {namespace}\n[Constants]\n{declared}")) }
    }
}

/// A mod's inis, each known by what the others need of it.
#[derive(Debug)]
pub struct Gathered {
    framework: &'static Framework,
    inis: Vec<Ini>,
    told: Vec<Told>,
    // The resources of its own namespace each ini declares, of those any ini names.
    holds: Vec<BTreeSet<String>>,
    reaches: Vec<Reaches>,
    names: Registry,
    drawn: BTreeSet<String>,
    classes: Option<(Vec<String>, xxmi_press::Classes)>,
    folder: String,
}

#[derive(Debug, Default)]
struct Reaches {
    sections: BTreeSet<usize>,
    globals: BTreeSet<usize>,
}

impl Gathered {
    /// `inis`, of a mod made for `framework`, each path named once.
    pub fn of(framework: &'static Framework, mut inis: Vec<Ini>) -> Gathered {
        inis.sort_by_cached_key(|ini| (ini.whose == Whose::Lent, walked(&ini.path)));
        let parsed = inis.iter().map(|ini| File { path: ini.path.clone(), document: Document::parse(ini.text.as_bytes(), Origin::Included), origin: Origin::Included });
        let set = LoadSet::new(parsed.collect());
        let told: Vec<Told> = inis.iter().zip(set.files()).map(|(ini, file)| Told::of(framework, ini, &file.document)).collect();
        let named: BTreeSet<&(String, String)> = told.iter().flat_map(|one| &one.resources).collect();
        let declares = |at: usize, name: &str| set.files()[at].document.section_named(format!("resource{name}").as_bytes()).is_some();
        let held = |at: usize| named.iter().filter(|(ns, name)| told[at].namespace.as_ref() == Some(ns) && declares(at, name)).map(|(_, name)| name.clone()).collect();
        let holds = (0..inis.len()).map(held).collect();
        let mine = |at: &u32| inis[*at as usize].whose != Whose::Lent;
        let spaced = inis.iter().zip(&told).any(|(ini, one)| ini.whose != Whose::Lent && one.namespace.is_some());
        let reaches = |at: usize| match spaced && inis[at].whose != Whose::Lent {
            true => {
                let reached = set.reaches(at as u32);
                let kept = |of: BTreeSet<u32>| of.into_iter().filter(mine).map(|at| at as usize).collect();
                Reaches { sections: kept(reached.sections), globals: kept(reached.globals) }
            }
            false => Reaches::default(),
        };
        let reaches = (0..inis.len()).map(reaches).collect();
        let drawn = inis.iter().zip(&told).filter(|(ini, _)| ini.whose == Whose::Own).flat_map(|(_, one)| one.draws.iter().cloned()).collect();
        let names = Registry::of(&set);
        let folder = common(inis.iter().filter(|ini| ini.whose == Whose::Own).map(|ini| ini.path.as_str()));
        let classes = classes(framework, (&names, &set), &inis, &folder);
        drop(set);
        Gathered { framework, inis, told, holds, reaches, names, drawn, classes, folder }
    }

    /// The framework the mod is made for.
    pub fn framework(&self) -> &'static Framework {
        self.framework
    }

    /// Every ini, the mod's own and what is stated first, each part in the order the loader loads it.
    pub fn inis(&self) -> &[Ini] {
        &self.inis
    }

    /// The place among [`Self::inis`] of the ini at `path`.
    pub fn place(&self, path: &str) -> Option<usize> {
        self.inis.iter().position(|ini| ini.path.eq_ignore_ascii_case(path))
    }

    /// What an ini of the mod is read beside: the framework's names, then the mod's.
    pub fn beside(&self) -> [&Registry; 2] {
        [(self.framework.names)(), &self.names]
    }

    /// Every hash the mod's own inis draw or skip.
    pub fn drawn(&self) -> &BTreeSet<String> {
        &self.drawn
    }

    /// The namespaces only another mod's inis declare: a variable of one is that mod's, whatever this one does with it.
    pub fn theirs(&self) -> BTreeSet<String> {
        let of = |whose: Whose| self.inis.iter().zip(&self.told).filter(move |(ini, _)| ini.whose == whose).filter_map(|(_, one)| one.namespace.as_ref());
        let mine: BTreeSet<&String> = of(Whose::Own).collect();
        of(Whose::Lent).filter(|ns| !mine.contains(ns)).cloned().collect()
    }

    /// What the mod calls the variable `variable` the ini at `path` says: the class of its inis' variables it is one of,
    /// where that is not its name in the ini.
    pub fn named(&self, path: &str, variable: &str) -> Option<String> {
        let (paths, classes) = self.classes.as_ref()?;
        let ini = paths.iter().position(|one| one.eq_ignore_ascii_case(path))?;
        classes.name(ini, variable).filter(|class| *class != variable).map(str::to_string)
    }

    /// The path of the ini at `at` under the folder all of the mod's own lie in, which spells a variable of its own apart
    /// from another ini's.
    pub fn under(&self, at: usize) -> &str {
        under(&self.folder, &self.inis[at].path)
    }

    /// The inis `read`, by their places, are read beside, in the order the loader loads them, so an ini stands in the same
    /// order whichever folder is read. Those next to them:
    ///
    /// - writing a variable in a namespace one of them declares or reads;
    /// - computing a variable one of them reads, or declaring a namespace one of them runs a list in;
    /// - drawing no mesh and claiming a draw one of them claims, whose textures that draw wears.
    ///
    /// Then, from all of these until none is left, those:
    ///
    /// - declaring a namespace one runs a list in or names a resource of, another mod's among them;
    /// - filling a resource of a namespace one declares or names, and those running a list of one that fills one;
    /// - of a namespace one declares, holding a list or a resource one names, a global one of `read` names, or, holding
    ///   only `[Constants]`, a global any names.
    pub fn around(&self, read: &[usize]) -> Vec<usize> {
        let mut out: Vec<usize> = self.next_to(read).into_iter().collect();
        loop {
            let all: Vec<usize> = read.iter().chain(&out).copied().collect();
            let next = self.used_by(&all, read.len());
            if next.is_empty() {
                out.sort_by_cached_key(|&at| walked(&self.inis[at].path));
                return out;
            }
            out.extend(next);
        }
    }

    fn mine(&self) -> impl Iterator<Item = (usize, &Told)> {
        self.told.iter().enumerate().filter(|(at, _)| self.inis[*at].whose != Whose::Lent)
    }

    fn declared_by(&self, read: &[usize]) -> BTreeSet<&String> {
        read.iter().filter_map(|&at| self.told[at].namespace.as_ref()).collect()
    }

    fn next_to(&self, read: &[usize]) -> BTreeSet<usize> {
        let mine = self.declared_by(read);
        let of = || read.iter().map(|&at| &self.told[at]);
        let mut reads: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
        of().flat_map(|one| &one.reads).filter(|(ns, _)| !mine.contains(ns)).for_each(|(ns, name)| _ = reads.entry(ns).or_default().insert(name));
        let runs: BTreeSet<&String> = of().flat_map(|one| &one.runs).filter(|ns| !mine.contains(ns)).collect();
        let claimed: BTreeSet<&(String, u32, u32)> = of().flat_map(|one| &one.claims).collect();
        let writes = |one: &Told| one.writes.iter().any(|ns| mine.contains(ns) || reads.contains_key(ns));
        let answers = |ns: &String, one: &Told| runs.contains(ns) || reads.get(ns).is_some_and(|names| names.iter().any(|name| one.computes.contains(*name)));
        let computes = |at: usize, one: &Told| self.inis[at].whose == Whose::Own && one.namespace.as_ref().is_some_and(|ns| answers(ns, one));
        let dresses = |one: &Told| one.meshless && one.claims.iter().any(|claim| claimed.contains(claim));
        let beside = self.mine().filter(|(at, one)| !read.contains(at) && (writes(one) || computes(*at, one) || dresses(one)));
        beside.map(|(at, _)| at).collect()
    }

    // Variables stay one ini away: an ini reached through another's variables is read beside and never drawn, so the
    // flags its own draws set read as never set and its keys as never pressed, and what it computes from them as constants;
    // an ini holding only `[Constants]` loses none of that, and gives the defaults.
    fn used_by(&self, all: &[usize], own: usize) -> Vec<usize> {
        let mine = self.declared_by(all);
        let used: BTreeSet<&String> = all.iter().flat_map(|&at| self.told[at].uses()).filter(|ns| !self.framework.owns_namespace(ns)).collect();
        let filling: BTreeSet<&String> = all.iter().filter(|&&at| self.inis[at].whose != Whose::Lent).map(|&at| &self.told[at]).filter(|one| !one.fills.is_empty()).filter_map(|one| one.namespace.as_ref()).collect();
        let lacking = self.lacking(all);
        let reached = self.reached(all, own);
        let wanted = |at: usize| {
            let one = &self.told[at];
            let space = one.namespace.as_ref();
            let declares = space.is_some_and(|ns| used.contains(ns) && !mine.contains(ns));
            let answers = || space.is_some_and(|ns| used.contains(ns) && self.holds[at].iter().any(|name| lacking.contains(&(ns, name))));
            let fills = || one.fills.iter().any(|ns| mine.contains(ns) || used.contains(ns)) || one.runs.iter().any(|ns| filling.contains(ns));
            let reaches = || reached.contains(&at) && one.namespace.as_ref().is_some_and(|ns| mine.contains(ns));
            match self.inis[at].whose {
                Whose::Own => declares || fills() || reaches(),
                Whose::Stated => fills(),
                Whose::Lent => declares || answers(),
            }
        };
        (0..self.inis.len()).filter(|at| !all.contains(at) && wanted(*at)).collect()
    }

    fn lacking(&self, all: &[usize]) -> BTreeSet<(&String, &String)> {
        let spaces: BTreeSet<&String> = all.iter().filter_map(|&at| self.told[at].namespace.as_ref()).collect();
        let named = all.iter().flat_map(|&at| &self.told[at].resources).filter(|(ns, _)| spaces.contains(ns));
        named.filter(|(ns, name)| !all.iter().any(|&at| self.told[at].namespace.as_ref() == Some(ns) && self.holds[at].contains(name))).map(|(ns, name)| (ns, name)).collect()
    }

    fn reached(&self, all: &[usize], own: usize) -> BTreeSet<usize> {
        let globals = |k: usize, at: usize| self.reaches[at].globals.iter().filter(move |&&to| k < own || self.told[to].constants);
        all.iter().enumerate().flat_map(|(k, &at)| self.reaches[at].sections.iter().chain(globals(k, at))).copied().collect()
    }

    /// The namespaces nothing here declares that the mod's inis name, each with the variables read in it, and those a
    /// resource or a list is named in, a lent ini's among them: what a host may lend or state, asked again once it did.
    pub fn wants(&self) -> BTreeMap<String, BTreeSet<String>> {
        let all: Vec<usize> = (0..self.inis.len()).collect();
        let declared = self.declared_by(&all);
        let mut out: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for (_, one) in self.mine() {
            one.reads.iter().filter(|(ns, _)| !declared.contains(ns)).for_each(|(ns, name)| _ = out.entry(ns.clone()).or_default().insert(name.clone()));
        }
        let used = self.told.iter().flat_map(Told::uses).filter(|ns| !declared.contains(ns) && !self.framework.owns_namespace(ns));
        used.for_each(|ns| _ = out.entry(ns.clone()).or_default());
        self.lacking(&all).into_iter().filter(|(ns, _)| !self.framework.owns_namespace(ns)).for_each(|(ns, _)| _ = out.entry(ns.clone()).or_default());
        out
    }
}

fn common<'a>(mut paths: impl Iterator<Item = &'a str>) -> String {
    let folder = |path: &str| path.rsplit_once('\\').map_or("", |(dir, _)| dir).to_string();
    let mut common = paths.next().map(folder).unwrap_or_default();
    for path in paths {
        while !path.to_ascii_lowercase().starts_with(&format!("{}\\", common.to_ascii_lowercase())) && !common.is_empty() {
            common = folder(&common);
        }
    }
    common
}

fn under<'a>(folder: &str, path: &'a str) -> &'a str {
    if folder.is_empty() { path } else { path.get(folder.len() + 1..).unwrap_or(path) }
}

fn classes(framework: &Framework, (names, set): (&Registry, &LoadSet), inis: &[Ini], folder: &str) -> Option<(Vec<String>, xxmi_press::Classes)> {
    let at: Vec<usize> = (0..inis.len()).filter(|&at| inis[at].whose == Whose::Own).collect();
    if at.len() < 2 {
        return None;
    }
    let registries = [(framework.names)(), names];
    let read = |&at: &usize| xxmi_eval::read_document(&inis[at].text, &set.files()[at].document, &Beside { own: set.resolver(at as u32), registries: &registries });
    let programs: Vec<xxmi_eval::Program> = at.iter().map(read).collect();
    let paths: Vec<&str> = at.iter().map(|&at| inis[at].path.as_str()).collect();
    let inis: Vec<xxmi_press::Ini> = paths.iter().zip(&programs).map(|(loaded, program)| xxmi_press::Ini { loaded, path: under(folder, loaded), program }).collect();
    Some((paths.iter().map(ToString::to_string).collect(), xxmi_press::Classes::of(&inis)))
}

#[cfg(test)]
mod tests;
