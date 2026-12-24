// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! FNV-1a, 64-bit: a digest of bytes, or of whole words a word a step, that never changes between builds, so it may be
//! written into a file and compared with what a later build makes. C++'s copy is
//! `runtime/fundamental/src/d3d12/hash/fnv.h`, pinned to this one by both sides' tests.

#[cfg(test)]
mod tests;

/// FNV-1a's 64-bit offset basis: the digest of nothing.
pub const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a's 64-bit prime.
pub const PRIME: u64 = 0x0000_0100_0000_01b3;

/// A digest under way: words or bytes taken in order, read with [`Fnv::finish`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fnv(u64);

impl Fnv {
    /// A digest of nothing yet.
    pub const fn new() -> Self {
        Self(OFFSET)
    }

    /// A digest that goes on from `state`, as C++'s `fnv_bytes` does from its `h`.
    pub const fn at(state: u64) -> Self {
        Self(state)
    }

    /// One word taken whole: xored in, then multiplied by the prime.
    #[inline]
    pub fn word(&mut self, word: u64) -> &mut Self {
        self.0 = (self.0 ^ word).wrapping_mul(PRIME);
        self
    }

    /// Each word in order.
    pub fn words(&mut self, words: impl IntoIterator<Item = u64>) -> &mut Self {
        for word in words {
            self.word(word);
        }
        self
    }

    /// Each byte in order, a byte a word.
    pub fn bytes(&mut self, bytes: &[u8]) -> &mut Self {
        self.words(bytes.iter().map(|b| u64::from(*b)))
    }

    /// The digest of what was taken.
    pub const fn finish(&self) -> u64 {
        self.0
    }
}

impl Default for Fnv {
    fn default() -> Self {
        Self::new()
    }
}

/// The digest of `bytes`.
pub fn bytes(bytes: &[u8]) -> u64 {
    Fnv::new().bytes(bytes).finish()
}

/// The digest of `words`, a word a step.
pub fn words(words: impl IntoIterator<Item = u64>) -> u64 {
    Fnv::new().words(words).finish()
}
