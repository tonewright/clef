// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The `[CustomShader*]` sections that blend, and the draws the community's tooling moves into them.

use std::collections::BTreeMap;

use super::*;
use xxmi_blend::{Blend, Factors, Target};

/// Every section that sets a blend state, lowercased.
///
/// A component that `run`s one of these is drawn see-through. Collected in its
/// own pass because a `run` routinely precedes the section it names — an ini is
/// not required to be in dependency order, and 3DMigoto does not read it that
/// way either.
///
/// Only *transparent* blends count. `blend = ADD ONE ZERO` is the opaque
/// identity written out longhand, and treating it as transparency would make a
/// component vanish into the background rather than sit in front of it.
/// A section that blends: what it asks for, and the draws moved into it.
#[derive(Debug, Clone)]
pub(crate) struct Blending {
    /// Whether the section blends at all; one that only draws is here for its draws.
    pub(crate) blends: bool,
    pub(crate) fade: Fade,
    /// The draws the section lists, in its own order.
    ///
    /// Present because the community's tooling *moves* the draw here rather
    /// than leaving it in the component and setting state around it — the
    /// component keeps a `run` where its `drawindexed` used to be. A reader
    /// that only classified sections would drop these on the floor, and the
    /// parts would not be rendered at all.
    pub(crate) draws: Vec<Moved>,
    pub(crate) runs: Vec<Run>,
}

/// A `run =` in a list: the section it names, its line, and, for a list another ini declares, the condition it
/// sits under there.
#[derive(Debug, Clone)]
pub(crate) struct Run {
    pub(crate) to: String,
    pub(crate) at: usize,
    pub(crate) there: Option<Condition>,
}

/// What a list is said to run where it draws by no range this reads: the caller's own draw again, or counts the mod works out.
pub(crate) const UNCOUNTED: &str = "draw";

pub(crate) fn uncounted(key: &str, value: &str) -> bool {
    let again = key.eq_ignore_ascii_case("draw") && value.trim().eq_ignore_ascii_case("from_caller");
    again || key.eq_ignore_ascii_case("drawindexed") && xxmi_syntax::value::draw_indexed(value).is_some_and(|[count, ..]| count.trim().parse::<u32>().is_err())
}

/// What a list is said to run where it skips its caller's draw of the game's part: `handling = skip` or `ib = null`.
pub(crate) const SKIPS: &str = "handling";

fn hides(key: &str, value: &str) -> bool {
    let value = value.trim();
    key.eq_ignore_ascii_case("handling") && value.eq_ignore_ascii_case("skip") || key.eq_ignore_ascii_case("ib") && value.eq_ignore_ascii_case("null")
}

/// One draw living in a `[CustomShader*]` on a component's behalf.
#[derive(Debug, Clone)]
pub(crate) struct Moved {
    pub(crate) count: Option<u32>,
    pub(crate) first_index: Option<u32>,
    pub(crate) base: Option<i32>,
    /// Whether it draws the whole index buffer bound where it runs (`drawindexed = auto`), its range left to a reader.
    pub(crate) whole: bool,
    pub(crate) label: Option<String>,
    /// The line of the file it sits on, so the call it becomes can be given the
    /// ordinal of the line somebody would have to edit to change it — which is
    /// here, not in the component that ran it.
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

///
/// `lines` are what [`xxmi_syntax::kept::kept`] makes of `document`, parsed from `source`: the walk goes by what the loader
/// found each line to be, and splits no text it already split.
pub(crate) fn blending_sections(
    source: &str,
    document: &xxmi_syntax::Document,
    lines: &[&str],
    dresses: bool,
) -> (BTreeMap<String, Blending>, Vec<Claimed>) {
    let mut out: BTreeMap<String, Blending> = BTreeMap::new();
    // What each override says about being a part of the mesh, gathered here because this pass already reads every
    // line of every section and a second walk for four keys cost 16 ms over a real library.
    let mut claimed: Vec<Claimed> = Vec::new();
    let mut section: Option<String> = None;
    // Which of `claimed` the lines below belong to, so that a line costs no comparison of section names.
    let mut here: Option<usize> = None;
    // The opacity a `BLEND_FACTOR` section carries, gathered per section
    // because the three colour channels are written as separate lines.
    let mut factors: BTreeMap<String, BTreeMap<String, Option<f32>>> = BTreeMap::new();
    let mut moved: BTreeMap<String, Vec<Moved>> = BTreeMap::new();
    let mut ran: BTreeMap<String, Vec<Run>> = BTreeMap::new();
    let mut blends: BTreeMap<String, BTreeMap<Target, Option<Factors>>> = BTreeMap::new();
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

        // `blend_factor[0] = 0.5` — the opacity, one channel per line, which is
        // how the community's tooling writes it. Only the colour channels are
        // read: the fourth is alpha and the technique pins it to 1.
        if let Some(rest) = strip_prefix_ci(key, "blend_factor") {
            let channel = rest.trim().trim_start_matches('[').trim_end_matches(']');
            if matches!(channel, "0" | "1" | "2") {
                factors.entry(name.clone()).or_default().entry(channel.to_string()).or_insert_with(|| value.trim().parse::<f32>().ok());
            }
            continue;
        }

        if let Some(target) = Target::of(key, "blend") {
            blends.entry(name.clone()).or_default().entry(target).or_insert_with(|| Factors::read(value));
        }
    }
    for (name, said) in blends {
        let blending = Target::each(|target| said.get(&target).and_then(Option::as_ref)).into_iter().flatten().find(|factors| Blend::of(factors).is_some());
        if let Some(fade) = blending.and_then(Fade::of) {
            out.insert(name, Blending { blends: true, fade, draws: Vec::new(), runs: Vec::new() });
        }
    }
    // A factor is only meaningful where the blend actually reads one, so it is
    // applied over the sections already found rather than standing alone.
    for (name, draws) in moved {
        match out.get_mut(&name) {
            Some(found) => found.draws = draws,
            None => {
                out.insert(name, Blending { blends: false, fade: Fade::Constant(1.0), draws, runs: Vec::new() });
            }
        }
    }
    for (name, runs) in ran {
        out.entry(name).or_insert(Blending { blends: false, fade: Fade::Constant(1.0), draws: Vec::new(), runs: Vec::new() }).runs = runs;
    }
    for (name, channels) in factors {
        // Only over a blend that reads a constant. Beside a `SRC_ALPHA` the
        // same lines are a leftover the hardware never looks at, and honouring
        // one would fade a draw whose texture had already decided.
        if let Some(Blending {
            fade: Fade::Constant(opacity),
            ..
        }) = out.get_mut(&name)
        {
            // The mean of the three, because they are an opacity *times a
            // per-channel tint* and this shader has one number to put it in.
            // Equal in the ordinary case, which is what the tooling writes
            // unless somebody asked for a tint.
            //
            // Rounded, because the mean of three equal `f32`s is not one of
            // them: three of `0.85` average to `0.8500001`, and a caller that
            // writes this number into a file a person reads writes that. Four
            // places is past anything an author states and past anything an
            // eye can tell apart.
            let channels: Vec<f32> = channels.into_values().flatten().collect();
            if !channels.is_empty() {
                *opacity = stated(channels.iter().sum::<f32>() / channels.len() as f32);
            }
        }
    }
    (out, claimed)
}

pub(crate) fn stated(opacity: f32) -> f32 {
    ((opacity * 10_000.0).round() / 10_000.0).clamp(0.0, 1.0)
}

pub(crate) fn into_namespace(namespace: &str, name: &str, declared: impl Fn(&str) -> bool) -> Option<String> {
    let low = name.to_ascii_lowercase();
    (!namespace.is_empty() && !name.contains('\\') && declared(&low)).then(|| xxmi_syntax::namespace::qualified(namespace, &low))
}

/// Every list `first` reaches, in the order the loader first enters each, under the conditions of every way to it:
/// the run that reached `first` (`from`), then each run on the way as `hop` reads its line.
pub(crate) fn chain<'a>(first: &str, from: Condition, here: &'a BTreeMap<String, Blending>, elsewhere: &'a BTreeMap<String, Blending>, hop: impl Fn(&Run) -> Condition) -> Vec<(&'a Blending, Condition)> {
    ways(first, from, here, elsewhere, hop).into_iter().filter_map(|(name, when)| Some((here.get(name).or_else(|| elsewhere.get(name))?, when))).collect()
}

/// The names [`chain`] reaches, those no ini read here declares among them.
pub(crate) fn ways<'a>(first: &'a str, from: Condition, here: &'a BTreeMap<String, Blending>, elsewhere: &'a BTreeMap<String, Blending>, hop: impl Fn(&Run) -> Condition) -> Vec<(&'a str, Condition)> {
    walk(first, from, |name| here.get(name).or_else(|| elsewhere.get(name)).map(|list| list.runs.iter().map(|run| (run.to.as_str(), hop(run))).collect()).unwrap_or_default())
}

/// Each section reached from `first` by `next`'s runs, in the order first reached, under the disjunction of the
/// conjunctions along every way to it; no deeper than the loader runs.
pub(crate) fn walk<'a>(first: &'a str, from: Condition, next: impl Fn(&'a str) -> Vec<(&'a str, Condition)>) -> Vec<(&'a str, Condition)> {
    let mut out: Vec<(&str, Condition)> = Vec::new();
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

/// The mesh's parts: which override sections they are, and which part each one is.
///
/// **A part is an override that draws a piece of the game's mesh**, or one that claims a piece and says which part
/// of the mod's own numbering it is. What it is called decides nothing: `[TextureOverrideComponent3]` is the
/// community tooling's habit, and a mod that writes `[TextureOverrideBody]` with a `hash`, a `match_first_index`
/// and a draw replaces the same geometry the same way -- which it could not say before.
///
/// A part the mod numbered keeps that number, because the mod's own other inis address it by that and nothing
/// else: a `Textures.ini` that dresses part 3 states nothing about it but the name. Step 6 places a sheet by the
/// register a draw binds it at, and then the number here is the range's alone. The rest are numbered by the range
/// they claim, which is the order the game issues them in: over a real library that agrees with the tooling's
/// numbering for 1,065 of the 1,082 inis that number their sections at all.
///
/// A section that claims a range and draws nothing is *not* made a part unless the mod numbered it, or skips the game's
/// draw and merges its bones into a skeleton of its own: it is the mod dressing what the game draws there, and a part
/// that replaces geometry with nothing removes it. What it draws is what every list it reaches draws, in this ini or another of the mod.
pub(super) fn parts(claimed: &[Claimed], blending: &BTreeMap<String, Blending>, (elsewhere, followed): (&lists::Elsewhere, &[(&str, &str)]), merges: &dyn Fn(&str) -> bool) -> BTreeMap<String, u32> {
    let mut found: Vec<(u32, usize, &str, Option<u32>)> = Vec::new();
    for (at, one) in claimed.iter().enumerate() {
        let (drawn_after, follows) = (followed.iter().any(|&(part, _)| part == one.name), followed.iter().any(|&(_, after)| after == one.name));
        let draws = (one.draws && !follows) || (drawn_after && one.hides != Some(true)) || one.runs.iter().any(|to| elsewhere.reached(blending, to, Condition::always(), |_| Condition::always()).iter().any(|(found, _)| !found.draws.is_empty()));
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
