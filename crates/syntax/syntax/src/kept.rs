// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The lines of a file as the loader keeps them, and what a load set registers of each file.

use std::collections::BTreeSet;

use crate::link::{Linked, LoadSet};
use crate::{Document, Fate, Kind};

/// Every line of `source` by its number, trimmed, as the loader keeps it: a line it discards reads as empty.
///
/// Discarded are what the loader never acts on: a section it drops as a duplicate or for having no name, and
/// everything in it; a line outside any section, a `key =` with nothing after it, a line past where reading
/// stopped. `source` is what `document` was parsed from.
pub fn kept<'s>(source: &'s str, document: &Document) -> Vec<&'s str> {
    kept_beside(source, document, &BTreeSet::new())
}

/// [`kept`], with the headers in `repeated`, a section registered twice, discarded with all they hold.
pub fn kept_beside<'s>(source: &'s str, document: &Document, repeated: &BTreeSet<u32>) -> Vec<&'s str> {
    let text = |line: &crate::Line| &source[line.text.from as usize..line.text.to as usize];
    let mut sections = document.sections().iter().peekable();
    let mut dropped = false;
    document
        .lines()
        .iter()
        .enumerate()
        .map(|(at, line)| match line.kind {
            Kind::Header { .. } => {
                while sections.peek().is_some_and(|s| (s.header as usize) < at) {
                    sections.next();
                }
                let fate = sections.peek().filter(|s| s.header as usize == at).map(|s| s.fate);
                dropped = !matches!(fate, Some(Fate::Kept | Fate::Merged { .. })) || repeated.contains(&(at as u32));
                if dropped {
                    ""
                } else {
                    text(line)
                }
            }
            Kind::Entry { .. } | Kind::Bare | Kind::Comment if !dropped => text(line),
            _ => "",
        })
        .collect()
}

/// What a load set registers of one of its files.
pub struct Registered {
    /// The header lines of the sections it registers as another's duplicate.
    pub repeated: BTreeSet<u32>,
    /// The namespace it reads the file in, lowercased, where the file declares one.
    pub namespace: Option<String>,
}

/// What `set` registers of its file `file`.
pub fn registered(set: &LoadSet, file: u32) -> Registered {
    let sections = set.files()[file as usize].document.sections().iter().enumerate();
    let repeated = sections.filter(|(at, _)| matches!(set.fate(file, *at as u32), Some(Linked::Duplicate(_)))).map(|(_, section)| section.header).collect();
    let declared = set.files()[file as usize].document.declared_namespace().is_some();
    Registered { repeated, namespace: declared.then(|| String::from_utf8_lossy(set.namespace(file)).to_ascii_lowercase()) }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{kept, kept_beside};
    use crate::{Document, Origin};

    fn lines(source: &str) -> Vec<&str> {
        kept(source, &Document::parse(source.as_bytes(), Origin::Included))
    }

    #[test]
    fn a_duplicate_section_and_everything_in_it_reads_as_empty() {
        let source = "[CustomShaderX]\nblend = ADD ONE ONE\n[CustomShaderX]\nblend = ADD SRC_ALPHA INV_SRC_ALPHA\n[Other]\nx = 1\n";
        assert_eq!(lines(source), vec!["[CustomShaderX]", "blend = ADD ONE ONE", "", "", "[Other]", "x = 1"]);
        let linked = "[Present]\nrun = A\n[Other]\nx = 1\n";
        let document = Document::parse(linked.as_bytes(), Origin::Included);
        assert_eq!(kept_beside(linked, &document, &BTreeSet::from([0])), vec!["", "", "[Other]", "x = 1"]);
    }

    #[test]
    fn a_line_outside_any_section_and_a_key_with_no_value_read_as_empty() {
        let source = "stray = 1\n[TextureOverrideA]\nhash =\n  ; a note\ndrawindexed = 3, 0, 0\n";
        assert_eq!(lines(source), vec!["", "[TextureOverrideA]", "", "; a note", "drawindexed = 3, 0, 0"]);
    }

    #[test]
    fn a_global_section_a_namespaced_file_repeats_is_kept_twice() {
        let source = "namespace = n\n[Present]\nrun = A\n[Present]\nrun = B\n";
        assert_eq!(lines(source), vec!["", "[Present]", "run = A", "[Present]", "run = B"]);
    }
}
