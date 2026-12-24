// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_identity::parse;

/// What `draws` costs over the same bytes `parse` is measured against.
///
/// **The two are not the same walk and should not be the same number**, but
/// they are the same bytes, so the gap between them is the honest measure of
/// what the draw walk is spending. It was 9x, and the reason was not the work:
/// six passes over each source and a heap allocation per line.
///
/// Reading is measured beside it because the library is 23 MB on an NVMe and
/// the cost of getting the bytes is not the cost of walking them.
///
/// `TIMBRE_LIBRARY=<library> cargo test --release -p xxmi-ini -- --ignored draws_cost --nocapture`
#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn draws_cost_over_a_real_library() {
    let Ok(root) = std::env::var("TIMBRE_LIBRARY") else {
        panic!("set TIMBRE_LIBRARY to a mods folder");
    };

    let paths = inis_under(std::path::Path::new(&root));
    let sources: Vec<String> = paths
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .collect();
    let bytes: usize = sources.iter().map(String::len).sum();

    // Best of five, not the mean. Noise on a desktop only ever adds -- another
    // process, a thermal step, a page fault -- so the fastest round is the one
    // closest to what the code costs. Taking the mean of five let a 12% swing
    // in untouched code read as a regression in changed code.
    let best = |f: &dyn Fn()| {
        (0..5)
            .map(|_| {
                let at = std::time::Instant::now();
                f();
                at.elapsed()
            })
            .min()
            .unwrap()
    };
    let rate = |took: std::time::Duration| bytes as f64 / 1e6 / took.as_secs_f64();

    let reading = best(&|| {
        paths.iter().for_each(|p| {
            std::fs::read(p).ok();
        })
    });
    let parsing = best(&|| sources.iter().for_each(|s| drop(parse(s))));
    let drawing = best(&|| sources.iter().for_each(|s| drop(crate::fixture::draws(s))));

    println!("  {} inis, {:.1} MB", sources.len(), bytes as f64 / 1e6);
    println!("    read   {reading:?}  {:.0} MB/s", rate(reading));
    println!("    parse  {parsing:?}  {:.0} MB/s", rate(parsing));
    println!("    draws  {drawing:?}  {:.0} MB/s", rate(drawing));

    // `parse` is the control: it is not what this measures and not what gets
    // changed, so the ratio is what survives a noisy machine.
    println!(
        "    draws is {:.1}x parse over the same bytes",
        drawing.as_secs_f64() / parsing.as_secs_f64()
    );

    let blending = best(&|| {
        sources
            .iter()
            .for_each(|s| {
                let document = xxmi_syntax::Document::parse(s.as_bytes(), xxmi_syntax::Origin::Included);
                drop(crate::draw::blending_sections(s, &document, &xxmi_syntax::kept::kept(s, &document), false).0)
            })
    });
    println!("      blending {blending:?}");

    // Each against `parse` taken in the same rounds: this machine slows by
    // several times a few seconds into a run, and a control measured at the
    // start said nothing about a row measured at the end.
    let paired = |f: &dyn Fn()| {
        let (mut control, mut row) = (std::time::Duration::MAX, std::time::Duration::MAX);
        for _ in 0..5 {
            let at = std::time::Instant::now();
            sources.iter().for_each(|s| drop(parse(s)));
            control = control.min(at.elapsed());
            let at = std::time::Instant::now();
            f();
            row = row.min(at.elapsed());
        }
        (row, row.as_secs_f64() / control.as_secs_f64())
    };
    let programs: Vec<xxmi_eval::Program> = sources.iter().map(|s| xxmi_eval::Program::read(s)).collect();
    let (reading, read_ratio) = paired(&|| sources.iter().for_each(|s| drop(xxmi_eval::Program::read(s))));
    let (settling, settle_ratio) = paired(&|| {
        programs.iter().for_each(|p| drop(xxmi_settle::settle(p, &xxmi_eval::Scene::drawing(&xxmi_frameworks::WWMI, p), &Default::default())))
    });
    let (kinding, kinds_ratio) = paired(&|| programs.iter().for_each(|p| drop(xxmi_kinds::kinds(&xxmi_frameworks::WWMI, &[p]))));
    let inputs: Vec<xxmi_eval::Inputs> = programs.iter().map(|p| xxmi_kinds::inputs(&xxmi_kinds::kinds(&xxmi_frameworks::WWMI, &[p]), &xxmi_eval::Scene::at_rest(&xxmi_frameworks::WWMI))).collect();
    let (conditioning, conditions_ratio) = paired(&|| {
        programs
            .iter()
            .zip(&inputs)
            .for_each(|(p, i)| drop(xxmi_eval::conditions(p, &xxmi_eval::Scene::drawing(&xxmi_frameworks::WWMI, p), i)))
    });
    println!(
        "    eval   read {reading:?} ({read_ratio:.2}x parse), settle once {settling:?} ({settle_ratio:.2}x), kinds {kinding:?} ({kinds_ratio:.2}x), conditions {conditioning:?} ({conditions_ratio:.2}x)"
    );
}

/// Every `.ini` under a directory, for the tests that run against a real
/// library behind `TIMBRE_LIBRARY`.
///
/// Here rather than beside any one of them because three test modules walk the
/// same tree, and a copy each is three chances for them to disagree about what
/// counts as an ini.
pub(crate) fn inis_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(inis_under(&path));
        } else if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ini"))
        {
            out.push(path);
        }
    }

    out
}
