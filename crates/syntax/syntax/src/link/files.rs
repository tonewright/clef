// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

/// The files a loader's folder is read through; this library opens none itself.
pub trait Files {
    /// The bytes of the file at `path`; none where there is no such file or it cannot be read.
    fn read(&self, path: &Path) -> Option<Vec<u8>>;
    /// What lies in the folder at `path`, each entry's name and whether it is a folder; none where it cannot be listed.
    fn list(&self, path: &Path) -> Option<Vec<(String, bool)>>;
    /// Whether `path` is a file.
    fn is_file(&self, path: &Path) -> bool;
}
