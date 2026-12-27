// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Plain data in few bytes, for a host to keep: each text is written once, and each newtype's value once, however many
//! places hold it. The same data gives the same bytes on every machine.
//!
//! The bytes say nothing of their own shape: only the type they were packed from reads them, and only as it was then.

mod read;
mod write;

use std::fmt::Display;

use serde::de::DeserializeOwned;
use serde::Serialize;

/// Why data is not packed, or bytes hold none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unpacked(String);

impl Display for Unpacked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unpacked {}

impl serde::ser::Error for Unpacked {
    fn custom<T: Display>(why: T) -> Self {
        Self(why.to_string())
    }
}

impl serde::de::Error for Unpacked {
    fn custom<T: Display>(why: T) -> Self {
        Self(why.to_string())
    }
}

/// The bytes of `data`.
///
/// # Errors
///
/// Where its type's own `Serialize` fails or lists what it does not know the length of.
pub fn pack<T: Serialize + ?Sized>(data: &T) -> Result<Vec<u8>, Unpacked> {
    write::packed(data)
}

/// The data [`pack`] gave `bytes` for.
///
/// # Errors
///
/// Where they are not the bytes of a `T`, nest newtypes more than 64 deep, or make more of what they share than any
/// answer holds. Bytes cut short or changed are refused or read as another `T`, so a host that cannot trust its disk
/// keeps a digest beside them.
pub fn unpack<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Unpacked> {
    read::unpacked(bytes)
}

#[cfg(test)]
mod tests;
