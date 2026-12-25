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
        let all: Vec<usize> = (0..self.told.len()).collect();
        let declared = self.declared_by(&all);
        let mut out: BTreeMap<String, Wanted> = BTreeMap::new();
        for (one, _) in self.told.iter().zip(inis).filter(|(_, ini)| ini.whose != Whose::Lent) {
            for (ns, name) in one.reads.iter().filter(|(ns, _)| !declared.contains(ns)) {
                out.entry(ns.clone()).or_default().variables.insert(name.clone());
            }
        }
        let used = self.told.iter().flat_map(Told::uses).filter(|ns| !declared.contains(ns));
        let used = used.chain(self.lacking(&all).into_iter().map(|(ns, _)| ns));
        used.filter(|ns| !framework.owns_namespace(ns)).for_each(|ns| out.entry(ns.clone()).or_default().used = true);
        out
    }
}
