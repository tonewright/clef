// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{BTreeMap, BTreeSet};

use crate::shape::{entered, key_shapes, Shape};
use crate::Ini;

/// Which of a mod's variables are one. A global an ini declares in no namespace of its own
/// is that ini's, as the loader keeps it; any other name is one variable however many inis say it. Variables of one
/// name are one class until what writes them tells them apart: partition refinement over every write, by the event
/// it runs at and its spelling, each variable it names standing as its class. A variable only keys move is told apart
/// by the mesh an override watches, not its parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classes {
    of: Vec<BTreeMap<String, usize>>,
    shared: BTreeMap<String, usize>,
    names: Vec<String>,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Member {
    Own(usize, String),
    Shared(String),
}

type Write = (String, String, usize, Vec<usize>);
type Seen<'w> = (&'w str, &'w str, usize, Vec<usize>);

impl Classes {
    /// The classes of the variables of `inis`, in the order the loader loads them.
    pub fn of(inis: &[Ini]) -> Self {
        let own: Vec<BTreeMap<&str, bool>> = inis.iter().map(|ini| ini.program.globals().filter(|(name, _)| !name.starts_with('\\')).collect()).collect();
        let mut members: Vec<Member> = Vec::new();
        let mut index: BTreeMap<Member, usize> = BTreeMap::new();
        let mut member = |m: Member| *index.entry(m.clone()).or_insert_with(|| {
            members.push(m);
            members.len() - 1
        });
        let identity = |ini: usize, name: &str| match own[ini].contains_key(name) {
            true => Member::Own(ini, name.to_string()),
            false => Member::Shared(name.to_string()),
        };
        let mut inis_of: BTreeMap<&str, usize> = BTreeMap::new();
        own.iter().flat_map(|names| names.keys()).for_each(|name| *inis_of.entry(name).or_default() += 1);
        let several = |name: &str| inis_of.get(name).is_some_and(|&n| n > 1);
        let mut writes: Vec<Vec<Write>> = Vec::new();
        let mut by_mesh: Vec<Vec<Write>> = Vec::new();
        for (at, ini) in inis.iter().enumerate() {
            for name in own[at].keys() {
                member(identity(at, name));
            }
            let shapes = key_shapes(ini.program).into_iter().map(|s| (String::from("key"), String::from("key"), s));
            let entered = entered(ini.program, &several).into_iter().map(|e| (e.event, e.whole, e.shape));
            for (event, whole, shape) in shapes.chain(entered) {
                let Shape { text, vars, writes: written } = shape;
                let named: Vec<usize> = vars.iter().map(|v| member(identity(at, v))).collect();
                for w in written {
                    let m = named[w];
                    writes.resize(writes.len().max(m + 1), Vec::new());
                    by_mesh.resize(writes.len(), Vec::new());
                    writes[m].push((event.clone(), text.clone(), w, named.clone()));
                    by_mesh[m].push((whole.clone(), text.clone(), w, named.clone()));
                }
            }
        }
        writes.resize(members.len(), Vec::new());
        by_mesh.resize(members.len(), Vec::new());
        by_mesh.iter_mut().for_each(|written| {
            written.sort();
            written.dedup_by(|a, b| a == b && a.0 != "key");
        });
        let start: Vec<(bool, &str, bool)> = members
            .iter()
            .map(|m| match m {
                Member::Own(ini, name) => (false, name.as_str(), own[*ini][name.as_str()]),
                Member::Shared(name) => (true, name.as_str(), false),
            })
            .collect();
        let exact = refined(&start, &writes);
        let loose = refined(&start, &by_mesh);
        let joined = joined(&writes, &exact, &loose);
        let class = numbered(&(0..members.len()).map(|m| (joined[m], if joined[m] { loose[m] } else { exact[m] })).collect::<Vec<_>>());
        let names = spelled(inis, &members, &class);
        let mut of = vec![BTreeMap::new(); inis.len()];
        let mut shared = BTreeMap::new();
        for (m, member) in members.iter().enumerate() {
            match member {
                Member::Own(ini, name) => _ = of[*ini].insert(name.clone(), class[m]),
                Member::Shared(name) => _ = shared.insert(name.clone(), class[m]),
            }
        }
        Self { of, shared, names }
    }

    /// The mod's name for the variable `name` as ini `ini` names it: the bare name for the class most of its inis share,
    /// else spelled with the ini; none for a name no ini of the mod says.
    pub fn name(&self, ini: usize, name: &str) -> Option<&str> {
        let class = self.of.get(ini).and_then(|own| own.get(name)).or_else(|| self.shared.get(name));
        class.map(|&c| self.names[c].as_str())
    }
}

fn refined(start: &[(bool, &str, bool)], writes: &[Vec<Write>]) -> Vec<usize> {
    let mut class = numbered(start);
    loop {
        let signatures: Vec<(usize, Vec<Seen>)> = (0..start.len())
            .map(|m| {
                let mut seen: Vec<Seen> =
                    writes[m].iter().map(|(event, text, w, named)| (event.as_str(), text.as_str(), *w, named.iter().map(|&n| class[n]).collect())).collect();
                seen.sort();
                (class[m], seen)
            })
            .collect();
        let next = numbered(&signatures);
        let done = next.iter().max() == class.iter().max();
        class = next;
        if done {
            return class;
        }
    }
}

fn joined(writes: &[Vec<Write>], exact: &[usize], loose: &[usize]) -> Vec<bool> {
    let mut exacts: BTreeMap<usize, BTreeSet<usize>> = BTreeMap::new();
    (0..exact.len()).for_each(|m| _ = exacts.entry(loose[m]).or_default().insert(exact[m]));
    let frame = |n: usize| writes[n].iter().any(|(event, ..)| !matches!(event.as_str(), "key" | "constants" | "present"));
    let settled = |n: usize| frame(n) || exacts[&loose[n]].len() == 1;
    let mut keyed: Vec<bool> = writes.iter().map(|written| written.iter().all(|(event, ..)| event == "key" || event == "constants")).collect();
    loop {
        let reads_settled = |m: usize| writes[m].iter().flat_map(|(.., named)| named).all(|&n| n == m || keyed[n] || settled(n));
        let next: Vec<bool> = (0..keyed.len()).map(|m| keyed[m] && reads_settled(m)).collect();
        if next == keyed {
            return keyed;
        }
        keyed = next;
    }
}

fn numbered<T: Ord + Clone>(keys: &[T]) -> Vec<usize> {
    let mut ids: BTreeMap<T, usize> = BTreeMap::new();
    keys.iter()
        .map(|k| {
            let next = ids.len();
            *ids.entry(k.clone()).or_insert(next)
        })
        .collect()
}

fn spelled(inis: &[Ini], members: &[Member], class: &[usize]) -> Vec<String> {
    let count = class.iter().max().map_or(0, |m| m + 1);
    let mut names = vec![String::new(); count];
    let mut by_name: BTreeMap<&str, Vec<(usize, usize, usize)>> = BTreeMap::new();
    let mut shared: Vec<&str> = Vec::new();
    for (m, member) in members.iter().enumerate() {
        match member {
            Member::Own(ini, name) => {
                let classes = by_name.entry(name.as_str()).or_default();
                match classes.iter_mut().find(|(c, _, _)| *c == class[m]) {
                    Some((_, size, _)) => *size += 1,
                    None => classes.push((class[m], 1, *ini)),
                }
            }
            Member::Shared(name) => {
                names[class[m]] = name.clone();
                shared.push(name.as_str());
            }
        }
    }
    for (name, mut classes) in by_name {
        classes.sort_by(|a, b| b.1.cmp(&a.1).then(a.2.cmp(&b.2)));
        for (at, (c, _, ini)) in classes.into_iter().enumerate() {
            names[c] = match at == 0 && !shared.contains(&name) {
                true => name.to_string(),
                false => format!("{}\\{name}", class_path(inis[ini].path)),
            };
        }
    }
    names
}

/// An ini's path as a class it writes apart spells it: `/` between folders, ASCII lowercase.
pub fn class_path(ini: &str) -> String {
    ini.replace('\\', "/").to_ascii_lowercase()
}

/// The ini and name of a class one ini writes apart from the others, spelled `<ini path>\<name>`; `None` for a name
/// the mod's inis share and for a namespaced global.
pub fn apart(variable: &str) -> Option<(&str, &str)> {
    variable.rsplit_once('\\').filter(|_| !variable.starts_with('\\'))
}

/// A class an ini under `folder` writes apart, named as it is once `folder` is a mod of its own: by its ini's path from
/// there. `None` where it is no such class.
pub fn rerooted(variable: &str, folder: &str) -> Option<String> {
    let (ini, name) = apart(variable)?;
    let rest = ini.to_ascii_lowercase().strip_prefix(&format!("{}/", folder.replace('\\', "/").to_ascii_lowercase()))?.to_string();
    Some(format!("{rest}\\{name}"))
}

#[cfg(test)]
mod tests;
