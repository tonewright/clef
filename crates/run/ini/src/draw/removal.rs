// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[TextureOverride*]` section read for the game object it removes: see [`super::Removal`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::blending::UNCOUNTED;
use super::overrides::Settings;
use super::walked::{self, Walked};
use super::{Condition, DrawCall};
use xxmi_syntax::ascii::starts_with_ci;

/// A section that removes one of the game's objects, or the one part of it whose range it states: a hash,
/// `handling = skip` or `ib = null`, and no draw or `run` of a list the file declares or the loader holds beside it.
///
/// The same keyword beside a draw is a component somebody replaces, and in a
/// `[ShaderOverride*]` it removes draws by shader rather than an object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Removal {
    /// The section's name as the file spells it, without its brackets.
    pub section: String,
    /// The last `hash =` in it, lowercased: the one the loader matches on.
    pub hash: String,
    /// The OR of every branch a `handling = skip` in it sits under.
    pub condition: Condition,
    /// The range it states, `(first, count)`: the one part it removes; the whole object where it states none. A count
    /// of 0 is a `match_first_index` stated alone: the part starting there, as long as the object's shape says.
    pub part: Option<(u32, u32)>,
}

pub(super) struct Removing {
    section: String,
    hash: Option<String>,
    skip: Condition,
    nulled: Condition,
    draws: bool,
    bound: bool,
    range: Option<Option<(u32, u32)>>,
    runs: Vec<(String, Condition)>,
    entry: Option<usize>,
}

impl Removing {
    pub(super) fn of(section: &str, settings: &Settings, entry: Option<usize>) -> Removing {
        let range = settings.ranged().then(|| match settings.counted() {
            true => settings.first().zip(settings.count()).filter(|(_, count)| *count != 0),
            false => settings.first().map(|first| (first, 0)),
        });
        Removing { section: section.to_string(), hash: settings.hash(), skip: Condition::never(), nulled: Condition::never(), draws: false, bound: false, range, runs: Vec::new(), entry }
    }

    pub(super) fn read(&mut self, key: &str, value: &str, when: &dyn Fn() -> Condition) {
        if !matches!(key.as_bytes().first(), Some(b'h' | b'H' | b'd' | b'D' | b'i' | b'I' | b'v' | b'V')) && !xxmi_syntax::statement::may_run(key.as_bytes()) {
            return;
        }
        if key.eq_ignore_ascii_case("handling") {
            if value.eq_ignore_ascii_case("skip") {
                self.skip = self.skip.or(&when());
            }
        } else if key.eq_ignore_ascii_case("ib") {
            let when = when();
            let null = value.trim().eq_ignore_ascii_case("null");
            self.bound |= !null;
            self.nulled = match null {
                true => self.nulled.or(&when),
                false => self.nulled.and(&when.not()),
            };
        } else if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
            self.runs.push((value.to_ascii_lowercase(), when()));
        } else if matches!(xxmi_syntax::slot(key), Some((xxmi_syntax::Register::Vertex, _))) {
            self.bound = true;
        } else if starts_with_ci(key, "draw") {
            self.draws = true;
            self.runs.extend(super::blending::uncounted(key, value).then(|| (UNCOUNTED.to_string(), when())));
        }
    }

    pub(super) fn finish(self) -> Option<Read> {
        let part = match self.range {
            None => None,
            Some(stated) => Some(stated?),
        };
        Some(Read { removal: Removal { section: self.section, hash: self.hash?, condition: self.skip.or(&self.nulled), part }, runs: self.runs, draws: self.draws, bound: self.bound, entry: self.entry })
    }
}

pub(super) struct Read {
    removal: Removal,
    runs: Vec<(String, Condition)>,
    draws: bool,
    bound: bool,
    entry: Option<usize>,
}

type Reached<'a> = &'a dyn Fn(&str, &Condition, Option<usize>) -> Condition;

pub(super) struct Standing {
    pub(super) removals: Vec<Removal>,
    pub(super) skipped: Vec<Removal>,
    pub(super) kept: Vec<u32>,
}

// A run of the loader's own lists, or of one declared here, may draw: a mod may run one it never wrote.
pub(super) fn standing(read: &[Read], (parts, walked): (&BTreeMap<String, u32>, &[Walked]), declared_here: &dyn Fn(&str) -> bool, (uncounted, skips): (Reached<'_>, Reached<'_>)) -> Standing {
    let part = |r: &Read| parts.get(&r.removal.section.to_ascii_lowercase()).copied();
    let drawn = |at: u32| walked::calls(walked).any(|c| c.component == at && (c.count != 0 || c.whole));
    let alone = |r: &&Read| r.removal.condition.is_never() && !r.draws && !r.bound && r.runs.iter().all(|(to, when)| skips(to, when, r.entry).is_never());
    let kept = read.iter().filter(alone).filter_map(part).filter(|&at| !drawn(at)).collect();
    let may_draw = |r: &Read, (to, when): &(String, Condition)| (to.contains('\\') || declared_here(to)) && when.meets(&r.removal.condition);
    let lone = |r: &Read| !r.draws && !r.removal.condition.is_never() && !r.runs.iter().any(|run| may_draw(r, run)) && (r.removal.part.is_none() || part(r).is_none());
    let skipped = |r: &Read| {
        let at = part(r).filter(|_| !lone(r))?;
        let condition = r.runs.iter().fold(r.removal.condition.clone(), |skip, (to, when)| skip.and(&uncounted(to, when, r.entry).not()));
        let another = |c: &DrawCall| c.slots.iter().any(|way| matches!(way.position, super::Slot::Copied(from) if from != at));
        let mut own = walked::calls(walked).filter(|c| c.component == at && (c.count != 0 || c.whole) && !another(c));
        let covered = own.any(|c| condition.and(&c.condition.not()).is_never());
        (!condition.is_never() && !covered).then(|| Removal { condition, ..r.removal.clone() })
    };
    Standing { removals: read.iter().filter(|r| lone(r)).map(|r| r.removal.clone()).collect(), skipped: read.iter().filter_map(skipped).collect(), kept }
}

#[cfg(test)]
mod tests;
