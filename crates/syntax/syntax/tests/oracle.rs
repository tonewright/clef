// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::PathBuf;

use xxmi_syntax::link::{load, File, Linked, LoadSet};
use xxmi_syntax::statement::Statement;
use xxmi_syntax::{Dropped, Fate, Kind};

type Warnings = BTreeMap<(&'static str, String, String), usize>;

fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_ascii_whitespace()).collect::<String>().to_lowercase()
}

fn logged(log: &str) -> Warnings {
    let last = log.rfind("D3D11 DLL starting init").unwrap_or(0);
    let lines: Vec<&str> = log[last..].lines().collect();
    let mut warnings = Warnings::new();
    for (at, line) in lines.iter().enumerate() {
        let next = lines.get(at + 1).and_then(|l| l.strip_prefix(" - [")).unwrap_or_default();
        let key = if let Some(text) = line.strip_prefix("Unrecognised entry: ") {
            let file = next.rsplit_once("] @ [").map_or("", |(_, file)| file.trim_end_matches(']'));
            ("unrecognised", file.to_lowercase(), squeezed(text))
        } else if let Some(text) = line.strip_prefix("Entry outside of section: ") {
            ("outside section", next.trim_end_matches(']').to_lowercase(), squeezed(text))
        } else if *line == "Duplicate section found" {
            ("duplicate section", next.trim_end_matches(']').to_lowercase(), String::new())
        } else {
            continue;
        };
        *warnings.entry(key).or_default() += 1;
    }
    warnings
}

fn shown(set: &LoadSet, file: u32) -> String {
    let namespace = set.namespace(file);
    let name = if namespace.is_empty() { set.files()[file as usize].path.as_bytes() } else { namespace };
    String::from_utf8_lossy(name).to_lowercase()
}

fn registered(set: &LoadSet, file: u32, name: &[u8]) -> String {
    let kind = xxmi_syntax::SectionKind::of(name);
    let name = String::from_utf8_lossy(name);
    match kind.prefix() {
        Some(prefix) => format!("{prefix}\\{}\\{}", String::from_utf8_lossy(set.namespace(file)), &name[prefix.len()..]).to_lowercase(),
        None => name.to_lowercase(),
    }
}

fn read(set: &LoadSet) -> Warnings {
    let mut warnings = Warnings::new();
    for (index, entry) in set.entries().iter().enumerate() {
        let (first_file, first_section) = entry.parts[0];
        let first = &set.files()[first_file as usize].document;
        if !entry.kind.reads_as_list(first.text(first.sections()[first_section as usize].name)) {
            continue;
        }
        for line in &set.list(index as u32).lines {
            if matches!(line.statement, Statement::Unrecognised | Statement::Crash) {
                let (file, _) = entry.parts[line.part as usize];
                let document = &set.files()[file as usize].document;
                let text = String::from_utf8_lossy(document.text(document.lines()[line.line as usize].text));
                *warnings.entry(("unrecognised", shown(set, file), squeezed(&text))).or_default() += 1;
            }
        }
    }
    for (file, File { document, .. }) in set.files().iter().enumerate() {
        let file = file as u32;
        let mut dropped = false;
        let mut sections = 0..document.sections().len() as u32;
        for line in document.lines() {
            let text = || squeezed(&String::from_utf8_lossy(document.text(line.text)));
            match line.kind {
                Kind::Header { name } => {
                    let section = sections.next().unwrap_or_default();
                    let fate = document.sections()[section as usize].fate;
                    dropped = matches!(fate, Fate::Duplicate { .. }) || matches!(set.fate(file, section), Some(Linked::Duplicate(_)));
                    if dropped {
                        *warnings.entry(("duplicate section", registered(set, file, document.text(name)), String::new())).or_default() += 1;
                    }
                }
                Kind::Dropped(Dropped::OutsideSection) => *warnings.entry(("outside section", shown(set, file), text())).or_default() += 1,
                Kind::Entry { .. } | Kind::Bare | Kind::Dropped(_) if dropped => {
                    *warnings.entry(("outside section", shown(set, file), text())).or_default() += 1;
                }
                _ => {}
            }
        }
    }
    warnings
}

#[test]
#[ignore = "compares the loader's own d3d11_log.txt, beside TIMBRE_LIBRARY, with the installed load set"]
fn the_loaders_log_warns_about_exactly_the_lines_the_tree_refuses() {
    let Some(root) = std::env::var("TIMBRE_LIBRARY").ok().and_then(|l| PathBuf::from(l).parent().map(PathBuf::from)) else {
        return;
    };
    let Ok(log) = std::fs::read(root.join("d3d11_log.txt")) else { return };
    let expected = logged(&String::from_utf8_lossy(&log));
    let (files, _) = load(&xxmi_syntax::link::fixture::Disk, &root, "d3dx.ini");
    let set = LoadSet::new(files.iter().map(File::parse).collect());
    let actual = read(&set);
    let mut totals: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut differences = Vec::new();
    for key in expected.keys().chain(actual.keys()).collect::<std::collections::BTreeSet<_>>() {
        let (want, got) = (expected.get(key).copied().unwrap_or(0), actual.get(key).copied().unwrap_or(0));
        let total = totals.entry(key.0).or_default();
        total.0 += want;
        total.1 += got;
        if want != got {
            differences.push(format!("{:<18} log {want} tree {got}  [{}] {}", key.0, key.1, key.2));
        }
    }
    for (kind, (want, got)) in &totals {
        println!("{kind:<18} log {want:>6}  tree {got:>6}");
    }
    for difference in differences.iter().take(60) {
        println!("  {difference}");
    }
    assert!(differences.is_empty(), "{} warnings differ", differences.len());
}
