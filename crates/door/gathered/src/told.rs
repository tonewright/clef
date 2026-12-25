// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one ini says of the others: the namespaces it declares, reads, runs lists in and fills, and what it draws.

use std::collections::BTreeSet;

use xxmi_framework_table::Framework;
use xxmi_syntax::{namespace, Document, SectionKind};

use crate::Ini;

/// One ini of a mod, by what another of them may need of it.
#[derive(Debug, Default)]
pub(crate) struct Told {
    pub(crate) namespace: Option<String>,
    pub(crate) reads: BTreeSet<(String, String)>,
    pub(crate) runs: BTreeSet<String>,
    pub(crate) resources: BTreeSet<(String, String)>,
    pub(crate) writes: BTreeSet<String>,
    pub(crate) fills: BTreeSet<String>,
    pub(crate) computes: BTreeSet<String>,
    pub(crate) meshless: bool,
    pub(crate) claims: BTreeSet<(String, u32, u32)>,
    pub(crate) draws: BTreeSet<String>,
    pub(crate) constants: bool,
}

impl Told {
    pub(crate) fn of(framework: &Framework, ini: &Ini, document: &Document) -> Self {
        let (writes, mut fills) = written_into(document);
        fills.retain(|ns| !framework.owns_namespace(ns));
        let (mesh, claims) = xxmi_ini::draw::claims(&ini.text);
        let read = namespace::read_in(&ini.text).map(|(ns, name)| (ns.to_ascii_lowercase(), name.to_ascii_lowercase()));
        Self {
            namespace: namespace::of_document(document),
            reads: read.filter(|(ns, name)| !ns.is_empty() && !name.is_empty() && !framework.owns_namespace(ns)).collect(),
            runs: ran_in(document),
            resources: names_in(document),
            writes,
            fills,
            computes: computed_in(document),
            meshless: !mesh,
            claims,
            draws: xxmi_ini::drawn(framework, &ini.text).into_iter().collect(),
            constants: document.sections().iter().all(|section| section.kind == SectionKind::Constants),
        }
    }

    pub(crate) fn uses(&self) -> impl Iterator<Item = &String> {
        self.runs.iter().chain(self.resources.iter().map(|(ns, _)| ns))
    }
}

/// Every namespace `document` runs a command list or a custom shader in, lowercased.
pub fn ran_in(document: &Document) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (_, key, value) in document.entries() {
        if xxmi_syntax::statement::run_phase(key.as_bytes()).is_none() {
            continue;
        }
        let value = value.trim().to_ascii_lowercase();
        let (kind, rest) = SectionKind::split(&value);
        let Some(rest) = rest.strip_prefix('\\').filter(|_| kind.run().is_some()) else { continue };
        if let Some((ns, _)) = rest.rsplit_once('\\').filter(|(ns, _)| !ns.is_empty()) {
            out.insert(ns.to_string());
        }
    }
    out
}

fn computed_in(document: &Document) -> BTreeSet<String> {
    let own = namespace::of_document(document);
    let mut out = BTreeSet::new();
    for (at, key, value) in document.entries() {
        let line = xxmi_syntax::statement::unphased(key);
        let Some(name) = line.strip_prefix('$') else { continue };
        if document.sections()[at as usize].kind == SectionKind::Constants || value.starts_with('=') {
            continue;
        }
        let name = name.trim().to_ascii_lowercase();
        match namespace::of_variable(&name) {
            Some((ns, bare)) if own.as_deref() == Some(ns) => _ = out.insert(bare.to_string()),
            None if !name.contains('\\') => _ = out.insert(name),
            _ => {}
        }
    }
    out
}

fn written_into(document: &Document) -> (BTreeSet<String>, BTreeSet<String>) {
    let own = namespace::of_document(document);
    let (mut variables, mut resources) = (BTreeSet::new(), BTreeSet::new());
    for (_, key, value) in document.entries() {
        let name = xxmi_syntax::statement::unphased(key);
        if value.starts_with('=') {
            continue;
        }
        let (into, ns) = match name.strip_prefix('$').and_then(|name| namespace::of_variable(name.trim())) {
            Some((ns, _)) => (&mut variables, Some(ns.to_ascii_lowercase())),
            None => (&mut resources, resource_name(name.trim()).map(|(ns, _)| ns)),
        };
        if let Some(ns) = ns.filter(|ns| own.as_deref() != Some(ns.as_str())) {
            into.insert(ns);
        }
    }
    (variables, resources)
}

fn names_in(document: &Document) -> BTreeSet<(String, String)> {
    let words = document.entries().flat_map(|(_, key, value)| [key, value]).flat_map(|text| text.split([' ', '\t', ',']));
    words.filter_map(|word| resource_name(word.trim())).collect()
}

fn resource_name(name: &str) -> Option<(String, String)> {
    let rest = name.get(..9).filter(|head| head.eq_ignore_ascii_case("resource\\")).map(|_| &name[9..])?;
    rest.rsplit_once('\\').map(|(ns, name)| (ns.to_ascii_lowercase(), name.to_ascii_lowercase())).filter(|(ns, _)| !ns.is_empty())
}
