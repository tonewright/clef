// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the sections of a mod's inis that draw no mesh bind for a draw before the section drawing it runs. The loader
//! runs every section claiming one draw, the mod's inis together, in rising `match_priority`, and a sheet one binds
//! stays bound for the sections after it: an ini of textures may bind the body's sheets
//! at -15 for the body its mesh ini draws at -10.

use std::collections::{BTreeMap, BTreeSet};

use super::texture::{self, At, Statement, TextureBinding};
use super::{kept, slot_binding, Bound, Condition, Draws};
use xxmi_syntax::{link::run_target, SectionKind};

struct Bind {
    at: At,
    resource: String,
    file: String,
    condition: Condition,
}

pub(super) struct Dressing {
    claim: (String, u32, u32),
    priority: i32,
    binds: Vec<Bind>,
}

struct Entry<'s> {
    no: usize,
    key: &'s str,
    value: &'s str,
}

struct Sections<'s> {
    order: Vec<String>,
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
                    let name = source[name.from as usize..name.to as usize].to_ascii_lowercase();
                    let kind = SectionKind::of(name.as_bytes());
                    if kind == SectionKind::TextureOverride {
                        out.settings.insert(name.clone(), super::overrides::Settings::of(document, no));
                    }
                    if let Some(file) = document.section_at(no as u32).filter(|_| kind == SectionKind::Resource).and_then(|at| xxmi_syntax::resource_at(document, at).file) {
                        out.files.insert(name.clone(), file);
                    }
                    out.order.push(name.clone());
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

    fn claims(&self) -> impl Iterator<Item = (&String, (String, u32, u32), i32)> + '_ {
        self.order.iter().filter_map(|name| {
            let settings = self.settings.get(name)?;
            Some((name, (settings.hash()?, settings.first()?, settings.count()?), settings.priority()))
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
    (sections.mesh(), sections.claims().map(|(_, claim, _)| claim).collect())
}

pub(super) fn of<'s>(source: &'s str, document: &xxmi_syntax::Document<'s>, conditions: &xxmi_eval::Conditions, host: &dyn xxmi_host::Host) -> Vec<Dressing> {
    if !has(source, "match_first_index") {
        return Vec::new();
    }
    let sections = Sections::read(source, document);
    if sections.mesh() {
        return Vec::new();
    }
    let files = sections.files();
    let namespace = xxmi_syntax::namespace::of_document(document);
    let mut out = Vec::new();
    for (name, claim, priority) in sections.claims() {
        let mut binds = Vec::new();
        let mut reached = vec![name.clone()];
        let mut passes: Vec<String> = Vec::new();
        let mut next = 0;
        while let Some(list) = reached.get(next).cloned() {
            next += 1;
            for entry in sections.entries.get(&list).into_iter().flatten() {
                if xxmi_syntax::statement::run_phase(entry.key.as_bytes()).is_some() {
                    let target = run_target(entry.value, namespace.as_deref());
                    if sections.entries.contains_key(&target) && !reached.contains(&target) && reached.len() < xxmi_program::DEPTH {
                        reached.push(target.clone());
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
            out.push(Dressing { claim, priority, binds });
        }
    }
    out
}

pub(super) fn earlier(source: &str, document: &xxmi_syntax::Document<'_>, conditions: &xxmi_eval::Conditions) -> BTreeMap<usize, Vec<usize>> {
    if !has(source, "match_first_index") {
        return BTreeMap::new();
    }
    let sections = Sections::read(source, document);
    let claims: Vec<(usize, (String, u32, u32), i32)> = sections.claims().filter_map(|(name, claim, priority)| Some((conditions.entry(name)?, claim, priority))).collect();
    let mut out = BTreeMap::new();
    for (entry, claim, priority) in &claims {
        let mut before: Vec<(i32, usize)> = claims.iter().filter(|(_, other, below)| other == claim && below < priority).map(|&(at, _, below)| (below, at)).collect();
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

pub(super) fn dress(draws: &mut Draws, at: usize, paths: &[&str], dressings: &[Vec<Dressing>]) {
    let here = folder(paths.get(at).copied().unwrap_or(""));
    let mut stated: Vec<Statement> = Vec::new();
    let mut bound: Vec<TextureBinding> = Vec::new();
    for call in &mut draws.calls {
        let Some(info) = draws.components.iter().find(|c| c.id == call.component) else { continue };
        let Some(hash) = info.hash.as_deref() else { continue };
        let claim = (hash.to_string(), info.match_first_index, info.match_index_count);
        let mut before: Vec<(i32, usize, usize, &Bind)> = Vec::new();
        for (from, list) in dressings.iter().enumerate().filter(|(from, _)| *from != at) {
            for dressing in list.iter().filter(|d| d.claim == claim && d.priority < info.priority) {
                before.extend(dressing.binds.iter().enumerate().map(|(n, bind)| (dressing.priority, from, n, bind)));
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
                for (priority, from, _, bind) in before.iter().filter(|(_, _, _, bind)| bind.at == at_one) {
                    let part = rest.and(&bind.condition);
                    if !part.is_never() {
                        let resource = format!("{}\\{}", paths.get(*from).copied().unwrap_or("").to_ascii_lowercase(), bind.resource);
                        let mut worn = Bound { condition: part.clone(), ..way.clone() };
                        let file = relative(&here, &folder(paths.get(*from).copied().unwrap_or("")), &bind.file);
                        texture::bind(&mut worn, at_one, (&resource, &file, *priority), call.component, (&mut stated, &mut bound));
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

fn folder(path: &str) -> Vec<String> {
    let mut parts: Vec<String> = path.split(['\\', '/']).filter(|p| !p.is_empty()).map(str::to_string).collect();
    parts.pop();
    parts
}

fn relative(from: &[String], to: &[String], file: &str) -> String {
    let shared = from.iter().zip(to).take_while(|(a, b)| a.eq_ignore_ascii_case(b)).count();
    let up = std::iter::repeat_n("..", from.len() - shared).map(str::to_string);
    up.chain(to[shared..].iter().cloned()).chain([file.replace('\\', "/")]).collect::<Vec<_>>().join("/")
}

#[cfg(test)]
mod tests;
