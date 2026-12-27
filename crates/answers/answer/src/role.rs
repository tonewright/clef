// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A texture's role, by the word its game calls it.

use std::collections::BTreeSet;
use std::sync::{LazyLock, Mutex, PoisonError};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

static WORDS: LazyLock<Mutex<BTreeSet<&'static str>>> = LazyLock::new(Mutex::default);

/// The word a game calls one of its texture roles, as a library's table spells it.
///
/// Only a word: what it means, and whether the game has it, is the game's (`xxmi-game`). Ordered by the word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Role(&'static str);

impl Serialize for Role {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

/// A word read is kept once for as long as the process lives.
impl<'de> Deserialize<'de> for Role {
    fn deserialize<D: Deserializer<'de>>(read: D) -> Result<Self, D::Error> {
        let word = String::deserialize(read)?;
        let mut words = WORDS.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(had) = words.get(word.as_str()) {
            return Ok(Self(had));
        }
        let kept: &'static str = Box::leak(word.into_boxed_str());
        words.insert(kept);
        Ok(Self(kept))
    }
}

impl Role {
    /// The role called `word`.
    pub const fn new(word: &'static str) -> Self {
        Self(word)
    }

    /// The word.
    pub const fn word(self) -> &'static str {
        self.0
    }
}
