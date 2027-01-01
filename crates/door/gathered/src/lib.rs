// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A mod's inis, gathered: which of them are read beside which, and what the mod calls each variable.
//!
//! The loader loads every ini of a mod at once, and one folder of it is read at a time. What another folder's inis write,
//! compute, declare or dress decides what this one's draw, so those are read beside it, and the rest are not.

mod reading;
mod told;
mod wanted;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::Framework;
use xxmi_syntax::{link::{walked, Beside, File, LoadSet, Registry}, statement::declarations, Document, Origin};

use told::Told;
use wanted::Spoken;

pub use wanted::{wanted, Needs, Wanted};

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
    spoken: Spoken,
    reaches: Vec<Reaches>,
    names: Registry,
    drawn: BTreeSet<String>,
    classes: Option<(Vec<String>, xxmi_press::Classes)>,
    folder: String,
    cut: Vec<String>,
}

#[derive(Debug, Default)]
struct Reaches {
    sections: BTreeSet<usize>,
    globals: BTreeSet<usize>,
}

// A real mod's longest is a sixth of it, and an expression's parse takes the square of its length.
const LINE: usize = 1 << 16;

/// What `work` over a mod's inis gives, on a thread with room for its recursion; none where it asks for more work than any
/// real mod comes near. The count is the same on every machine.
pub fn bounded<T: Send>(work: impl FnOnce() -> T + Send) -> Option<T> {
    side_by_side::deep(|| xxmi_logic::limited(xxmi_logic::STEPS, work))
}

fn within(ini: &Ini) -> bool {
    ini.text.lines().all(|line| line.len() <= LINE || line.trim_start().starts_with(';'))
}

// Another mod's ini past the limit never refuses this one: it is read for its namespace and the variables it declares.
fn declaring(ini: &Ini) -> Ini {
    let short = |line: &str| if line.len() <= LINE { line.len() } else { line.find('=').unwrap_or(LINE).min(LINE) };
    let text: String = ini.text.split_inclusive('\n').flat_map(|line| [line.get(..short(line)).unwrap_or(""), "\n"]).collect();
    let document = Document::parse(text.as_bytes(), Origin::Included);
    let spelled = |span| String::from_utf8_lossy(document.text(span)).into_owned();
    let mut kept: String = document.namespace().map(|space| format!("namespace = {space}\n")).unwrap_or_default();
    kept.push_str("[Constants]\n");
    for (name, value, persist) in declarations(&document) {
        let value = value.map(|value| format!(" = {}", spelled(value))).unwrap_or_default();
        kept.push_str(&format!("global{} {}{value}\n", if persist { " persist" } else { "" }, spelled(name)));
    }
    Ini { text: kept, ..ini.clone() }
}

fn admitted(inis: Cow<'_, [Ini]>) -> Option<Cow<'_, [Ini]>> {
    let lent = |ini: &Ini| ini.whose == Whose::Lent;
    if inis.iter().all(within) {
        return Some(inis);
    }
    inis.iter().all(|ini| lent(ini) || within(ini)).then(|| inis.iter().map(|ini| if within(ini) { ini.clone() } else { declaring(ini) }).collect())
}

fn light(inis: Vec<Ini>) -> Vec<Ini> {
    let reads = |ini: &Ini| drop(xxmi_program::Program::read(&ini.text));
    if bounded(|| inis.iter().filter(|ini| ini.whose == Whose::Lent).for_each(reads)).is_some() {
        return inis;
    }
    inis.into_iter().map(|ini| if ini.whose != Whose::Lent || bounded(|| reads(&ini)).is_some() { ini } else { declaring(&ini) }).collect()
}

fn unrepeated(ini: Ini) -> Ini {
    match xxmi_syntax::repeats::apart(&ini.text).filter(|_| ini.whose == Whose::Own) {
        Some(text) => Ini { text, ..ini },
        None => ini,
    }
}

fn placed<'a>(mut paths: impl Iterator<Item = &'a str> + Clone, path: &str) -> Option<usize> {
    paths.clone().position(|one| one == path).or_else(|| paths.position(|one| one.eq_ignore_ascii_case(path)))
}

impl Gathered {
    /// `inis`, of a mod made for `framework`, each path named once; none where telling how they stand to each other is
    /// past what [`bounded`] works out. A lent ini that alone is past it is read for the variables it declares and nothing
    /// else, and named by [`Self::cut`].
    pub fn open(framework: &'static Framework, inis: Vec<Ini>) -> Option<Gathered> {
        let given: Vec<(String, usize)> = inis.iter().map(|ini| (ini.path.clone(), ini.text.len())).collect();
        let inis = light(admitted(Cow::Owned(inis))?.into_owned());
        let cut = given.into_iter().zip(&inis).filter(|((_, length), ini)| ini.text.len() != *length).map(|((path, _), _)| path).collect();
        Some(Gathered { cut, ..bounded(|| Gathered::of(framework, inis.into_iter().map(unrepeated).collect()))? })
    }

    fn of(framework: &'static Framework, mut inis: Vec<Ini>) -> Gathered {
        inis.sort_by_cached_key(|ini| (ini.whose == Whose::Lent, walked(&ini.path)));
        let parsed = inis.iter().map(|ini| File { path: ini.path.clone(), document: Document::parse(ini.text.as_bytes(), Origin::Included), origin: Origin::Included });
        let set = LoadSet::new(parsed.collect());
        if set.nests_past(xxmi_program::DEPTH, |at| inis[at as usize].whose == Whose::Own) {
            xxmi_logic::give_up();
        }
        let spoken = Spoken::of(framework, &inis, set.files().iter().map(|file| &file.document));
        let told = &spoken.told;
        let mine = |at: &u32| inis[*at as usize].whose != Whose::Lent;
        let spaced = inis.iter().zip(told).any(|(ini, one)| ini.whose != Whose::Lent && one.namespace.is_some());
        let reaches = |at: usize| match spaced && inis[at].whose != Whose::Lent {
            true => {
                let reached = set.reaches(at as u32);
                let kept = |of: BTreeSet<u32>| of.into_iter().filter(mine).map(|at| at as usize).collect();
                Reaches { sections: kept(reached.sections), globals: kept(reached.globals) }
            }
            false => Reaches::default(),
        };
        let reaches = (0..inis.len()).map(reaches).collect();
        let drawn = inis.iter().zip(told).filter(|(ini, _)| ini.whose == Whose::Own).flat_map(|(_, one)| one.draws.iter().cloned()).collect();
        let names = Registry::of(&set);
        let folder = common(inis.iter().filter(|ini| ini.whose == Whose::Own).map(|ini| ini.path.as_str()));
        let classes = classes(framework, (&names, &set), &inis, &folder);
        drop(set);
        Gathered { framework, inis, spoken, reaches, names, drawn, classes, folder, cut: Vec::new() }
    }

    /// The lent inis read for the variables they declare alone, by their paths: what else they say is not read.
    pub fn cut(&self) -> &[String] {
        &self.cut
    }

    /// The framework the mod is made for.
    pub fn framework(&self) -> &'static Framework {
        self.framework
    }

    /// Every ini, the mod's own and what is stated first, each part in the order the loader loads it.
    pub fn inis(&self) -> &[Ini] {
        &self.inis
    }

    /// The place among [`Self::inis`] of the ini at `path`, spelled so or else in another case.
    pub fn place(&self, path: &str) -> Option<usize> {
        placed(self.inis.iter().map(|ini| ini.path.as_str()), path)
    }

    /// What an ini of the mod is read beside: the framework's names, then the mod's.
    pub fn beside(&self) -> [&Registry; 2] {
        [(self.framework.names)(), &self.names]
    }

    /// Every hash the mod's own inis draw or skip.
    pub fn drawn(&self) -> &BTreeSet<String> {
        &self.drawn
    }

    /// The namespaces the mod's own inis declare, as the loader keys them.
    pub fn mine(&self) -> BTreeSet<&String> {
        self.declared_by(Whose::Own).collect()
    }

    /// The namespaces only another mod's inis declare: a variable of one is that mod's, whatever this one does with it.
    pub fn theirs(&self) -> BTreeSet<String> {
        let mine = self.mine();
        self.declared_by(Whose::Lent).filter(|ns| !mine.contains(ns)).cloned().collect()
    }

    fn declared_by(&self, whose: Whose) -> impl Iterator<Item = &String> {
        self.inis.iter().zip(&self.spoken.told).filter(move |(ini, _)| ini.whose == whose).filter_map(|(_, one)| one.namespace.as_ref())
    }

    /// What the mod calls the variable `variable` the ini at `path` says: the class of its inis' variables it is one of,
    /// where that is not its name in the ini.
    pub fn named(&self, path: &str, variable: &str) -> Option<String> {
        let (paths, classes) = self.classes.as_ref()?;
        let ini = placed(paths.iter().map(String::as_str), path)?;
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

    fn not_lent(&self) -> impl Iterator<Item = (usize, &Told)> {
        self.spoken.told.iter().enumerate().filter(|(at, _)| self.inis[*at].whose != Whose::Lent)
    }

    fn next_to(&self, read: &[usize]) -> BTreeSet<usize> {
        let mine = self.spoken.declared_by(read);
        let of = || read.iter().map(|&at| &self.spoken.told[at]);
        let mut reads: BTreeMap<&String, BTreeSet<&String>> = BTreeMap::new();
        of().flat_map(|one| &one.reads).filter(|(ns, _)| !mine.contains(ns)).for_each(|(ns, name)| _ = reads.entry(ns).or_default().insert(name));
        let runs: BTreeSet<&String> = of().flat_map(|one| &one.runs).filter(|ns| !mine.contains(ns)).collect();
        let claimed: BTreeSet<&(String, u32, u32)> = of().flat_map(|one| &one.claims).collect();
        let writes = |one: &Told| one.writes.iter().any(|ns| mine.contains(ns) || reads.contains_key(ns));
        let answers = |ns: &String, one: &Told| runs.contains(ns) || reads.get(ns).is_some_and(|names| names.iter().any(|name| one.computes.contains(*name)));
        let computes = |at: usize, one: &Told| self.inis[at].whose == Whose::Own && one.namespace.as_ref().is_some_and(|ns| answers(ns, one));
        let dresses = |one: &Told| one.meshless && one.claims.iter().any(|claim| claimed.contains(claim));
        let beside = self.not_lent().filter(|(at, one)| !read.contains(at) && (writes(one) || computes(*at, one) || dresses(one)));
        beside.map(|(at, _)| at).collect()
    }

    // Variables stay one ini away: an ini reached through another's variables is read beside and never drawn, so the
    // flags its own draws set read as never set and its keys as never pressed, and what it computes from them as constants;
    // an ini holding only `[Constants]` loses none of that, and gives the defaults.
    fn used_by(&self, all: &[usize], own: usize) -> Vec<usize> {
        let mine = self.spoken.declared_by(all);
        let used: BTreeSet<&String> = all.iter().flat_map(|&at| self.spoken.told[at].uses()).filter(|ns| !self.framework.owns_namespace(ns)).collect();
        let filling: BTreeSet<&String> = all.iter().filter(|&&at| self.inis[at].whose != Whose::Lent).map(|&at| &self.spoken.told[at]).filter(|one| !one.fills.is_empty()).filter_map(|one| one.namespace.as_ref()).collect();
        let lacking = self.spoken.lacking(all);
        let reached = self.reached(all, own);
        let wanted = |at: usize| {
            let one = &self.spoken.told[at];
            let space = one.namespace.as_ref();
            let declares = space.is_some_and(|ns| used.contains(ns) && !mine.contains(ns));
            let answers = || space.is_some_and(|ns| used.contains(ns) && self.spoken.holds[at].iter().any(|name| lacking.contains(&(ns, name))));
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

    fn reached(&self, all: &[usize], own: usize) -> BTreeSet<usize> {
        let globals = |k: usize, at: usize| self.reaches[at].globals.iter().filter(move |&&to| k < own || self.spoken.told[to].constants);
        all.iter().enumerate().flat_map(|(k, &at)| self.reaches[at].sections.iter().chain(globals(k, at))).copied().collect()
    }

    /// What nothing here declares that the mod's inis name: what a host may lend or state, asked again once it did.
    pub fn wants(&self) -> BTreeMap<String, Wanted> {
        self.spoken.wants(self.framework, &self.inis)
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
    let read = |&at: &usize| xxmi_program::read_document(&inis[at].text, &set.files()[at].document, &Beside { own: set.resolver(at as u32), registries: &registries });
    let programs: Vec<xxmi_program::Program> = at.iter().map(read).collect();
    let paths: Vec<&str> = at.iter().map(|&at| inis[at].path.as_str()).collect();
    let inis: Vec<xxmi_press::Ini> = paths.iter().zip(&programs).map(|(loaded, program)| xxmi_press::Ini { loaded, path: under(folder, loaded), program }).collect();
    Some((paths.iter().map(ToString::to_string).collect(), xxmi_press::Classes::of(&inis)))
}

#[cfg(test)]
mod tests;
