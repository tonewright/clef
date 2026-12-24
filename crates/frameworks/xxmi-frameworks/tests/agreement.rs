// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use xxmi_settle::agreement::disagreements;
use xxmi_frameworks::WWMI;

#[test]
#[ignore = "walks a real mod library from TIMBRE_LIBRARY"]
fn the_symbolic_run_of_every_ini_of_a_real_library_draws_what_a_concrete_run_draws() {
    let root = std::env::var("TIMBRE_LIBRARY").expect("set TIMBRE_LIBRARY to a mods folder");
    let mut found: Vec<String> = Vec::new();
    let mut inis = 0;
    for path in inis_under(std::path::Path::new(&root)) {
        let Ok(bytes) = std::fs::read(&path) else { continue };
        inis += 1;
        let said = disagreements(&WWMI, &String::from_utf8_lossy(&bytes), 32);
        found.extend(said.into_iter().take(3).map(|d| format!("{}: {d}", path.display())));
    }
    eprintln!("{inis} inis, {} disagreements", found.len());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

fn inis_under(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            out.extend(inis_under(&path));
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")) {
            out.push(path);
        }
    }
    out
}
