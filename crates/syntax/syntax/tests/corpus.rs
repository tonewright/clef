// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use xxmi_syntax::statement::{self, Statement};
use xxmi_syntax::{Document, Dropped, Fate, Kind, Optimistic, Origin, Stop};

fn inis_under(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            inis_under(&path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
            out.push(path);
        }
    }
}

fn library() -> Option<Vec<(PathBuf, Vec<u8>)>> {
    let root = std::env::var("TIMBRE_LIBRARY").ok()?;
    let mut paths = Vec::new();
    inis_under(Path::new(&root), &mut paths);
    if let Some(core) = Path::new(&root).parent().map(|p| p.join("Core")) {
        inis_under(&core, &mut paths);
    }
    paths.sort();
    Some(paths.into_iter().filter_map(|p| std::fs::read(&p).ok().map(|b| (p, b))).collect())
}

fn statement_name(statement: &Statement) -> &'static str {
    match statement {
        Statement::Setting { .. } => "setting",
        Statement::Global { .. } => "global",
        Statement::RefusedGlobal(_) => "refused global",
        Statement::Local { .. } => "local",
        Statement::Assign { .. } => "assign",
        Statement::If(_) => "if",
        Statement::ElseIf(_) => "elif",
        Statement::Else => "else",
        Statement::EndIf => "endif",
        Statement::Run { .. } => "run",
        Statement::CheckTextureOverride { .. } => "checktextureoverride",
        Statement::Preset { .. } => "preset",
        Statement::Skip | Statement::Abort => "handling",
        Statement::ResetPerFrameLimits => "reset_per_frame_limits",
        Statement::Clear { .. } => "clear",
        Statement::AnalyseOptions => "analyse_options",
        Statement::Dump { .. } => "dump",
        Statement::Special => "special",
        Statement::Store { .. } => "store",
        Statement::CopyCommandList { .. } => "commandlist copy",
        Statement::CopyFilter { .. } => "filter copy",
        Statement::Picture { .. } => "picture bind",
        Statement::SnapshotTextures | Statement::RestoreTextures => "textures saved",
        Statement::Draw { .. } => "draw",
        Statement::IniParam { .. } => "ini param",
        Statement::Copy { .. } => "copy",
        Statement::PoolAssign { .. } => "pool assign",
        Statement::Layout { .. } => "layout",
        Statement::Unrecognised => "UNRECOGNISED",
        Statement::Crash => "CRASH",
    }
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY; run under --profile measure"]
fn every_ini_in_the_library_reads_without_panicking() {
    let Some(files) = library() else { return };
    let bytes: usize = files.iter().map(|(_, b)| b.len()).sum();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut unrecognised: Vec<String> = Vec::new();
    let started = Instant::now();
    for (path, source) in &files {
        let document = Document::parse(source, Origin::Included);
        match document.stop() {
            Some(Stop::Undecodable { .. }) => *counts.entry("stop: undecodable").or_default() += 1,
            Some(Stop::Condition { .. }) => *counts.entry("stop: condition").or_default() += 1,
            Some(Stop::Crash { .. }) => *counts.entry("stop: crash").or_default() += 1,
            None => {}
        }
        for line in document.lines() {
            let name = match line.kind {
                Kind::Dropped(Dropped::OutsideSection) => "dropped: outside section",
                Kind::Dropped(Dropped::NoValue) => "dropped: no value",
                Kind::Dropped(Dropped::Malformed) => "dropped: malformed",
                Kind::Dropped(Dropped::Crash) => "dropped: crash",
                _ => continue,
            };
            *counts.entry(name).or_default() += 1;
        }
        for (index, section) in document.sections().iter().enumerate() {
            match section.fate {
                Fate::Duplicate { .. } => *counts.entry("section: duplicate").or_default() += 1,
                Fate::Merged { .. } => *counts.entry("section: merged").or_default() += 1,
                Fate::Nameless => *counts.entry("section: nameless").or_default() += 1,
                Fate::Kept if section.kind.reads_as_list(document.text(section.name)) => {
                    let list = statement::read(&document, index as u32, &Optimistic);
                    for line in &list.lines {
                        *counts.entry(statement_name(&line.statement)).or_default() += 1;
                        if line.statement == Statement::Unrecognised && unrecognised.len() < 40 {
                            let text = document.lines()[line.line as usize].text;
                            unrecognised.push(format!(
                                "{} :{} {}",
                                path.display(),
                                line.line + 1,
                                String::from_utf8_lossy(document.text(text))
                            ));
                        }
                    }
                    if !list.balanced {
                        *counts.entry("list: unbalanced").or_default() += 1;
                    }
                }
                Fate::Kept => {}
            }
        }
    }
    let took = started.elapsed();
    println!("{} files, {:.1} MB in {:.1} ms", files.len(), bytes as f64 / 1_048_576.0, took.as_secs_f64() * 1000.0);
    for (name, count) in &counts {
        println!("{count:>9}  {name}");
    }
    for line in &unrecognised {
        println!("  {line}");
    }
}
