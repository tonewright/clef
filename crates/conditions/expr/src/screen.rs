// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keywords that read the size of what a draw renders into.

use serde::{Deserialize, Serialize};

/// A side of the picture a draw renders into, as a keyword reads its size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Side {
    Width,
    Height,
}

impl Side {
    /// Its word, as a description writes it: `width` or `height`.
    pub fn word(self) -> &'static str {
        match self {
            Side::Width => "width",
            Side::Height => "height",
        }
    }

    /// The side `word` names, as [`Side::word`] writes it.
    pub fn of_word(word: &str) -> Option<Side> {
        [Side::Width, Side::Height].into_iter().find(|side| side.word() == word)
    }
}

/// The side `rt_width`, `res_width` or `window_width` reads, or their `_height`s, in any case; `None` for any other
/// name.
pub fn screen_side(name: &str) -> Option<Side> {
    let is = |words: [&str; 3]| words.iter().any(|word| name.eq_ignore_ascii_case(word));
    match () {
        _ if is(["rt_width", "res_width", "window_width"]) => Some(Side::Width),
        _ if is(["rt_height", "res_height", "window_height"]) => Some(Side::Height),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{screen_side, Side};

    #[test]
    fn each_size_keyword_reads_its_side_and_another_name_none() {
        assert_eq!([screen_side("RT_width"), screen_side("res_height"), screen_side("window_width"), screen_side("rt_widths")], [Some(Side::Width), Some(Side::Height), Some(Side::Width), None]);
    }

    #[test]
    fn a_side_reads_back_from_its_word_and_another_word_reads_none() {
        assert_eq!([Side::Width, Side::Height].map(|side| Side::of_word(side.word())), [Some(Side::Width), Some(Side::Height)]);
        assert_eq!(Side::of_word("Width"), None);
    }
}
