// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! ASCII keywords compared without case and without allocating. Bytes are compared before anything is sliced, so a
//! match on a keyword always ends on a character boundary, however much of the rest of the text is not ASCII.

/// `text` past `prefix`, ignoring ASCII case.
pub fn strip_prefix_ci<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    starts_with_ci(text, prefix).then(|| &text[prefix.len()..])
}

/// Whether `text` begins with `prefix`, ignoring ASCII case.
pub fn starts_with_ci(text: &str, prefix: &str) -> bool {
    let (text, prefix) = (text.as_bytes(), prefix.as_bytes());
    text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_keyword_matches_in_any_case_beside_text_that_is_not_ascii() {
        assert_eq!(strip_prefix_ci("KEYTOGGLE上裝", "keytoggle"), Some("上裝"));
        assert_eq!(strip_prefix_ci("上裝", "ke"), None);
    }
}
