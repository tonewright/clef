// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use xxmi_framework_table::Framework;
use xxmi_syntax::{Document, Origin};

use crate::told::Told;
use crate::{admitted, bounded, Ini, Whose};

/// How a mod's inis name a namespace none of them declares.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The variables read in it, lowercased: what may be stated for the mod it is of.
    pub variables: BTreeSet<String>,
    /// Whether a list is run or a resource named in it, a lent ini's among them: what only an ini declaring it gives.
    pub used: bool,
}

/// What `inis` name that none of them declares, without gathering them, nor a namespace of the framework's; none where
/// telling it is past what [`bounded`] works out, which [`crate::Gathered::open`] may meet where this does not.
pub fn wanted(framework: &Framework, inis: &[Ini]) -> Option<BTreeMap<String, Wanted>> {
    let inis = admitted(Cow::Borrowed(inis))?;
    bounded(|| of(framework, &inis))
}

fn of(framework: &Framework, inis: &[Ini]) -> BTreeMap<String, Wanted> {
    let documents: Vec<Document> = inis.iter().map(|ini| Document::parse(ini.text.as_bytes(), Origin::Included)).collect();
    Spoken::of(framework, inis, documents.iter()).wants(framework, inis)
}

#[derive(Debug)]
pub(crate) struct Spoken {
    pub(crate) told: Vec<Told>,
    // The resources of its own namespace each ini declares, of those any ini names.
    pub(crate) holds: Vec<BTreeSet<String>>,
}

impl Spoken {
    pub(crate) fn of<'a>(framework: &Framework, inis: &[Ini], documents: impl Iterator<Item = &'a Document<'a>> + Clone) -> Self {
        let told: Vec<Told> = inis.iter().zip(documents.clone()).map(|(ini, document)| Told::of(framework, ini, document)).collect();
        let named: BTreeSet<&(String, String)> = told.iter().flat_map(|one| &one.resources).collect();
        let declares = |document: &Document, name: &str| document.section_named(format!("resource{name}").as_bytes()).is_some();
        let held = |(one, document): (&Told, &Document)| named.iter().filter(|(ns, name)| one.namespace.as_ref() == Some(ns) && declares(document, name)).map(|(_, name)| name.clone()).collect();
        let holds = told.iter().zip(documents).map(held).collect();
        Self { told, holds }
    }

    pub(crate) fn declared_by(&self, read: &[usize]) -> BTreeSet<&String> {
        read.iter().filter_map(|&at| self.told[at].namespace.as_ref()).collect()
    }

    pub(crate) fn lacking(&self, all: &[usize]) -> BTreeSet<(&String, &String)> {
        let spaces = self.declared_by(all);
        let named = all.iter().flat_map(|&at| &self.told[at].resources).filter(|(ns, _)| spaces.contains(ns));
        named.filter(|(ns, name)| !all.iter().any(|&at| self.told[at].namespace.as_ref() == Some(ns) && self.holds[at].contains(name))).map(|(ns, name)| (ns, name)).collect()
    }

    pub(crate) fn wants(&self, framework: &Framework, inis: &[Ini]) -> BTreeMap<String, Wanted> {
        let mut needs = Needs::new(framework);
        for ((one, held), ini) in self.told.iter().zip(&self.holds).zip(inis) {
            needs.include(one, ini.whose, held.iter().cloned());
        }
        needs.wants
    }
}

/// Unanswered names as a host admits more files. Each successful addition parses just the new inputs.
pub struct Needs<'a> {
    framework: &'a Framework,
    declared: BTreeMap<String, BTreeSet<String>>,
    missing: BTreeMap<String, BTreeSet<String>>,
    wants: BTreeMap<String, Wanted>,
}

impl<'a> Needs<'a> {
    /// Start with no files and the framework's own names.
    pub fn new(framework: &'a Framework) -> Self {
        Self { framework, declared: BTreeMap::new(), missing: BTreeMap::new(), wants: BTreeMap::new() }
    }

    /// Append files and return all outstanding requests. A refused batch leaves the previous result intact.
    /// The work bound applies to each batch. Check the complete group before using it.
    pub fn add(&mut self, inis: &[Ini]) -> Option<&BTreeMap<String, Wanted>> {
        let inis = admitted(Cow::Borrowed(inis))?;
        let framework = self.framework;
        let batch = bounded(|| inis.iter().map(|ini| {
            let doc = Document::parse(ini.text.as_bytes(), Origin::Included);
            let one = Told::names(framework, ini, &doc);
            let held: Vec<String> = doc.sections().iter().filter(|s| s.fate == xxmi_syntax::Fate::Kept)
                .filter_map(|s| {
                    let prefix = xxmi_syntax::SectionKind::Resource.prefix()?;
                    let name = doc.text(s.name);
                    if !name.get(..prefix.len())?.eq_ignore_ascii_case(prefix.as_bytes()) { return None; }
                    std::str::from_utf8(&name[prefix.len()..]).ok().map(str::to_ascii_lowercase)
                }).collect();
            (one, held)
        }).collect::<Vec<_>>())?;
        for ((one, held), ini) in batch.into_iter().zip(inis.iter()) {
            self.include(&one, ini.whose, held);
        }
        Some(&self.wants)
    }

    fn include(&mut self, one: &Told, whose: Whose, held: impl IntoIterator<Item = String>) {
        if let Some(ns) = &one.namespace {
            let known = self.declared.entry(ns.clone()).or_default();
            if let Some(missing) = self.missing.get_mut(ns) {
                for name in held {
                    missing.remove(&name);
                    known.insert(name);
                }
            } else {
                known.extend(held);
            }
            if self.missing.get(ns).is_some_and(|names| !names.is_empty()) {
                self.wants.insert(ns.clone(), Wanted { used: true, ..Wanted::default() });
            } else {
                self.wants.remove(ns);
            }
        }
        if whose != Whose::Lent {
            for (ns, name) in &one.reads {
                if !self.declared.contains_key(ns) {
                    self.wants.entry(ns.clone()).or_default().variables.insert(name.clone());
                }
            }
        }
        for ns in &one.runs {
            if !self.framework.owns_namespace(ns) && !self.declared.contains_key(ns) {
                self.wants.entry(ns.clone()).or_default().used = true;
            }
        }
        for (ns, name) in &one.resources {
            if !self.framework.owns_namespace(ns) && !self.declared.get(ns).is_some_and(|names| names.contains(name)) {
                self.missing.entry(ns.clone()).or_default().insert(name.clone());
                self.wants.entry(ns.clone()).or_default().used = true;
            }
        }
    }
}

#[test]
fn appended_files_match_fresh_reads_including_late_resource_requests() {
    let files = [
        Ini::own("a.ini", "[Present]\n$x = $\\b\\y\nrun = CommandList\\b\\draw\nps-t1 = Resource\\b\\coat"),
        Ini::lent("b.ini", "namespace=b\n[ResourceHat]\n[Present]\n$x = $\\z\\v\nrun = CommandList\\c\\put"),
        Ini::lent("c.ini", "namespace=c\n[CommandListPut]\nps-t2=Resource\\b\\hat"),
        Ini::lent("d.ini", "namespace=b\n[ResourceCoat]\n"),
    ];
    let mut needs = Needs::new(&Framework::NONE);
    for (i, ini) in files.iter().enumerate() {
        assert_eq!(needs.add(std::slice::from_ref(ini)), wanted(&Framework::NONE, &files[..=i]).as_ref());
    }
    assert!(needs.add(&[Ini::own("bad.ini", &"x".repeat(70000))]).is_none());
    assert!(needs.add(&[]).unwrap().is_empty());
}
