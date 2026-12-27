// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints what a mod draws, which textures it wears and what its keys do:
//! `cargo run --release --example describe -- <mod folder> [wwmi|zzmi]`

use std::error::Error;
use std::path::Path;

use clef::answer::{call::DrawCall, key::KeySection};
use clef::{Compare, Condition, Ini, Mod, Silent, Term, Whole};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args().nth(1).ok_or("give a mod's folder")?;
    let framework = xxmi_frameworks::named(&std::env::args().nth(2).unwrap_or("wwmi".into())).ok_or("the framework is wwmi or zzmi")?;
    let name = Path::new(&folder).file_name().ok_or("give a mod's folder")?.to_string_lossy().into_owned();
    let mut inis = Vec::new();
    read(Path::new(&folder), &format!(r"Mods\{name}"), &mut inis)?;
    let paths: Vec<String> = inis.iter().map(|ini| ini.path.clone()).collect();
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();

    let whole = Mod::open(framework, inis)?.ask(&Whole { inis: &paths }, &Silent)?;
    for ((path, draws), stated) in paths.iter().zip(&whole.said.draws).zip(&whole.said.stated) {
        println!("{path}");
        draws.calls.iter().for_each(call);
        for hidden in draws.removals.iter().chain(&draws.skipped) {
            println!("  {} hides the game's own{}", hidden.section, when(&hidden.condition));
        }
        for texture in &draws.textures {
            println!("  {} for texture {}{}", texture.file, texture.hash.as_deref().unwrap_or("bound by the mod"), when(&texture.condition));
        }
        stated.keys.iter().for_each(key);
        for name in &draws.given_up {
            println!("  {name} could not be worked out: what it decides is shown as if it always happened");
        }
    }
    // `Silent` knows nothing of the game, so a draw that hangs on one of these is shown as if it always happened.
    whole.asked.keys().for_each(|question| println!("not known of the game: {question:?}"));
    Ok(())
}

fn call(call: &DrawCall) {
    let label = call.label.iter().map(|label| format!(" ({label})")).collect::<String>();
    println!("  part {}: {} indices from {}{label}{}", call.component, call.count, call.first_index, when(&call.condition));
}

fn key(key: &KeySection) {
    let sets = key.lists.iter().map(|(name, values)| format!("{name} = {}", values.iter().map(f64::to_string).collect::<Vec<_>>().join(", ")));
    println!("  key {} ({:?}): {}", key.keys.join(" or "), key.kind, sets.collect::<Vec<_>>().join("; "));
}

// A condition is an OR of clauses, each an AND of terms.
fn when(condition: &Condition) -> String {
    if condition.is_always() {
        return String::new();
    }
    if condition.is_never() {
        return String::from(", never");
    }
    let clauses = condition.clauses().iter().map(|clause| clause.iter().map(tested).collect::<Vec<_>>().join(" and "));
    format!(", when {}", clauses.collect::<Vec<_>>().join(", or "))
}

fn tested(Term { variable, compare, value }: &Term) -> String {
    let sign = match compare {
        Compare::Eq => "==",
        Compare::Ne => "!=",
        Compare::Lt => "<",
        Compare::Le => "<=",
        Compare::Gt => ">",
        Compare::Ge => ">=",
    };
    format!("{variable} {sign} {value}")
}

fn read(folder: &Path, path: &str, into: &mut Vec<Ini>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // The loader passes over what a manager switched off.
        if name.to_lowercase().starts_with("disabled") {
            continue;
        }
        let path = format!(r"{path}\{name}");
        if entry.file_type()?.is_dir() {
            read(&entry.path(), &path, into)?;
        } else if name.ends_with(".ini") {
            into.push(Ini::own(path, &String::from_utf8_lossy(&std::fs::read(entry.path())?)));
        }
    }
    Ok(())
}
