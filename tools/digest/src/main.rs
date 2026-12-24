// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! `clef-digest [--framework <word>] [--text <file>] <mod folder>...`: a line a mod, how long its inis took to read and
//! a digest of the answer (docs/COMPARE.md). It writes nothing but what `--text` names.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use xxmi_ini::eval::{Framework, Seen};
use xxmi_syntax::link::{excluded, ini, walked};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

struct Asked {
    framework: &'static Framework,
    text: Option<PathBuf>,
    folders: Vec<PathBuf>,
}

fn main() -> ExitCode {
    match asked().and_then(|asked| said(&asked)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

fn asked() -> Result<Asked, String> {
    let mut asked = Asked { framework: &xxmi_frameworks::WWMI, text: None, folders: Vec::new() };
    let mut given = std::env::args().skip(1);
    while let Some(one) = given.next() {
        match one.as_str() {
            "--framework" => asked.framework = given.next().as_deref().and_then(xxmi_frameworks::named).ok_or("--framework takes wwmi or zzmi")?,
            "--text" => asked.text = Some(given.next().ok_or("--text takes a file")?.into()),
            folder => asked.folders.push(folder.into()),
        }
    }
    match asked.folders.is_empty() {
        true => Err(String::from("name a mod's folder")),
        false => Ok(asked),
    }
}

fn said(asked: &Asked) -> Result<(), String> {
    let mut texts = String::new();
    for folder in &asked.folders {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        let mut inis = Vec::new();
        gathered(folder, &format!("Mods\\{name}"), &mut inis)?;
        inis.sort_by_cached_key(|(path, _)| walked(path));
        let named: Vec<(&str, &str)> = inis.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        let started = Instant::now();
        let read = xxmi_ini::read_together_beside(asked.framework, &[(asked.framework.names)()], &named, &[], &Seen::default(), &Default::default());
        let took = started.elapsed();
        let text = format!("{:#?}\n{:#?}\n{:#?}\n{:#?}\n{:#?}\n", read.draws, read.keys, read.variables, read.menus, read.tagged);
        println!("{:>8} ms  {:>3} inis  {:016x}  {}", took.as_millis(), inis.len(), fnv_hash::bytes(text.as_bytes()), folder.display());
        if asked.text.is_some() {
            texts.push_str(&format!("==== {}\n{text}", folder.display()));
        }
    }
    match &asked.text {
        Some(file) => std::fs::write(file, texts).map_err(|why| format!("{}: {why}", file.display())),
        None => Ok(()),
    }
}

fn gathered(folder: &Path, named: &str, into: &mut Vec<(String, String)>) -> Result<(), String> {
    let entries = std::fs::read_dir(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let (at, under) = (entry.path(), format!("{named}\\{name}"));
        if excluded(&name) || name.starts_with('.') {
            continue;
        }
        if at.is_dir() {
            gathered(&at, &under, into)?;
        } else if ini(&name) {
            let bytes = std::fs::read(&at).map_err(|why| format!("{}: {why}", at.display()))?;
            into.push((under, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    Ok(())
}
