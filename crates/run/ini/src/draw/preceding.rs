// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the sections of a mod's inis that draw no mesh bind for a draw before the section drawing it runs. The loader
//! runs every section claiming one draw, the mod's inis together, in rising `match_priority`, and a sheet one binds
//! stays bound for the sections after it: an ini of textures may bind the body's sheets
//! at -15 for the body its mesh ini draws at -10.

use std::collections::{BTreeMap, BTreeSet};

use super::texture::{self, Statement, TextureBinding};
use xxmi_answer::binding::{self, At};
use super::{kept, slot_binding, Bound, Condition, Draws};
use xxmi_syntax::{link::run_target, SectionKind};

struct Bind {
    at: At,
    resource: String,
    file: String,
    condition: Condition,
}

type Claim = (String, u32, u32);

// By priority and then by the name each is registered under, as it is spelled (LOADER §10).
type Order = (i32, String);

struct Dressing {
    claim: Claim,
    order: Order,
    binds: Vec<Bind>,
}

#[derive(Default)]
pub(super) struct Dressings {
    all: Vec<Dressing>,
    own: BTreeMap<String, Order>,
}

struct Entry<'s> {
    no: usize,
    key: &'s str,
    value: &'s str,
}

struct Sections<'s> {
    order: Vec<(String, &'s str)>,
    entries: BTreeMap<String, Vec<Entry<'s>>>,
    settings: BTreeMap<String, super::overrides::Settings<'s>>,
    files: BTreeMap<String, String>,
}

impl<'s> Sections<'s> {
    fn read(source: &'s str, document: &xxmi_syntax::Document<'s>) -> Self {
        let lines = kept::kept(source, document);
        let mut out = Sections { order: Vec::new(), entries: BTreeMap::new(), settings: BTreeMap::new(), files: BTreeMap::new() };
        let mut section: Option<String> = None;
        for (no, line) in document.lines().iter().enumerate() {
            if lines[no].is_empty() {
                continue;
            }
            match line.kind {
                xxmi_syntax::Kind::Header { name } => {
                    let spelled = &source[name.from as usize..name.to as usize];
                    let name = spelled.to_ascii_lowercase();
                    let kind = SectionKind::of(name.as_bytes());
                    if kind == SectionKind::TextureOverride {
                        out.settings.insert(name.clone(), super::overrides::Settings::of(document, no));
                    }
                    if let Some(file) = document.section_at(no as u32).filter(|_| kind == SectionKind::Resource).and_then(|at| xxmi_syntax::resource_at(document, at).file) {
                        out.files.insert(name.clone(), file);
                    }
                    out.order.push((name.clone(), spelled));
                    section = Some(name);
                }
                xxmi_syntax::Kind::Entry { key, value } => {
                    let Some(name) = section.as_ref() else { continue };
                    let (key, value) = (source[key.from as usize..key.to as usize].trim(), source[value.from as usize..value.to as usize].trim());
                    out.entries.entry(name.clone()).or_default().push(Entry { no, key, value });
                }
                _ => {}
            }
        }
        out
    }

    fn files(&self) -> BTreeMap<&str, &str> {
        self.files.iter().map(|(name, file)| (name.as_str(), file.as_str())).collect()
    }

    fn mesh(&self) -> bool {
        let draws = |e: &Entry| ["drawindexed", "draw", "drawindexedinstanced", "drawinstanced", "drawauto"].iter().any(|k| e.key.eq_ignore_ascii_case(k));
        self.entries.values().flatten().any(draws) || self.files().values().any(|file| !texture::is_image(file))
    }

    fn claims<'a>(&'a self, namespace: &'a str) -> impl Iterator<Item = (&'a String, Claim, Order)> + 'a {
        self.order.iter().filter_map(move |(name, spelled)| {
            let settings = self.settings.get(name)?;
            Some((name, (settings.hash()?, settings.first()?, settings.count()?), (settings.priority(), xxmi_syntax::link::spelled(spelled, namespace))))
        })
    }
}

/// The draws an ini's sections claim, each its hash and index range, and whether the ini draws a mesh of its own.
pub fn claims(source: &str) -> (bool, BTreeSet<(String, u32, u32)>) {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    if !has(source, "match_first_index") {
        return (has(source, "drawindexed"), BTreeSet::new());
    }
    let document = xxmi_syntax::Document::parse(source.as_bytes(), xxmi_syntax::Origin::Included);
    let sections = Sections::read(source, &document);
    (sections.mesh(), sections.claims("").map(|(_, claim, _)| claim).collect())
}

pub(super) fn of<'s>(source: &'s str, document: &xxmi_syntax::Document<'s>, conditions: &xxmi_eval::Conditions, (path, host): (&str, &dyn xxmi_host::Host)) -> Dressings {
    if !has(source, "match_first_index") {
        return Dressings::default();
    }
    let sections = Sections::read(source, document);
    let registered = xxmi_syntax::namespace::of_file(document.declared_namespace(), path.as_bytes());
    let registered = String::from_utf8_lossy(registered);
    let own = sections.claims(&registered).map(|(name, _, order)| (name.clone(), order)).collect();
    if sections.mesh() {
        return Dressings { own, all: Vec::new() };
    }
    let files = sections.files();
    let namespace = xxmi_syntax::namespace::of_document(document);
    let mut out = Vec::new();
    for (name, claim, order) in sections.claims(&registered) {
        let mut binds = Vec::new();
        let mut reached = vec![(name.clone(), 0)];
        let mut passes: Vec<String> = Vec::new();
        let mut next = 0;
        while let Some((list, depth)) = reached.get(next).cloned() {
            next += 1;
            for entry in sections.entries.get(&list).into_iter().flatten() {
                if xxmi_syntax::statement::run_phase(entry.key.as_bytes()).is_some() {
                    let target = run_target(entry.value, namespace.as_deref());
                    if sections.entries.contains_key(&target) && depth < xxmi_program::DEPTH && !reached.iter().any(|(had, _)| *had == target) {
                        reached.push((target.clone(), depth + 1));
                    }
                    passes.push(target);
                    continue;
                }
                let at = match xxmi_program::declared_role_of((entry.key, entry.value)).and_then(|said| Some((host.framework().role_of(&said.namespace, &said.spelled)?, said.target))) {
                    Some((role, target)) => Some((At::Role(role), target)),
                    None => slot_binding((entry.key, entry.value)).map(|(slot, target)| (At::Register(slot), target)),
                };
                let Some((at, resource)) = at else { continue };
                let Some(file) = files.get(resource.as_str()).filter(|file| texture::is_image(file)) else { continue };
                binds.push(Bind { at, resource, file: file.to_string(), condition: conditions.at(name, entry.no) });
            }
        }
        for bind in &mut binds {
            if let At::Register(slot) = bind.at {
                if let Some(role) = passes.iter().find_map(|pass| host.framework().sheet(pass, slot)) {
                    bind.at = At::Role(role);
                }
            }
        }
        if !binds.is_empty() {
            out.push(Dressing { claim, order, binds });
        }
    }
    Dressings { all: out, own }
}

pub(super) fn earlier(source: &str, document: &xxmi_syntax::Document<'_>, conditions: &xxmi_eval::Conditions) -> BTreeMap<usize, Vec<usize>> {
    if !has(source, "match_first_index") {
        return BTreeMap::new();
    }
    let sections = Sections::read(source, document);
    let claims: Vec<(usize, Claim, Order)> = sections.claims("").filter_map(|(name, claim, order)| Some((conditions.entry(name)?, claim, order))).collect();
    let mut out = BTreeMap::new();
    for (entry, claim, order) in &claims {
        let mut before: Vec<(&Order, usize)> = claims.iter().filter(|(_, other, below)| other == claim && below < order).map(|(at, _, below)| (below, *at)).collect();
        before.sort_by_key(|&(below, _)| std::cmp::Reverse(below));
        if !before.is_empty() {
            out.insert(*entry, before.into_iter().map(|(_, at)| at).collect());
        }
    }
    out
}

fn has(source: &str, key: &str) -> bool {
    source.as_bytes().windows(key.len()).any(|w| w.eq_ignore_ascii_case(key.as_bytes()))
}

pub(super) fn dress(draws: &mut Draws, at: usize, paths: &[&str], dressings: &[Dressings]) {
    let here = folder(paths.get(at).copied().unwrap_or(""));
    let mut stated: Vec<Statement> = Vec::new();
    let mut bound: Vec<TextureBinding> = Vec::new();
    for call in &mut draws.calls {
        let Some(info) = draws.components.iter().find(|c| c.id == call.component) else { continue };
        let Some(hash) = info.hash.as_deref() else { continue };
        let claim = (hash.to_string(), info.match_first_index, info.match_index_count);
        let own = draws.parts.iter().filter(|(_, part)| **part == call.component).filter_map(|(name, _)| dressings.get(at)?.own.get(name)).filter(|order| order.0 == info.priority).max();
        let Some(own) = own else { continue };
        let mut before: Vec<(&Order, usize, usize, &Bind)> = Vec::new();
        for (from, list) in dressings.iter().enumerate().filter(|(from, _)| *from != at) {
            for dressing in list.all.iter().filter(|d| d.claim == claim && d.order < *own) {
                before.extend(dressing.binds.iter().enumerate().map(|(n, bind)| (&dressing.order, from, n, bind)));
            }
        }
        if before.is_empty() {
            continue;
        }
        before.sort_by_key(|a| std::cmp::Reverse((a.0, a.1, a.2)));
        let mut ways = match call.bound.take() {
            Some(ways) if !ways.is_empty() => ways,
            _ => vec![Bound::none(call.condition.clone())],
        };
        let mut ats: Vec<At> = before.iter().map(|(_, _, _, bind)| bind.at).collect();
        ats.sort();
        ats.dedup();
        for at_one in ats {
            let mut split = Vec::with_capacity(ways.len());
            for way in ways {
                if holds(&way, at_one) {
                    split.push(way);
                    continue;
                }
                let mut rest = way.condition.clone();
                for (order, from, _, bind) in before.iter().filter(|(_, _, _, bind)| bind.at == at_one) {
                    let part = rest.and(&bind.condition);
                    if !part.is_never() {
                        let resource = format!("{}\\{}", paths.get(*from).copied().unwrap_or("").to_ascii_lowercase(), bind.resource);
                        let mut worn = Bound { condition: part.clone(), ..way.clone() };
                        let file = xxmi_syntax::link::moved(folder(paths.get(*from).copied().unwrap_or("")), here, &bind.file);
                        binding::bind(&mut worn, at_one, (&resource, &file, order.0), call.component, (&mut stated, &mut bound));
                        split.push(worn);
                    }
                    rest = rest.and(&bind.condition.not());
                    if rest.is_never() {
                        break;
                    }
                }
                if !rest.is_never() {
                    split.push(Bound { condition: rest, ..way });
                }
            }
            ways = split;
        }
        call.bound = Some(ways);
    }
    draws.statements.extend(stated);
    draws.textures.extend(bound);
}

fn holds(way: &Bound, at: At) -> bool {
    match at {
        At::Role(role) => way.roles.iter().any(|(had, _)| *had == role),
        At::Register(register) => way.registers.iter().any(|(had, _)| *had == register),
    }
}

fn folder(path: &str) -> &str {
    path.rfind(['\\', '/']).map_or("", |at| &path[..at])
}

#[cfg(test)]
mod tests;
