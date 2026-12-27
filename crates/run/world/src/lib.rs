// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! What reading a mod's inis asks of the world outside them. An answer rests on the inis and on the replies to these
//! questions and nothing else, so whoever keeps one keeps them beside it: [`Asking`] writes down each as it is asked.

mod asking;
mod told;

pub use asking::{Asked, Asking};
pub use told::{Replying, Silent};
pub use xxmi_answer::asked::{Buffer, Laying, Question, Reply};
use xxmi_syntax::Document;

/// The world outside a mod's inis: the game, and the mod's other files.
///
/// The same question is given the same reply for as long as a mod is read, whatever was asked before it, and is asked
/// from any thread.
pub trait World: Sync {
    /// The reply to `question`: [`Reply::Unknown`], or one of another kind than it asks, where nothing is known.
    fn reply(&self, question: &Question) -> Reply;
}

/// The buffer the kept section `name` of `document` declares; none where it names no file.
pub fn buffer_named(document: &Document, name: &str) -> Option<Buffer> {
    xxmi_syntax::resource_named(document, name).map(|resource| Buffer::from(&resource)).filter(|buffer| !buffer.file.is_empty())
}

/// The buffer the section at `section` declares, whatever it leaves out empty.
pub fn buffer_at(document: &Document, section: u32) -> Buffer {
    Buffer::from(&xxmi_syntax::resource_at(document, section))
}
