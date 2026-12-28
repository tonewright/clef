// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! `clef-digest [--framework <word>] [--made-up] [--by-folder] [--kept] [--text <file>] <mod folder>...`: a line a mod, how long
//! opening and asking it took and a digest of the answer (docs/COMPARE.md). It writes nothing but what `--text` names.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use clef::{Answer, Ini, Mod, Read, Store, Whole, Framework, Seen};
use xxmi_syntax::link::{excluded, ini, walked};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

struct Asked {
    framework: &'static Framework,
    made_up: bool,
    by_folder: bool,
    kept: bool,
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
    let mut asked = Asked { framework: &xxmi_frameworks::WWMI, made_up: false, by_folder: false, kept: false, text: None, folders: Vec::new() };
    let mut given = std::env::args().skip(1);
    while let Some(one) = given.next() {
        match one.as_str() {
            "--framework" => asked.framework = given.next().as_deref().and_then(xxmi_frameworks::named).ok_or("--framework takes wwmi or zzmi")?,
            "--made-up" => asked.made_up = true,
            "--by-folder" => asked.by_folder = true,
            "--kept" => asked.kept = true,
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
        let seen = if asked.made_up { made_up(inis.iter().map(|(_, text)| text.as_str())) } else { Seen::default() };
        let mut asks: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (path, _) in &inis {
            asks.entry(path.get(..path.rfind('\\').filter(|_| asked.by_folder).unwrap_or(0)).unwrap_or("")).or_default().push(path);
        }
        let started = Instant::now();
        let open = || Mod::open(asked.framework, inis.iter().map(|(path, text)| Ini::own(path, text)).collect()).map_err(|why| why.to_string());
        let of = open()?;
        let said = asks.values().map(|inis| of.ask(&Whole { inis }, &seen)).collect::<Result<Vec<_>, _>>().map_err(|why| why.to_string())?;
        let took = started.elapsed();
        let questions = said.iter().flat_map(|answer| answer.asked.keys()).collect::<BTreeSet<_>>().len();
        let text = spelled(&said);
        let [lines, ifs, keys, draws] = ["", "if ", "[key", "draw"].map(|word| lines_of(&inis, word));
        println!("{:>8} ms  {:>3} inis  {:>6} lines  {:>4} ifs  {:>3} keys  {:>4} draws  {:>5} asked  {:016x}  {}", took.as_millis(), inis.len(), lines, ifs, keys, draws, questions, fnv_hash::bytes(text.as_bytes()), folder.display());
        if asked.kept {
            kept(&open, &asks, (&seen, &said))?;
        }
        if asked.text.is_some() {
            texts.push_str(&format!("==== {}\n{text}", folder.display()));
        }
    }
    match &asked.text {
        Some(file) => std::fs::write(file, texts).map_err(|why| format!("{}: {why}", file.display())),
        None => Ok(()),
    }
}

fn lines_of(inis: &[(String, String)], word: &str) -> usize {
    let lines = inis.iter().flat_map(|(_, text)| text.lines()).map(str::trim).filter(|line| !line.is_empty() && !line.starts_with(';'));
    lines.filter(|line| line.get(..word.len()).is_some_and(|start| start.eq_ignore_ascii_case(word))).count()
}

#[derive(Default)]
struct Held(Mutex<BTreeMap<String, Vec<u8>>>, AtomicUsize);

impl Store for Held {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get(name).cloned()
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        self.1.fetch_add(1, Relaxed);
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(name.into(), bytes.into());
    }
}

/// The mod asked with somewhere to keep its answers, then opened and asked again of what was kept, which is timed.
fn kept(open: &dyn Fn() -> Result<Mod, String>, asks: &BTreeMap<&str, Vec<&str>>, (seen, said): (&Seen, &[Answer<Read>])) -> Result<(), String> {
    let store = Held::default();
    let every = || {
        let of = open()?;
        asks.values().map(|inis| of.ask_kept(&Whole { inis }, seen, &store)).collect::<Result<Vec<_>, _>>().map_err(|why| why.to_string())
    };
    every()?;
    store.1.store(0, Relaxed);
    let started = Instant::now();
    let again = every()?;
    let took = started.elapsed();
    let missed = store.1.load(Relaxed);
    let held = store.0.into_inner().unwrap_or_else(PoisonError::into_inner);
    let same = again == said && spelled(&again) == spelled(said);
    println!("{:>8} ms  {:>8} bytes kept, {}", took.as_millis(), held.values().map(Vec::len).sum::<usize>(), match (same, missed) { (true, 0) => "read back the same", (true, _) => "NOT FOUND AGAIN", _ => "NOT THE SAME" });
    if (same, missed) == (true, 0) { Ok(()) } else { Err(String::from("kept answers were not read back as they were said")) }
}

fn spelled(said: &[Answer<Read>]) -> String {
    said.iter().map(|answer| &answer.said).map(|read| format!("{:#?}\n{:#?}\n{:#?}\n{:#?}\n{:#?}\n{:#?}\n", read.draws, read.keys, read.stated, read.variables, read.menus, read.tagged)).collect()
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

/// A game nobody drew: what it binds in each range the inis claim is worked out from the range and the register alone, so
/// every test of a texture, a tag, a buffer or a target is answered, and answered the same by any build.
fn made_up<'a>(texts: impl Iterator<Item = &'a str> + Clone) -> Seen {
    let hashes: Vec<u64> = texts.clone().flat_map(str::lines).filter_map(|line| line.trim().strip_prefix("hash")?.trim().strip_prefix('=')?.trim().parse::<Hash>().ok()).map(|hash| hash.0).collect();
    let ranges: BTreeSet<(u32, u32)> = texts.flat_map(|text| xxmi_ini::claims(text).1).map(|(_, first, count)| (first, count)).collect();
    ranges.into_iter().fold(Seen::default(), |seen, (first, count)| {
        let drawn = |register: u32, of: usize| fnv_hash::bytes(format!("{first} {count} {register}").as_bytes()) as usize % of;
        let seen = seen.with(first, count, (0..9).map(|at| (at, FORMATS[drawn(at, FORMATS.len())])));
        let seen = seen.sized(first, count, (0..9).map(|at| (at, 1024 << drawn(at, 5)))).targeted(first, count, (0..4).map(|at| (at, FORMATS[drawn(at + 9, FORMATS.len())])));
        (0..9).filter(|_| !hashes.is_empty()).fold(seen, |seen, at| seen.textured((first, count), at, hashes[drawn(at, hashes.len())], drawn(at, 2) == 0))
    })
}

// DXGI's BC7, BC3 and BC1, the first two also as sRGB, then R8G8B8A8, and nothing bound.
const FORMATS: [u32; 7] = [98, 99, 77, 78, 71, 28, 0];

struct Hash(u64);

impl std::str::FromStr for Hash {
    type Err = std::num::ParseIntError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        u64::from_str_radix(text, 16).map(Hash)
    }
}
