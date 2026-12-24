// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The loader's folder as a test gives it: held in memory, or the one on the disk.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::Files;

/// Files held in memory, every folder above one made with it.
#[derive(Debug, Default)]
pub struct Held {
    files: BTreeMap<PathBuf, Vec<u8>>,
    folders: BTreeSet<PathBuf>,
}

impl Held {
    /// `files` by path, `/` or `\` between their folders, and their text.
    pub fn of(files: &[(&str, &str)]) -> Held {
        let mut held = Held::default();
        files.iter().for_each(|(path, text)| held.write(path, text));
        held
    }

    /// Writes `text` at `path`.
    pub fn write(&mut self, path: &str, text: &str) {
        let at = place(path);
        at.parent().into_iter().for_each(|folder| self.folder(folder));
        self.files.insert(at, text.as_bytes().to_vec());
    }

    /// Makes the folder `path`, and those above it.
    pub fn make(&mut self, path: &str) {
        self.folder(&place(path));
    }

    fn folder(&mut self, path: &Path) {
        self.folders.extend(path.ancestors().filter(|at| !at.as_os_str().is_empty()).map(Path::to_path_buf));
    }
}

fn place(path: &str) -> PathBuf {
    path.split(['/', '\\']).collect()
}

impl Files for Held {
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        self.files.get(path).cloned()
    }

    fn list(&self, path: &Path) -> Option<Vec<(String, bool)>> {
        let name = |at: &Path| at.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let files = self.files.keys().filter(|at| at.parent() == Some(path)).map(|at| (name(at), false));
        let folders = self.folders.iter().filter(|at| at.parent() == Some(path)).map(|at| (name(at), true));
        self.folders.contains(path).then(|| files.chain(folders).collect())
    }

    fn is_file(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
}

/// The disk's own files.
#[derive(Debug, Clone, Copy)]
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    fn list(&self, path: &Path) -> Option<Vec<(String, bool)>> {
        let entries = std::fs::read_dir(path).ok()?;
        Some(entries.flatten().map(|entry| (entry.file_name().to_string_lossy().into_owned(), entry.path().is_dir())).collect())
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }
}

/// Every ini of the disk under `folder`, in the order of their paths, for a test that reads a player's own.
pub fn inis_under(folder: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut left = vec![folder.to_path_buf()];
    while let Some(folder) = left.pop() {
        for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
            match path.is_dir() {
                true => left.push(path),
                false if path.extension().is_some_and(|end| end.eq_ignore_ascii_case("ini")) => out.push(path),
                false => {}
            }
        }
    }
    out.sort();
    out
}
