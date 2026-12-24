// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const ROUNDS: usize = 5;

type Row<'a> = (&'a str, &'a dyn Fn(&str) -> usize);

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

fn library() -> Option<Vec<String>> {
    let root = std::env::var("TIMBRE_LIBRARY").ok()?;
    let mut paths = Vec::new();
    inis_under(Path::new(&root), &mut paths);
    paths.sort();
    Some(paths.iter().filter_map(|p| std::fs::read(p).ok()).map(|b| String::from_utf8_lossy(&b).into_owned()).collect())
}

fn best(texts: &[String], read: impl Fn(&str) -> usize) -> (Duration, usize) {
    let mut fastest = Duration::MAX;
    let mut seen = 0;
    for _ in 0..ROUNDS {
        let started = Instant::now();
        seen = texts.iter().map(|t| read(t)).sum();
        fastest = fastest.min(started.elapsed());
    }
    (fastest, seen)
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY; run under --profile measure"]
fn every_reader_walks_the_whole_library() {
    let Some(texts) = library() else { return };
    let bytes: usize = texts.iter().map(String::len).sum();
    let megabytes = bytes as f64 / 1_048_576.0;
    println!("{} inis, {:.1} MB, best of {ROUNDS}", texts.len(), megabytes);
    let rows: [Row; 6] = [
        ("xxmi document", &|t| xxmi_syntax::Document::parse(t.as_bytes(), xxmi_syntax::Origin::Included).lines().len()),
        ("xxmi lists", &|t| {
            let document = xxmi_syntax::Document::parse(t.as_bytes(), xxmi_syntax::Origin::Included);
            (0..document.sections().len() as u32)
                .filter(|&s| {
                    let section = document.sections()[s as usize];
                    section.fate == xxmi_syntax::Fate::Kept && section.kind.is_command_list()
                })
                .map(|s| xxmi_syntax::statement::read(&document, s, &xxmi_syntax::Optimistic).lines.len())
                .sum()
        }),
        ("parse", &|t| xxmi_identity::parse(t).variables.len()),
        ("Program::read", &|t| xxmi_ini::eval::Program::read(t).keys().len()),
        ("shape", &|t| xxmi_ini::shape(&xxmi_frameworks::WWMI, t).components.len()),
        ("draws", &|t| xxmi_ini::draws(&xxmi_frameworks::WWMI, t).components.len()),
    ];
    for (name, read) in rows {
        let (took, seen) = best(&texts, read);
        let ms = took.as_secs_f64() * 1000.0;
        println!("{name:<14} {ms:>9.1} ms {:>8.1} MB/s  ({seen})", megabytes / took.as_secs_f64());
        assert!(seen > 0 || name == "Program::read");
    }
}

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY; run under --profile measure"]
fn the_library_reads_across_threads() {
    use rayon::prelude::*;
    let Some(texts) = library() else { return };
    let megabytes = texts.iter().map(String::len).sum::<usize>() as f64 / 1_048_576.0;
    for threads in [1, 8, 16, 24, 32] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
        let mut fastest = Duration::MAX;
        for _ in 0..ROUNDS {
            let started = Instant::now();
            let seen: usize = pool.install(|| texts.par_iter().map(|t| xxmi_ini::draws(&xxmi_frameworks::WWMI, t).components.len()).sum());
            fastest = fastest.min(started.elapsed());
            assert!(seen > 0);
        }
        println!("draws on {threads:>2} threads {:>8.1} ms {:>7.1} MB/s", fastest.as_secs_f64() * 1000.0, megabytes / fastest.as_secs_f64());
    }
}
