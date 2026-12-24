// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::document::{Document, Fate, Kind, Origin};
use xxmi_expr::target::Target;
use xxmi_expr::{self as expr, Context, Nodes, Optimistic, Scopes};
use crate::statement::{self, Statement};
use crate::{text, Span};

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

fn best(mut work: impl FnMut() -> usize) -> (Duration, usize) {
    let mut fastest = Duration::MAX;
    let mut seen = 0;
    for _ in 0..5 {
        let started = Instant::now();
        seen = work();
        fastest = fastest.min(started.elapsed());
    }
    (fastest, seen)
}

#[test]
#[ignore = "splits the cost of reading a real library by stage; run under --profile measure"]
fn every_stage_of_a_read_is_timed_on_its_own() {
    println!(
        "sizes: Statement {} Line {} Flow {} document::Line {}",
        std::mem::size_of::<Statement>(),
        std::mem::size_of::<statement::Line>(),
        std::mem::size_of::<crate::flow::Flow>(),
        std::mem::size_of::<crate::document::Line>()
    );
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else { return };
    let mut paths = Vec::new();
    inis_under(Path::new(&root), &mut paths);
    let sources: Vec<Vec<u8>> = paths.iter().filter_map(|p| std::fs::read(p).ok()).collect();
    let documents: Vec<Document> = sources.iter().map(|s| Document::parse(s, Origin::Included)).collect();
    let lists: Vec<(usize, u32)> = documents
        .iter()
        .enumerate()
        .flat_map(|(d, doc)| {
            doc.sections()
                .iter()
                .enumerate()
                .filter(|(_, s)| s.fate == Fate::Kept && s.kind.reads_as_list(doc.text(s.name)))
                .map(move |(i, _)| (d, i as u32))
        })
        .collect();
    let mut expressions: Vec<(usize, Span)> = Vec::new();
    let mut targets: Vec<(usize, Span)> = Vec::new();
    for &(d, section) in &lists {
        let list = statement::read(&documents[d], section, &Optimistic);
        for line in &list.lines {
            let l = documents[d].lines()[line.line as usize];
            match (line.statement, l.kind) {
                (Statement::If(_) | Statement::ElseIf(_), _) => {
                    let text = documents[d].text(l.text);
                    let skip = text.iter().position(|&b| b == b' ').unwrap_or(0) + 1;
                    expressions.push((d, Span::new(l.text.from as usize + skip, l.text.to as usize)));
                }
                (Statement::Assign { .. } | Statement::IniParam { .. }, Kind::Entry { value, .. }) => expressions.push((d, value)),
                (Statement::Copy { destination, source, .. }, _) => {
                    targets.push((d, destination));
                    targets.push((d, source));
                }
                _ => {}
            }
        }
    }

    let full_read = |sources: &[Vec<u8>]| -> usize {
        let mut list = statement::List::default();
        sources
            .iter()
            .map(|source| {
                let document = Document::parse(source, Origin::Included);
                (0..document.sections().len() as u32)
                    .filter(|&s| {
                        let section = document.sections()[s as usize];
                        section.fate == Fate::Kept && section.kind.reads_as_list(document.text(section.name))
                    })
                    .map(|section| {
                        statement::read_parts_into(&[statement::Part { document: &document, section, names: &Optimistic }], &mut list);
                        list.lines.len()
                    })
                    .sum::<usize>()
            })
            .sum()
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mut by_size: Vec<&Vec<u8>> = sources.iter().collect();
    by_size.sort_by_key(|s| std::cmp::Reverse(s.len()));
    let mut shards: Vec<Vec<Vec<u8>>> = vec![Vec::new(); threads];
    let mut loads = vec![0usize; threads];
    for source in by_size {
        let lightest = (0..threads).min_by_key(|&t| loads[t]).unwrap_or(0);
        loads[lightest] += source.len();
        shards[lightest].push(source.clone());
    }
    type Row<'a> = (&'a str, Box<dyn FnMut() -> usize + 'a>);
    let rows: Vec<Row> = vec![
        ("full read", Box::new(|| full_read(&sources))),
        (
            "full read, every core",
            Box::new(|| std::thread::scope(|scope| {
                let handles: Vec<_> = shards.iter().map(|shard| scope.spawn(|| full_read(shard))).collect();
                handles.into_iter().map(|h| h.join().unwrap_or(0)).sum()
            })),
        ),
        ("lines", Box::new(|| sources.iter().map(|s| text::lines(s).count()).sum())),
        ("document", Box::new(|| sources.iter().map(|s| Document::parse(s, Origin::Included).lines().len()).sum())),
        ("bodies", Box::new(|| lists.iter().map(|&(d, s)| documents[d].body(s).count()).sum())),
        ("statements", Box::new(|| lists.iter().map(|&(d, s)| statement::read(&documents[d], s, &Optimistic).lines.len()).sum())),
        (
            "statements reused",
            Box::new(|| {
                let mut list = statement::List::default();
                lists
                    .iter()
                    .map(|&(d, section)| {
                        statement::read_parts_into(&[statement::Part { document: &documents[d], section, names: &Optimistic }], &mut list);
                        list.lines.len()
                    })
                    .sum()
            }),
        ),
        (
            "expressions",
            Box::new(|| {
                let scopes = Scopes::default();
                let mut nodes = Nodes::default();
                expressions
                    .iter()
                    .filter(|(d, span)| {
                        let context = Context { source: documents[*d].source(), names: &Optimistic, locals: Some(&scopes) };
                        expr::parse(&context, *span, &mut nodes).is_ok()
                    })
                    .count()
            }),
        ),
        (
            "targets",
            Box::new(|| {
                let scopes = Scopes::default();
                let mut nodes = Nodes::default();
                targets
                    .iter()
                    .filter(|(d, span)| {
                        let context = Context { source: documents[*d].source(), names: &Optimistic, locals: Some(&scopes) };
                        Target::new().parse(&context, *span, true, true, false, &mut nodes)
                    })
                    .count()
            }),
        ),
    ];
    let megabytes = sources.iter().map(Vec::len).sum::<usize>() as f64 / 1_048_576.0;
    println!("{} files, {megabytes:.1} MB, {} lists, {} expressions, {} targets", sources.len(), lists.len(), expressions.len(), targets.len());
    for (name, mut work) in rows {
        let (took, seen) = best(&mut work);
        println!("{name:<22} {:>8.1} ms  ({seen})", took.as_secs_f64() * 1000.0);
    }
}

#[test]
#[ignore = "reads a real library serially for a sampling profiler; run under --profile profiling"]
fn a_library_is_read_over_and_over_for_a_profiler() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else { return };
    let mut paths = Vec::new();
    inis_under(Path::new(&root), &mut paths);
    let sources: Vec<Vec<u8>> = paths.iter().filter_map(|p| std::fs::read(p).ok()).collect();
    let mut list = statement::List::default();
    let started = Instant::now();
    let mut lines = 0;
    while started.elapsed() < Duration::from_secs(15) {
        for source in &sources {
            let document = Document::parse(source, Origin::Included);
            for section in 0..document.sections().len() as u32 {
                let kept = document.sections()[section as usize];
                if kept.fate == Fate::Kept && kept.kind.reads_as_list(document.text(kept.name)) {
                    statement::read_parts_into(&[statement::Part { document: &document, section, names: &Optimistic }], &mut list);
                    lines += list.lines.len();
                }
            }
        }
    }
    println!("{lines} lines");
}
