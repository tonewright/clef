// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::PathBuf;

use xxmi_syntax::{link::{load, File, Linked, LoadSet}, statement::Statement, Fate, Kind, Origin, SectionKind};

#[derive(Default)]
struct Tally {
    counts: BTreeMap<&'static str, usize>,
    examples: BTreeMap<&'static str, Vec<String>>,
}

impl Tally {
    fn add(&mut self, what: &'static str, example: impl FnOnce() -> String) {
        *self.counts.entry(what).or_default() += 1;
        let list = self.examples.entry(what).or_default();
        if list.len() < 3 {
            list.push(example());
        }
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}

fn loader_kind(value: Option<String>) -> &'static str {
    match value.map(|v| v.to_ascii_lowercase()).as_deref() {
        Some("hold") => "hold",
        Some("toggle") => "toggle",
        Some("cycle") => "cycle",
        _ => "activate",
    }
}

fn wwmi_kind(kind: xxmi_answer::key::ToggleKind) -> &'static str {
    match kind {
        xxmi_answer::key::ToggleKind::Cycle => "cycle",
        xxmi_answer::key::ToggleKind::Hold => "hold",
        xxmi_answer::key::ToggleKind::Toggle => "toggle",
        xxmi_answer::key::ToggleKind::Activate => "activate",
    }
}

#[test]
#[ignore = "reads the loader's folder above TIMBRE_LIBRARY; run under --profile measure"]
fn xxmi_ini_and_the_loader_read_the_installed_mods_alike() {
    let Some(root) = std::env::var("TIMBRE_LIBRARY").ok().and_then(|l| PathBuf::from(l).parent().map(PathBuf::from)) else {
        return;
    };
    let (files, _) = load(&xxmi_syntax::link::fixture::Disk, &root, "d3dx.ini");
    let set = LoadSet::new(files.iter().map(File::parse).collect());
    let mut tally = Tally::default();
    let mut refused_by_file: BTreeMap<u32, Vec<(u32, Statement)>> = BTreeMap::new();
    for (index, entry) in set.entries().iter().enumerate() {
        let (first_file, first_section) = entry.parts[0];
        let first = &set.files()[first_file as usize].document;
        if !entry.kind.reads_as_list(first.text(first.sections()[first_section as usize].name)) {
            continue;
        }
        let list = set.list(index as u32);
        for line in &list.lines {
            let (file, _) = entry.parts[line.part as usize];
            if matches!(line.statement, Statement::Unrecognised | Statement::Crash) {
                refused_by_file.entry(file).or_default().push((line.line, line.statement));
            }
        }
    }
    let mut mods = 0;
    for (file_index, file) in set.files().iter().enumerate() {
        let file_index = file_index as u32;
        if file.origin != Origin::Included || !file.path.starts_with("Mods\\") {
            continue;
        }
        mods += 1;
        let document = &file.document;
        let source = String::from_utf8_lossy(document.source()).into_owned();
        let program = xxmi_program::Program::read(&source);
        let at = |line: u32| format!("{} :{}", file.path, line + 1);

        for (section_index, section) in document.sections().iter().enumerate() {
            let section_index = section_index as u32;
            let live = section.fate == Fate::Kept && matches!(set.fate(file_index, section_index), Some(Linked::Registered(_)));
            let body_lines = (section.header + 1..section.end)
                .filter(|&l| matches!(document.lines()[l as usize].kind, Kind::Entry { .. } | Kind::Bare))
                .count();
            if !live && body_lines > 0 && matches!(section.fate, Fate::Duplicate { .. } | Fate::Kept) {
                let across = section.fate == Fate::Kept;
                let what = if across { "section dropped as a duplicate of another file's" } else { "section dropped as a duplicate in its file" };
                if !matches!(set.fate(file_index, section_index), Some(Linked::Merged(_))) {
                    tally.add(what, || format!("{} [{}], {body_lines} lines", at(section.header), text(document.text(section.name))));
                    *tally.counts.entry("  lines in dropped sections").or_default() += body_lines;
                }
            }
            if !live {
                continue;
            }
            if section.kind == SectionKind::Key {
                let name = text(document.text(section.name));
                let Some(toggle) = program.keys().iter().find(|t| t.name.eq_ignore_ascii_case(&name)) else {
                    tally.add("key section xxmi-eval does not list", || at(section.header));
                    continue;
                };
                let first = |key: &str| document.setting(section_index, key).map(|v| text(document.text(v)));
                let loader = loader_kind(first("type"));
                if wwmi_kind(toggle.kind) != loader {
                    tally.add("key type differs", || format!("{}: wwmi {}, loader {loader}", at(section.header), wwmi_kind(toggle.kind)));
                }
                let keys: Vec<String> = document.settings(section_index, "key").map(|v| text(document.text(v))).filter(|k| !k.is_empty()).collect();
                if toggle.keys != keys {
                    tally.add("key bindings differ", || format!("{}: wwmi {:?}, loader {:?}", at(section.header), toggle.keys, keys));
                }
            }
        }
        for toggle in program.keys() {
            let live = document.sections().iter().enumerate().any(|(i, s)| {
                s.kind == SectionKind::Key
                    && text(document.text(s.name)).eq_ignore_ascii_case(&toggle.name)
                    && s.fate == Fate::Kept
                    && matches!(set.fate(file_index, i as u32), Some(Linked::Registered(_)))
            });
            if !live {
                tally.add("key xxmi-eval lists that the loader drops", || format!("{}: [{}]", file.path, toggle.name));
            }
        }

        for (line, statement) in refused_by_file.get(&file_index).into_iter().flatten() {
            let written = text(document.text(document.lines()[*line as usize].text));
            let lower = written.to_ascii_lowercase();
            let what = match () {
                _ if *statement == Statement::Crash => "refused: crashes the loader",
                _ if lower.starts_with("if ") || lower.starts_with("elif ") || lower.starts_with("else if ") => "refused: if or elif, body runs unconditionally",
                _ if lower == "endif" || lower == "else" => "refused: else or endif with nothing to close",
                _ if lower.starts_with('$') => "refused: assignment",
                _ if lower.starts_with("run") => "refused: run",
                _ if lower.starts_with("draw") => "refused: draw",
                _ if written.contains(';') => "refused: inline comment",
                _ => "refused: other",
            };
            tally.add(what, || format!("{} {written}", at(*line)));
        }
    }
    println!("{mods} mod files compared");
    for (what, count) in &tally.counts {
        println!("{count:>7}  {what}");
        for example in tally.examples.get(what).into_iter().flatten() {
            println!("           {example}");
        }
    }
}
