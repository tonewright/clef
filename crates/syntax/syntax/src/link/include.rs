// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::{registered_name, Files};
use crate::document::{Document, Fate, Kind, Origin};
use crate::section::SectionKind;

// Windows opens no longer a path, so an ini that includes itself by one that grows (`.\a.ini`) ends there.
const LONGEST: usize = 260;

struct Disk<'a> {
    files: &'a dyn Files,
    root: &'a Path,
}

impl Disk<'_> {
    fn at(&self, path: &str) -> PathBuf {
        path.split('\\').filter(|part| !part.is_empty()).fold(self.root.to_path_buf(), |at, part| at.join(part))
    }

    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path.encode_utf16().count() < LONGEST).then(|| self.files.read(&self.at(path)))?
    }

    fn list(&self, path: &str) -> Option<Vec<(String, bool)>> {
        (path.encode_utf16().count() < LONGEST).then(|| self.files.list(&self.at(path)))?
    }
}

/// A key of an `[Include*]` section that the loader acted on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Include {
    File(String),
    Recursive(String),
    Unrecognised { key: String, value: String },
    Repeated(String),
}

/// The sections the loader writes itself, right after `d3dx.ini` (IH `InsertBuiltInIniSections` 677).
pub const BUILT_IN: &str = "[BuiltInCustomShaderDisableScissorClipping]\nscissor_enable = false\nrasterizer_state_merge = true\n\
draw = from_caller\nhandling = skip\n[BuiltInCustomShaderEnableScissorClipping]\nscissor_enable = true\n\
rasterizer_state_merge = true\ndraw = from_caller\nhandling = skip\n[BuiltInCommandListUnbindAllRenderTargets]\n\
o0 = null\no1 = null\no2 = null\no3 = null\no4 = null\no5 = null\no6 = null\no7 = null\noD = null\n";

/// A file as the loader reads it: its path relative to the loader's folder, its bytes, and how it arrived.
pub struct Loaded {
    pub path: String,
    pub bytes: Vec<u8>,
    pub origin: Origin,
}

type Entries = Vec<(String, String)>;

/// An `[Include*]` section waiting for its round: registered name, the folder its paths are relative to, its entries.
struct Pending {
    name: Vec<u8>,
    folder: String,
    entries: Entries,
}

/// A caseless glob over one name, whole: `*`, `?` and `[…]` (IH `glob_to_regex` through PCRE2).
pub fn glob(pattern: &[u8], name: &[u8]) -> bool {
    let fold = |b: u8| b.to_ascii_lowercase();
    let (mut p, mut n) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;
    while n < name.len() {
        let step = match pattern.get(p) {
            Some(b'*') => {
                backtrack = Some((p, n));
                p += 1;
                continue;
            }
            Some(b'?') => Some(p + 1),
            Some(b'[') => class(pattern, p, fold(name[n])),
            Some(&c) if fold(c) == fold(name[n]) => Some(p + 1),
            _ => None,
        };
        match (step, backtrack) {
            (Some(next), _) => {
                p = next;
                n += 1;
            }
            (None, Some((star, at))) => {
                p = star + 1;
                n = at + 1;
                backtrack = Some((star, at + 1));
            }
            (None, None) => return false,
        }
    }
    pattern[p..].iter().all(|&c| c == b'*')
}

fn class(pattern: &[u8], open: usize, byte: u8) -> Option<usize> {
    let close = pattern[open + 2.min(pattern.len() - open)..].iter().position(|&c| c == b']')? + open + 2;
    let mut body = &pattern[open + 1..close];
    let negated = matches!(body.first(), Some(b'!' | b'^'));
    if negated {
        body = &body[1..];
    }
    let mut hit = false;
    let mut i = 0;
    while i < body.len() {
        if i + 2 < body.len() && body[i + 1] == b'-' {
            hit |= (body[i].to_ascii_lowercase()..=body[i + 2].to_ascii_lowercase()).contains(&byte);
            i += 3;
        } else {
            hit |= body[i].to_ascii_lowercase() == byte;
            i += 1;
        }
    }
    (hit != negated).then_some(close + 1)
}

/// The `exclude_recursive` glob every XXMI framework's `d3dx.ini` ships, WWMI's `DISABLED` prefix.
pub const EXCLUDED: &str = "DISABLED*";

/// Whether the loader skips a file or folder named `name` where it walks, by the frameworks' [`EXCLUDED`] glob.
pub fn excluded(name: &str) -> bool {
    glob(EXCLUDED.as_bytes(), name.as_bytes())
}

/// Whether the loader reads a file named `name` as an ini where it walks: its name ends in `.ini`, case and all.
pub fn ini(name: &str) -> bool {
    name.ends_with(".ini")
}

/// Whether `name` ends in `.ini` in any case: an ini its author meant, which the loader reads where [`ini`] says so.
pub fn ini_named(name: &str) -> bool {
    name.len().checked_sub(4).and_then(|at| name.get(at..)).is_some_and(|end| end.eq_ignore_ascii_case(".ini"))
}

/// Whether `name` ends in `.ini` in another case, an ini its author meant that the loader passes over.
pub fn miscased(name: &str) -> bool {
    ini_named(name) && !ini(name)
}

fn folder_of(path: &str) -> String {
    path.rfind('\\').map_or(String::new(), |at| path[..=at].to_string())
}

fn recursive(disk: &Disk, folder: &str, exclude: &[Vec<u8>], out: &mut Vec<String>) {
    let Some(mut entries) = disk.list(folder) else { return };
    entries.retain(|(name, _)| !exclude.iter().any(|pattern| glob(pattern, name.as_bytes())));
    entries.sort_by_cached_key(|(name, is_folder)| step(name, *is_folder));
    for (name, is_folder) in entries {
        if is_folder {
            recursive(disk, &format!("{folder}\\{name}"), exclude, out);
        } else if ini(&name) {
            out.push(format!("{folder}\\{name}"));
        }
    }
}

fn step(name: &str, folder: bool) -> (bool, String) {
    (folder, name.to_ascii_lowercase())
}

/// Where `include_recursive` reaches the file at `path` in the folder it walks, as a key that sorts paths in the
/// walk's order: each folder's files before its folders, each set by name, case aside.
pub fn walked(path: &str) -> Vec<(bool, String)> {
    let parts: Vec<&str> = path.split(['\\', '/']).collect();
    parts.iter().enumerate().map(|(at, name)| step(name, at + 1 < parts.len())).collect()
}

fn mentions_include(bytes: &[u8]) -> bool {
    bytes.windows(7).any(|w| w.eq_ignore_ascii_case(b"include"))
}

/// Every file the loader in `root` reads for `main`, its `d3dx.ini`, in its order, each path relative to `root` and joined
/// with `\`, with the built-in sections second, and what each `[Include*]` key did (IH `ParseIncludedIniFiles` 1509,
/// `ParseIniFilesRecursive` 784).
///
/// Each round takes every `[Include*]` section registered since the last, in name order, and erases them,
/// so a file read later may register one of the same name afresh.
pub fn load(files: &dyn Files, root: &Path, main: &str) -> (Vec<Loaded>, Vec<Include>) {
    let disk = &Disk { files, root };
    let Some(bytes) = disk.read(main) else { return (Vec::new(), Vec::new()) };
    let mut files = vec![
        Loaded { path: main.to_string(), bytes, origin: Origin::Main },
        Loaded { path: String::new(), bytes: BUILT_IN.as_bytes().to_vec(), origin: Origin::Main },
    ];
    let mut actions = Vec::new();
    let mut seen_paths = HashSet::new();
    let mut scanned = 0;
    let mut live: HashSet<Vec<u8>> = HashSet::new();
    let mut pending: Vec<Pending> = Vec::new();
    let mut exclude: Option<Vec<Vec<u8>>> = None;
    loop {
        for file in &files[scanned..] {
            if !mentions_include(&file.bytes) {
                continue;
            }
            let document = Document::parse(&file.bytes, file.origin);
            let namespace = super::namespace(&document, &file.path, file.origin);
            let folder = if namespace.is_empty() { String::new() } else { folder_of(&file.path) };
            for (name, entries) in include_sections(&document, &namespace) {
                if live.insert(name.clone()) {
                    pending.push(Pending { name, folder: folder.clone(), entries });
                }
            }
        }
        scanned = files.len();
        let exclude = exclude.get_or_insert_with(|| {
            pending
                .iter()
                .filter(|p| p.name == b"include")
                .flat_map(|p| &p.entries)
                .filter(|(key, _)| key.eq_ignore_ascii_case("exclude_recursive"))
                .map(|(_, value)| value.clone().into_bytes())
                .collect()
        });
        if pending.is_empty() {
            return (files, actions);
        }
        let mut round = std::mem::take(&mut pending);
        live.clear();
        round.sort_by(|a, b| a.name.cmp(&b.name));
        for section in round {
            for (key, value) in section.entries {
                let relative = format!("{}{value}", section.folder);
                if !seen_paths.insert(relative.clone()) {
                    actions.push(Include::Repeated(relative));
                    continue;
                }
                match key.as_str() {
                    "include" => {
                        if let Some(bytes) = disk.read(&relative) {
                            files.push(Loaded { path: relative.clone(), bytes, origin: Origin::Included });
                        }
                        actions.push(Include::File(relative));
                    }
                    "include_recursive" => {
                        let mut found = Vec::new();
                        recursive(disk, &relative, exclude, &mut found);
                        let read = found.into_iter().filter_map(|path| disk.read(&path).map(|bytes| (path, bytes)));
                        files.extend(read.map(|(path, bytes)| Loaded { path, bytes, origin: Origin::Included }));
                        actions.push(Include::Recursive(relative));
                    }
                    "exclude_recursive" | "user_config" => {}
                    _ => actions.push(Include::Unrecognised { key, value }),
                }
            }
        }
    }
}

/// `[Include*]` sections by registered name, with their entries as written.
fn include_sections(document: &Document, namespace: &[u8]) -> Vec<(Vec<u8>, Entries)> {
    document
        .sections()
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == SectionKind::Include && s.fate == Fate::Kept)
        .map(|(index, s)| {
            let name = registered_name(document.text(s.name), namespace);
            let entries = document
                .body(index as u32)
                .filter_map(|(_, line)| match line.kind {
                    Kind::Entry { key, value } => Some((
                        String::from_utf8_lossy(document.text(key)).into_owned(),
                        String::from_utf8_lossy(document.text(value)).into_owned(),
                    )),
                    _ => None,
                })
                .collect();
            (name, entries)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{excluded, glob, ini, miscased};

    #[test]
    fn a_glob_star_matches_any_run_and_ignores_case() {
        assert!(glob(b"DISABLED*", b"disabled_Coat"));
        assert!(!glob(b"DISABLED*", b"Coat"));
        assert!(glob(b"*.ini", b"desktop.INI"));
    }

    #[test]
    fn the_frameworks_skip_a_name_that_begins_with_the_prefix_and_not_one_with_anything_before_it() {
        assert!(excluded("DISABLED Coat"));
        assert!(!excluded("~DISABLED Coat"));
        assert!(!excluded("Disable"));
        assert!(!excluded("Disabler - Yhan"));
    }

    #[test]
    fn an_ini_is_a_name_ending_in_the_extension_in_lower_case_and_one_in_another_case_is_miscased() {
        assert!(ini("DISABLED_mod.ini") && !miscased("DISABLED_mod.ini"));
        assert!(!ini("mod.INI") && miscased("mod.INI") && miscased("洛.Ini") && !miscased("洛ini"));
        assert!(!ini("mod.ini.bak") && !miscased("mod.ini.bak") && !miscased("ini"));
    }

    #[test]
    fn a_glob_matches_the_whole_name() {
        assert!(glob(b"desktop.ini", b"desktop.ini"));
        assert!(!glob(b"desktop.ini", b"desktop.ini.bak"));
    }

    #[test]
    fn a_glob_class_matches_one_character_of_its_set() {
        assert!(glob(b"mod[0-9].ini", b"mod3.ini"));
        assert!(!glob(b"mod[!0-9].ini", b"mod3.ini"));
    }
}
