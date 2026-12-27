// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A `[TextureOverride*]` section read for the files it swaps in: each `this =` under the branch it is written in, its
//! own or a `[CommandList*]` its `run =` reaches.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use xxmi_eval::Conditions;
use xxmi_program::across;
use xxmi_syntax::value::draw_match;

use xxmi_texture::roles::{components_of, Roles};
use super::{copy_source, texture, ComponentInfo, Condition, TextureBinding};

/// The kept texture overrides in document order, including those with only a hash or a partial range.
pub fn ranges(bytes: &[u8]) -> Vec<(u32, Option<u32>, Option<u32>)> {
    use xxmi_syntax::{Document, Fate, Origin, SectionKind};
    let document = Document::parse(bytes, Origin::Included);
    document.sections().iter().filter(|s| s.fate == Fate::Kept && s.kind == SectionKind::TextureOverride).filter_map(|s| {
        let settings = Settings::of(&document, s.header as usize);
        let hash = u32::from_str_radix(&settings.hash()?, 16).ok()?;
        Some((hash, settings.first(), settings.count()))
    }).collect()
}

/// What a `[TextureOverride*]` section claims of the draws it matches: the buffer's hash and the range of its indices.
#[derive(Default)]
pub(super) struct Settings<'s> {
    hash: Option<&'s str>,
    first: Option<&'s str>,
    count: Option<&'s str>,
    priority: Option<&'s str>,
    vertices: bool,
}

impl<'s> Settings<'s> {
    /// The settings of the section whose header is on line `header` of `document`.
    pub fn of(document: &xxmi_syntax::Document<'s>, header: usize) -> Self {
        let Some(at) = document.section_at(header as u32) else { return Self::default() };
        let get = |key: &str| document.value(at, key);
        Self { hash: get("hash"), first: get("match_first_index"), count: get("match_index_count"), priority: get("match_priority"), vertices: ["match_first_vertex", "match_vertex_count", "match_first_instance", "match_instance_count"].into_iter().any(|key| get(key).is_some()) }
    }

    /// Its `hash`, as the host's files spell one.
    pub fn hash(&self) -> Option<String> {
        self.hash.and_then(xxmi_syntax::value::texture_hash_text)
    }

    /// Its `match_first_index`.
    pub fn first(&self) -> Option<u32> {
        self.first.and_then(draw_match)
    }

    /// Its `match_index_count`.
    pub fn count(&self) -> Option<u32> {
        self.count.and_then(draw_match)
    }

    pub(super) fn counted(&self) -> bool {
        self.count.is_some()
    }

    pub(super) fn ranged(&self) -> bool {
        self.first.is_some() || self.count.is_some()
    }

    pub(super) fn by_vertices(&self) -> bool {
        self.vertices
    }

    pub(super) fn priority(&self) -> i32 {
        self.priority.and_then(|value| value.parse().ok()).unwrap_or(0)
    }

    pub(super) fn claim(&self, info: &mut ComponentInfo) {
        if self.hash.is_some() {
            info.hash = self.hash();
        }
        if self.first.is_some() {
            info.match_first_index = self.first().unwrap_or(0);
        }
        if self.count.is_some() {
            info.match_index_count = self.count().unwrap_or(0);
        }
        if self.priority.is_some() {
            info.priority = self.priority();
        }
        info.ranged |= self.ranged();
    }
}

pub(super) struct Override {
    section: String,
    hash: Option<String>,
    target: Vec<(String, Condition)>,
    runs: Vec<(String, Option<usize>, usize)>,
    priority: i32,
}

impl Override {
    pub(super) fn new(section: &str, settings: &Settings) -> Self {
        Self { section: section.to_string(), hash: settings.hash(), target: Vec::new(), runs: Vec::new(), priority: settings.priority() }
    }

    pub(super) fn read(&mut self, key: &str, value: &str, (entry, at): (Option<usize>, usize), when: &dyn Fn() -> Condition) {
        if key.eq_ignore_ascii_case("this") {
            self.swap(copy_source(value).unwrap_or_default().to_ascii_lowercase(), when());
        } else if xxmi_syntax::statement::run_phase(key.as_bytes()).is_some() {
            self.runs.push((value.trim().to_ascii_lowercase(), entry, at));
        }
    }

    pub(super) fn follow(&mut self, swaps: impl Fn(&str, Option<usize>, usize) -> Vec<(String, Condition)>) {
        for (target, entry, at) in std::mem::take(&mut self.runs) {
            for (name, when) in swaps(&target, entry, at) {
                self.swap(name, when);
            }
        }
    }

    fn swap(&mut self, name: String, when: Condition) {
        if !self.target.iter().any(|(n, c)| *n == name && *c == when) {
            self.target.push((name, when));
        }
    }

    pub(super) fn swapped(&self) -> impl Iterator<Item = &str> {
        self.target.iter().filter(|_| self.hash.is_some()).map(|(name, _)| name.as_str())
    }

    pub(super) fn resolve(self, files: &BTreeMap<Arc<str>, String>, roles: &Roles, claimed: &mut BTreeSet<String>, held: (&Conditions, Option<&str>)) -> Vec<TextureBinding> {
        let mut out = Vec::new();
        for (target, condition) in self.target.iter().flat_map(|(target, condition)| filled(target, condition, files, held)) {
            let Some(file) = texture::filed(&target, files.get(target.as_str()).map(String::as_str)).map(str::to_string) else { continue };
            let declared = roles.get(&target);
            if self.hash.is_none() && declared.is_none() {
                continue;
            }
            claimed.insert(target.clone());
            out.push(TextureBinding {
                components: components_of(&file, declared),
                file,
                resource: target,
                hash: self.hash.clone(),
                priority: self.priority,
                section: self.section.clone(),
                role: declared.map(|declared| declared.role),
                condition,
                // Never a register: these components come from the filename, and stating a `ps-tN` for them painted a
                // character's hair and face with the legs the body's section bound.
                slot: None,
            });
        }
        out
    }
}

pub(super) fn own_spelled(namespace: Option<&str>, name: String) -> String {
    xxmi_syntax::namespace::own_resource(namespace, &name).unwrap_or(name)
}

fn filled(target: &str, condition: &Condition, files: &BTreeMap<Arc<str>, String>, (conditions, namespace): (&Conditions, Option<&str>)) -> Vec<(String, Condition)> {
    let Some(holds) = conditions.holds(&across(namespace, target)) else { return vec![(target.to_string(), condition.clone())] };
    let own = |name: &str| if files.contains_key(name) { None } else { xxmi_syntax::namespace::own_resource(namespace, name) }.unwrap_or_else(|| name.to_string());
    holds.regions().into_iter().map(|(name, held)| (own(name), condition.and(&conditions.condition(&held)))).collect()
}

#[test]
fn ranges_keep_hash_only_and_partial_claims_in_source_order() {
    let source = b"[TextureOverrideA]\nhash = abcdef12\n[TextureOverrideB]\nhash = 00123456\nmatch_first_index = 0\n";
    assert_eq!(ranges(source), [(0xabcdef12, None, None), (0x123456, Some(0), None)]);
}
