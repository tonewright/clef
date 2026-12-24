// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! How near the XXMI loader reads two pictures' dHashes, apart from how a dHash is taken from a texture's bytes.

/// How many bits two dHashes differ in, a clear one 64 from any other, as the loader counts it.
pub fn distance(a: u64, b: u64) -> u32 {
    match (a == 0) != (b == 0) {
        true => 64,
        false => (a ^ b).count_ones(),
    }
}

/// How many bits the nearest of `pictures` lies from `dhash`; none where there are no pictures.
pub fn nearest(dhash: u64, pictures: impl IntoIterator<Item = u64>) -> Option<u32> {
    pictures.into_iter().map(|picture| distance(picture, dhash)).min()
}

/// The most bits a texture's dHash may differ from a filter's of `confidence` and match it, as the loader rounds it.
pub fn limit(confidence: f64) -> u32 {
    ((1.0 - confidence.clamp(0.0, 1.0)) * 64.0).floor() as u32
}

#[cfg(test)]
mod tests;
