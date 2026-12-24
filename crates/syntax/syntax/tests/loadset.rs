// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use xxmi_syntax::link::{load, File, Include, Linked, LoadSet};
use xxmi_syntax::statement::Statement;

#[test]
#[ignore = "reads the loader's folder above TIMBRE_LIBRARY; run under --profile measure"]
fn the_installed_load_set_links_without_panicking() {
    let Some(root) = std::env::var("TIMBRE_LIBRARY").ok().and_then(|l| PathBuf::from(l).parent().map(PathBuf::from)) else {
        return;
    };
    let started = Instant::now();
    let (files, actions) = load(&xxmi_syntax::link::fixture::Disk, &root, "d3dx.ini");
    let loaded = started.elapsed();
    let set = LoadSet::new(files.iter().map(File::parse).collect());
    let mut refused: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples: Vec<String> = Vec::new();
    let mut unbalanced = 0;
    let mut lines = 0;
    for (index, entry) in set.entries().iter().enumerate() {
        let (first_file, first_section) = entry.parts[0];
        let first = &set.files()[first_file as usize].document;
        if !entry.kind.reads_as_list(first.text(first.sections()[first_section as usize].name)) {
            continue;
        }
        let list = set.list(index as u32);
        unbalanced += usize::from(!list.balanced);
        for line in &list.lines {
            lines += 1;
            if !matches!(line.statement, Statement::Unrecognised | Statement::Crash) {
                continue;
            }
            let (file, _) = entry.parts[line.part as usize];
            let document = &set.files()[file as usize].document;
            let text = String::from_utf8_lossy(document.text(document.lines()[line.line as usize].text)).into_owned();
            let word: String = text.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '$').collect::<String>().to_lowercase();
            *refused.entry(if matches!(line.statement, Statement::Crash) { "CRASH".into() } else { word }).or_default() += 1;
            if examples.len() < 25 {
                examples.push(format!("{} :{} {text}", set.files()[file as usize].path, line.line + 1));
            }
        }
    }
    let fates = set.files().iter().enumerate().flat_map(|(file, f)| (0..f.document.sections().len() as u32).map(move |s| (file as u32, s)));
    let (mut merged, mut duplicate) = (0, 0);
    for (file, section) in fates {
        match set.fate(file, section) {
            Some(Linked::Merged(_)) => merged += 1,
            Some(Linked::Duplicate(_)) => duplicate += 1,
            _ => {}
        }
    }
    println!("{} files in {:.1} ms, linked and read in {:.1} ms", files.len(), loaded.as_secs_f64() * 1000.0, started.elapsed().as_secs_f64() * 1000.0);
    println!("{} include actions, {} repeated", actions.len(), actions.iter().filter(|a| matches!(a, Include::Repeated(_))).count());
    println!("{} registered sections, {merged} merged across files, {duplicate} dropped across files", set.entries().len());
    println!("{} redeclared globals, {unbalanced} unbalanced lists, {lines} command-list lines", set.redeclared().len());
    for (word, count) in &refused {
        println!("{count:>7}  refused: {word}");
    }
    for example in &examples {
        println!("  {example}");
    }
}
