// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use super::Files;

/// The ini a loader starts from, in its own folder.
pub const MAIN: &str = "d3dx.ini";

/// The folder of the loader that reads `folder`: the nearest at or above it holding [`MAIN`].
pub fn loader_of(files: &dyn Files, folder: &Path) -> Option<PathBuf> {
    folder.ancestors().find(|at| files.is_file(&at.join(MAIN))).map(Path::to_path_buf)
}

/// The folders of the loaders lying in `folder`, as a launcher keeps one a game, by name: those of its folders
/// holding [`MAIN`], else those of theirs.
pub fn loaders_in(files: &dyn Files, folder: &Path) -> Vec<PathBuf> {
    let below = |at: &Path| {
        let mut folders: Vec<PathBuf> = files.list(at).unwrap_or_default().into_iter().filter(|(_, folder)| *folder).map(|(name, _)| at.join(name)).collect();
        folders.sort();
        folders
    };
    let loads = |at: &PathBuf| files.is_file(&at.join(MAIN));
    let inside = below(folder);
    let here: Vec<PathBuf> = inside.iter().filter(|at| loads(at)).cloned().collect();
    match here.is_empty() {
        true => inside.iter().flat_map(|at| below(at)).filter(loads).collect(),
        false => here,
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::Held;
    use super::*;

    fn at(path: &str) -> PathBuf {
        path.split('/').collect()
    }

    #[test]
    fn a_folder_is_read_by_the_nearest_loader_above_it_and_by_none_without_one() {
        let mut files = Held::default();
        let (loader, mods, other) = (at("XXMI/WWMI"), at("XXMI/WWMI/Mods/Characters"), at("Other"));
        files.make("XXMI/WWMI/Mods/Characters");
        files.make("Other/d3dx.ini");
        assert_eq!(loader_of(&files, &mods), None);
        assert_eq!(loader_of(&files, &other), None);
        files.write("XXMI/WWMI/d3dx.ini", "[Include]\n");
        files.write("XXMI/d3dx.ini", "");
        assert_eq!(loader_of(&files, &mods), Some(loader.clone()));
        assert_eq!(loader_of(&files, &loader), Some(loader));
    }

    #[test]
    fn the_loaders_lying_in_a_folder_are_found_one_or_two_folders_down_and_no_deeper() {
        let mut files = Held::default();
        ["Drive/Launcher/WWMI/Mods", "Drive/Launcher/ZZMI", "Drive/Other"].iter().for_each(|folder| files.make(folder));
        assert_eq!(loaders_in(&files, &at("Drive")), Vec::<PathBuf>::new());
        files.write("Drive/Launcher/ZZMI/d3dx.ini", "");
        files.write("Drive/Launcher/WWMI/d3dx.ini", "");
        let both = vec![at("Drive/Launcher/WWMI"), at("Drive/Launcher/ZZMI")];
        assert_eq!(loaders_in(&files, &at("Drive/Launcher")), both);
        assert_eq!(loaders_in(&files, &at("Drive")), both);
        assert_eq!(loaders_in(&files, &at("Drive/Launcher/WWMI")), Vec::<PathBuf>::new());
        let deep = Held::of(&[("Top/Drive/Deep/Launcher/WWMI/d3dx.ini", "")]);
        assert_eq!(loaders_in(&deep, &at("Top")), Vec::<PathBuf>::new());
    }
}
