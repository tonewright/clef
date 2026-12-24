// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! A key value as the loader reads it (`SpectrumQT/XXMI-Libs-Package` at `6bf6a74`: `vkeys.h` `ParseVKey`,
//! `input.cpp` `RegisterKeyBinding` and `InputButtonList`), and a key written back in its words.

use super::names::NAMES;
use super::Key;

/// A `key =` or `back =` value, a modifier glued to its key where no key has that name (`ALT1`) read as the two the
/// author meant. `None` where it binds nothing, or what no keyboard press can be: a gamepad button, two keys at once,
/// or modifiers alone.
pub fn of_ini(spec: &str) -> Option<Key> {
    let (bare, held) = unnegated(spec);
    if let Some(vk) = named(bare) {
        let mut key = Key::bare(vk);
        return (held && !key.hold(vk, true)).then_some(key);
    }
    let mut key = Key::bare(0);
    for word in words(spec) {
        if word.eq_ignore_ascii_case("no_modifiers") {
            continue;
        }
        let (name, held) = unnegated(word);
        let vk = named(name)?;
        if key.hold(vk, held) || !held {
            continue;
        }
        if key.vk != 0 {
            return None;
        }
        key.vk = vk;
    }
    (key.vk != 0).then_some(key)
}

/// Whether the binding `spec` fires on `press`: its key with exactly its modifiers held.
pub fn fires(spec: &str, press: Key) -> bool {
    of_ini(spec) == Some(press)
}

/// The key in the loader's words: the modifiers held, then the key's first name in its table.
pub fn in_ini(k: &Key) -> String {
    let mut out = String::new();
    for (held, word) in [(k.ctrl, "ctrl "), (k.alt, "alt "), (k.shift, "shift ")] {
        if held {
            out.push_str(word);
        }
    }
    match char::from_u32(k.vk).filter(|c| c.is_ascii_digit() || c.is_ascii_uppercase()) {
        Some(c) => out.push(c),
        None => match NAMES.iter().find(|(_, vk)| *vk == k.vk) {
            Some((name, _)) => out.push_str(name),
            None => out.push_str(&format!("0x{:02X}", k.vk)),
        },
    }
    out
}

/// The code of one name as the loader reads it: a letter or digit, `0x` and hex, or an entry of its table with or
/// without `VK_`, case ignored.
pub fn named(name: &str) -> Option<u32> {
    let mut chars = name.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        let c = c.to_ascii_uppercase();
        if c.is_ascii_digit() || c.is_ascii_uppercase() {
            return Some(c as u32);
        }
    }
    if let Some(hex) = name.strip_prefix("0x") {
        let digits = hex.len() - hex.trim_start_matches(|c: char| c.is_ascii_hexdigit()).len();
        return u32::from_str_radix(&hex[..digits], 16).ok();
    }
    let name = match name.get(..3) {
        Some(vk) if vk.eq_ignore_ascii_case("vk_") => &name[3..],
        _ => name,
    };
    NAMES.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, vk)| *vk)
}

fn words(spec: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for word in spec.split(' ').filter(|w| !w.is_empty()) {
        match named(unnegated(word).0).map_or_else(|| glued(word), |_| None) {
            Some((modifier, key)) => out.extend([modifier, key]),
            None => out.push(word),
        }
    }
    out
}

fn glued(word: &str) -> Option<(&str, &str)> {
    let modifier = |name: &str| named(name).is_some_and(|vk| Key::bare(0).hold(vk, true));
    (1..word.len()).filter(|&at| word.is_char_boundary(at)).map(|at| word.split_at(at)).find(|(head, tail)| modifier(head) && named(tail).is_some_and(|_| !modifier(tail)))
}

fn unnegated(word: &str) -> (&str, bool) {
    match word.get(..3) {
        Some(no) if no.eq_ignore_ascii_case("no_") => (&word[3..], false),
        _ => (word, true),
    }
}
