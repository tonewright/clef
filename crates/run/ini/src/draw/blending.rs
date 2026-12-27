// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `[CustomShader*]` sections that blend, and the draws the community's tooling moves into them.

use std::collections::BTreeMap;

use super::*;
use xxmi_blend::{Fade, Target};

#[derive(Debug, Clone)]
pub(crate) struct Blending {
    pub(crate) fade: Option<Option<Fade>>,
    pub(crate) draws: Vec<Moved>,
    pub(crate) runs: Vec<Run>,
}

#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub(crate) to: String,
    pub(crate) at: usize,
    pub(crate) there: Option<Condition>,
}

pub(crate) const UNCOUNTED: &str = "draw";

pub(crate) fn uncounted(key: &str, value: &str) -> bool {
    let again = key.eq_ignore_ascii_case("draw") && value.trim().eq_ignore_ascii_case("from_caller");
    again || key.eq_ignore_ascii_case("drawindexed") && xxmi_syntax::value::draw_indexed(value).is_some_and(|[count, ..]| count.trim().parse::<u32>().is_err())
}

pub(crate) const SKIPS: &str = "handling";

fn hides(key: &str, value: &str) -> bool {
    let value = value.trim();
    key.eq_ignore_ascii_case("handling") && value.eq_ignore_ascii_case("skip") || key.eq_ignore_ascii_case("ib") && value.eq_ignore_ascii_case("null")
}

#[derive(Debug, Clone)]
pub(crate) struct Moved {
    pub(crate) count: Option<u32>,
    pub(crate) first_index: Option<u32>,
    pub(crate) base: Option<i32>,
    pub(crate) whole: bool,
    pub(crate) label: Option<String>,
    pub(crate) at: usize,
    pub(crate) there: Option<Condition>,
    pub(crate) beside: Option<usize>,
}

impl Moved {
    pub(crate) fn handed(&self) -> bool {
        self.count.is_none() || self.first_index.is_none()
    }

    pub(crate) fn ranges(&self, conditions: &xxmi_eval::Conditions, entry: Option<usize>, run: usize) -> Vec<Range> {
        if let (Some(count), Some(first)) = (self.count, self.first_index) {
            return vec![Range { count, first, filed: false, when: Condition::always() }];
        }
        let mut out: Vec<Range> = Vec::new();
        for way in conditions.runs_beside(entry, run, self.key(conditions)) {
            let Some((count, first)) = way.drew() else { continue };
            let (filed, when) = (way.filed(), Condition::of(&way.when));
            match out.iter_mut().find(|had| (had.count, had.first, had.filed) == (count, first, filed)) {
                Some(had) => had.when = had.when.or(&when),
                None => out.push(Range { count, first, filed, when }),
            }
        }
        out
    }

    pub(crate) fn under(&self, conditions: &xxmi_eval::Conditions, (entry, run): (Option<usize>, usize), here: &Condition) -> Option<Condition> {
        let reached = self.beside.map_or_else(|| self.there.is_none().then(|| conditions.reached_by(entry, run, self.at)).flatten(), |file| conditions.within_beside(entry, run, (file, self.at)));
        let otherwise = || here.and(&self.there.clone().unwrap_or_else(|| conditions.within(entry, self.at)));
        reached.map_or_else(|| Some(otherwise()), |when| (self.beside.is_some() || !when.is_never()).then_some(when))
    }

    pub(crate) fn blended(&self, conditions: &xxmi_eval::Conditions, (entry, run): (Option<usize>, usize), fade: Option<Fade>) -> Option<Condition> {
        let told = conditions.runs_beside(entry, run, self.beside.map(|file| (file, self.at)).or_else(|| conditions.handed(self.at)));
        let ways: Vec<_> = told.iter().filter(|way| xxmi_eval::fade(&way.shaders) == fade).map(|way| &*way.when).collect();
        (!told.is_empty()).then(|| conditions.any_of(&ways))
    }

    pub(super) fn entered(&self, conditions: &xxmi_eval::Conditions, entry: Option<usize>, run: usize, filed: bool) -> super::walked::Entered {
        let here = !self.handed() && self.beside.is_none();
        super::walked::Entered { entry, line: if here { self.at } else { run }, beside: if here { None } else { self.key(conditions) }, filed: self.handed().then_some(filed) }
    }

    fn key(&self, conditions: &xxmi_eval::Conditions) -> Option<(usize, usize)> {
        match self.beside {
            Some(file) => Some((file, self.at)),
            None => conditions.handed(self.at),
        }
    }
}

pub(crate) struct Range {
    pub(crate) count: u32,
    pub(crate) first: u32,
    pub(crate) filed: bool,
    pub(crate) when: Condition,
}

pub(crate) fn blending_sections(
    source: &str,
    document: &xxmi_syntax::Document,
    lines: &[&str],
    dresses: bool,
) -> (BTreeMap<String, Blending>, Vec<Claimed>) {
    let mut out: BTreeMap<String, Blending> = BTreeMap::new();
    let mut claimed: Vec<Claimed> = Vec::new();
    let mut section: Option<String> = None;
    // Which of `claimed` the lines below belong to, so that a line costs no comparison of section names.
    let mut here: Option<usize> = None;
    let mut blends: BTreeMap<String, Vec<(&str, &str)>> = BTreeMap::new();
    let mut moved: BTreeMap<String, Vec<Moved>> = BTreeMap::new();
    let mut ran: BTreeMap<String, Vec<Run>> = BTreeMap::new();
    // The `; Draw Component 4 Zlg` comment above a moved draw is the only name
    // it has, and it is the same convention the component sections use.
    let mut label: Option<String> = None;
    for (no, raw) in lines.iter().copied().enumerate() {
        if raw.is_empty() {
            continue;
        }
        let (key, value) = match document.lines()[no].kind {
            xxmi_syntax::Kind::Comment => {
                if let Some(rest) = strip_prefix_ci(raw[1..].trim(), "Draw Component") {
                    label = super::part_label(rest);
                }
                continue;
            }
            xxmi_syntax::Kind::Header { name } => {
                let header = name;
                let name = source[name.from as usize..name.to as usize].to_ascii_lowercase();
                here = None;
                if SectionKind::of(name.as_bytes()) == SectionKind::TextureOverride {
                    here = match claimed.iter().position(|had| had.name == name) {
                        Some(at) => Some(at),
                        None => {
                            let numbered = xxmi_syntax::numbered_part(&name);
                            claimed.push(Claimed {
                                name: name.clone(),
                                spelled: if dresses { source[header.from as usize..header.to as usize].to_string() } else { String::new() },
                                numbered,
                                first: None,
                                claims: false,
                                skips: false,
                                hides: None,
                                draws: false,
                                hash: None,
                                binds: false,
                                blocks: false,
                                swaps: false,
                                runs: Vec::new(),
                            });
                            Some(claimed.len() - 1)
                        }
                    };
                    let settings = super::overrides::Settings::of(document, no);
                    if let Some(at) = here {
                        (claimed[at].hash, claimed[at].first) = (settings.hash(), settings.first());
                    }
                }
                section = Some(name);
                label = None;
                continue;
            }
            xxmi_syntax::Kind::Entry { key, value } => (xxmi_syntax::statement::unphased(&source[key.from as usize..key.to as usize]), &source[value.from as usize..value.to as usize]),
            _ => continue,
        };
        let Some(name) = section.as_ref() else {
            continue;
        };
        // On the first byte: this reads every line of every ini, and three keys of them say anything here.
        if let Some(part) = here
            .filter(|_| matches!(key.as_bytes().first().map(u8::to_ascii_lowercase), Some(b'm' | b'd' | b'i')) || xxmi_syntax::statement::may_run(key.as_bytes()) || key.eq_ignore_ascii_case("handling") || (dresses && matches!(key.as_bytes().first().map(u8::to_ascii_lowercase), Some(b'h' | b'i' | b't' | b'v'))))
            .map(|at| &mut claimed[at])
        {
            if key.eq_ignore_ascii_case("match_first_index") || key.eq_ignore_ascii_case("match_index_count") {
                part.claims = true;
            } else if key.eq_ignore_ascii_case("drawindexed") {
                part.draws = true;
            } else if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
                part.runs.push(value.trim().to_ascii_lowercase());
            } else if key.eq_ignore_ascii_case("this") {
                part.swaps = true;
            } else if (dresses && key.eq_ignore_ascii_case("handling")) || matches!(xxmi_syntax::slot(key), Some((Register::Index | Register::Vertex, _))) {
                part.blocks = true;
            }
            if key.eq_ignore_ascii_case("handling") {
                part.skips |= value.trim().eq_ignore_ascii_case("skip");
            } else if key.eq_ignore_ascii_case("ib") {
                part.hides = Some(part.hides.unwrap_or(true) && value.trim().eq_ignore_ascii_case("null"));
            } else if xxmi_syntax::ascii::starts_with_ci(key.trim(), "resource\\") {
                part.binds = true;
            }
        }

        if uncounted(key, value) && SectionKind::of(name.as_bytes()).run().is_some() {
            ran.entry(name.clone()).or_default().push(Run { to: UNCOUNTED.to_string(), at: no, there: None });
        }
        if hides(key, value) && SectionKind::of(name.as_bytes()).run().is_some() {
            ran.entry(name.clone()).or_default().push(Run { to: SKIPS.to_string(), at: no, there: None });
        }
        if key.eq_ignore_ascii_case("drawindexed") {
            let whole = value.trim().eq_ignore_ascii_case("auto");
            let stated = xxmi_syntax::value::draw_indexed(value).map(|[count, first, base]| (count.trim().parse().ok(), first.trim().parse().ok(), base.trim().parse().ok()));
            if let Some((count, first_index, base)) = stated.or(whole.then_some((Some(0), Some(0), None))) {
                moved.entry(name.clone()).or_default().push(Moved {
                    count,
                    first_index,
                    base,
                    whole,
                    label: label.clone(),
                    at: no,
                    there: None,
                    beside: None,
                });
            }
            continue;
        }
        if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() && SectionKind::of(name.as_bytes()).run().is_some() {
            ran.entry(name.clone()).or_default().push(Run { to: value.trim().to_ascii_lowercase(), at: no, there: None });
            continue;
        }

        if Target::of(key, "blend").is_some() || Target::of(key, "blend_factor").is_some() {
            blends.entry(name.clone()).or_default().push((key, value));
        }
    }
    for (name, said) in blends {
        out.insert(name, Blending { fade: Fade::stated(said.into_iter()), draws: Vec::new(), runs: Vec::new() });
    }
    for (name, draws) in moved {
        match out.get_mut(&name) {
            Some(found) => found.draws = draws,
            None => {
                out.insert(name, Blending { fade: None, draws, runs: Vec::new() });
            }
        }
    }
    for (name, runs) in ran {
        out.entry(name).or_insert(Blending { fade: None, draws: Vec::new(), runs: Vec::new() }).runs = runs;
    }
    (out, claimed)
}

pub(crate) fn into_namespace(namespace: &str, name: &str, declared: impl Fn(&str) -> bool) -> Option<String> {
    let low = name.to_ascii_lowercase();
    (!namespace.is_empty() && !name.contains('\\') && declared(&low)).then(|| xxmi_syntax::namespace::qualified(namespace, &low))
}

pub(crate) type Reached<'a> = (&'a Blending, Option<Fade>, Condition);

pub(crate) fn chain<'a>(first: &'a str, from: Condition, here: &'a BTreeMap<String, Blending>, elsewhere: &'a BTreeMap<String, Blending>, hop: impl Fn(&Run) -> Condition) -> Vec<Reached<'a>> {
    let list = |name: &str| here.get(name).or_else(|| elsewhere.get(name));
    let entered = |name: &'a str, under: Option<Fade>| (name, list(name).and_then(|list| list.fade).unwrap_or(under));
    let next = |(name, fade): (&'a str, Option<Fade>)| list(name).map(|list| list.runs.iter().map(|run| (entered(&run.to, fade), hop(run))).collect()).unwrap_or_default();
    walk(entered(first, None), from, next).into_iter().filter_map(|((name, fade), when)| Some((list(name)?, fade, when))).collect()
}

pub(crate) fn ways<'a>(first: &'a str, from: Condition, here: &'a BTreeMap<String, Blending>, elsewhere: &'a BTreeMap<String, Blending>, hop: impl Fn(&Run) -> Condition) -> Vec<(&'a str, Condition)> {
    walk(first, from, |name| here.get(name).or_else(|| elsewhere.get(name)).map(|list| list.runs.iter().map(|run| (run.to.as_str(), hop(run))).collect()).unwrap_or_default())
}

pub(crate) fn walk<K: Copy + PartialEq>(first: K, from: Condition, next: impl Fn(K) -> Vec<(K, Condition)>) -> Vec<(K, Condition)> {
    let mut out: Vec<(K, Condition)> = Vec::new();
    let mut ways = vec![(first, from, 1)];
    while let Some((name, when, depth)) = ways.pop() {
        if depth > xxmi_program::DEPTH {
            continue;
        }
        match out.iter_mut().find(|(had, _)| *had == name) {
            Some((_, had)) => {
                let more = had.or(&when);
                if more == *had {
                    continue;
                }
                *had = more;
            }
            None => out.push((name, when.clone())),
        }
        ways.extend(next(name).into_iter().rev().map(|(to, hop)| (to, when.and(&hop), depth + 1)));
    }
    out
}

pub(super) fn parts(claimed: &[Claimed], blending: &BTreeMap<String, Blending>, (elsewhere, followed): (&lists::Elsewhere, &[(&str, &str)]), merges: &dyn Fn(&str) -> bool) -> BTreeMap<String, u32> {
    let mut found: Vec<(u32, usize, &str, Option<u32>)> = Vec::new();
    for (at, one) in claimed.iter().enumerate() {
        let (drawn_after, follows) = (followed.iter().any(|&(part, _)| part == one.name), followed.iter().any(|&(_, after)| after == one.name));
        let draws = (one.draws && !follows) || (drawn_after && one.hides != Some(true)) || one.runs.iter().any(|to| elsewhere.reached(blending, to, Condition::always(), |_| Condition::always()).iter().any(|(found, ..)| !found.draws.is_empty()));
        if draws || one.numbered.is_some() || (one.claims && one.skips && merges(&one.name)) {
            found.push((one.first.unwrap_or(u32::MAX), at, &one.name, one.numbered));
        }
    }
    found.sort_by_key(|(first, at, _, _)| (*first, *at));
    let taken: BTreeSet<u32> = found.iter().filter_map(|(_, _, _, numbered)| *numbered).collect();
    let mut free = (0..).filter(|n| !taken.contains(n));
    found
        .into_iter()
        .map(|(_, _, name, numbered)| (name.to_string(), numbered.unwrap_or_else(|| free.next().unwrap_or(u32::MAX))))
        .collect()
}

#[cfg(test)]
mod tests;
